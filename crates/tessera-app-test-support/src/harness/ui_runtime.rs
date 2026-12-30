// SPDX-License-Identifier: GPL-3.0-or-later
//! Fake UI runtimes that record what the application registers.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use tessera_ui::preferences::{OpenWindows, WindowPicker};
use tessera_ui::{
    ActionBus, AppLifecycle, ApplicationHandle, HudHost, HudSurface, PreferencesChange,
    PreferencesHost, PreferencesModel, Timers, TrayHost, UiApplicationHold, WakeRegistration,
    WakeTrigger,
};

/// What the application was asked to run every so often.
pub type Check = Box<dyn FnMut() -> bool>;

pub type Timer = Box<dyn FnOnce()>;

/// What the waiter thread of one wake source did: the posts to the UI callback.
#[derive(Clone, Copy, Default)]
pub struct Counts {
    pub posts: usize,
    /// Every post ever made; unlike `posts`, a drain does not reset it.
    pub total: usize,
    /// Set once the waiter thread dropped its trigger, i.e. exited.
    pub exited: bool,
}

/// The counts of one wake source, with a condvar the waiter thread signals on every change, so
/// a test waits on the event instead of polling.
#[derive(Default)]
pub struct Wake {
    counts: Mutex<Counts>,
    changed: Condvar,
}

impl Wake {
    fn post(&self) {
        let mut counts = self.counts.lock().unwrap();
        counts.posts += 1;
        counts.total += 1;
        self.changed.notify_all();
    }

    fn drain(&self) {
        self.counts.lock().unwrap().posts = 0;
    }

    pub fn counts(&self) -> Counts {
        *self.counts.lock().unwrap()
    }

    /// Waits (bounded) until `done` holds of the counts; the counts when it does or when `bound` passed.
    pub fn wait_until(&self, bound: Duration, done: impl Fn(&Counts) -> bool) -> Counts {
        let (counts, _) = self
            .changed
            .wait_timeout_while(self.counts.lock().unwrap(), bound, |counts| !done(counts))
            .unwrap();
        *counts
    }
}

/// Dropped with the trigger of the waiter thread: marks the source exited.
struct ExitGuard(Arc<Wake>);

impl Drop for ExitGuard {
    fn drop(&mut self) {
        self.0.counts.lock().unwrap().exited = true;
        self.0.changed.notify_all();
    }
}

/// One registered wake source: the UI callback and the posts made to it.
pub struct WakeSlot {
    pub callback: Check,
    pub wake: Arc<Wake>,
}

/// What the loop registered on the fake runtime.
#[derive(Default)]
pub struct Registrations {
    pub every: Vec<Duration>,
    /// The callbacks `every` registered, to fire by hand.
    pub polls: Vec<Check>,
    pub readable: Vec<WakeSlot>,
    pub timers: Vec<(Duration, Instant, Timer)>,
    /// When set, `register_wake` refuses with this error once `accepted_watches`
    /// have been accepted, instead of watching.
    pub refuse_watch: Option<String>,
    /// How many `register_wake` calls succeed before `refuse_watch` applies.
    pub accepted_watches: usize,
}

/// A UI runtime that only records the loop's registrations.
///
/// Pattern: none; a test double for the runtime duty traits.
#[derive(Clone, Default)]
pub struct FakeRuntime(pub Rc<RefCell<Registrations>>);

impl FakeRuntime {
    pub fn handle(&self) -> ApplicationHandle {
        ApplicationHandle::from_runtime(self.clone())
    }

    /// The remaining time of the last armed timer, saturating at zero.
    pub fn armed(&self) -> Duration {
        self.armed_at(Instant::now())
    }

    pub fn armed_at(&self, now: Instant) -> Duration {
        self.0
            .borrow()
            .timers
            .last()
            .map(|(_, due, _)| due.saturating_duration_since(now))
            .expect("a timer is armed")
    }

    /// The delay originally requested for the last armed timer.
    pub fn scheduled_delay(&self) -> Duration {
        self.0
            .borrow()
            .timers
            .last()
            .map(|(delay, _, _)| *delay)
            .expect("a timer is armed")
    }

    /// Fires every timer armed so far, in order; the superseded ones must do
    /// nothing.
    pub fn fire_timers(&self) {
        let timers = std::mem::take(&mut self.0.borrow_mut().timers);
        for (_, _, timer) in timers {
            timer();
        }
    }

    /// Runs the wake callback once, as the main loop does after a post.
    pub fn fire_readable(&self) {
        self.fire_readable_at(0);
    }

    /// Runs the wake callback of the `index`-th registration.
    pub fn fire_readable_at(&self, index: usize) {
        let mut slot = self.0.borrow_mut().readable.remove(index);
        slot.wake.drain();
        if (slot.callback)() {
            self.0.borrow_mut().readable.insert(index, slot);
        }
    }

    /// Waits (bounded) until the `index`-th registration was posted to, as the main
    /// loop would see it ready; the posts the waiter thread made so far.
    pub fn wait_posted(&self, index: usize, bound: Duration) -> usize {
        let wake = Arc::clone(&self.0.borrow().readable[index].wake);
        wake.wait_until(bound, |counts| counts.posts > 0).posts
    }

    /// Waits (bounded) until the `index`-th registration's waiter made at least
    /// `posts` posts in all, drains included; returns the total so far.
    pub fn wait_total_posts(&self, index: usize, posts: usize, bound: Duration) -> usize {
        let wake = Arc::clone(&self.0.borrow().readable[index].wake);
        wake.wait_until(bound, |counts| counts.total >= posts).total
    }

    /// Waits (bounded) until the `index`-th registration's waiter thread exited;
    /// it can post no more after that.
    pub fn wait_waiter_exit(&self, index: usize, bound: Duration) -> bool {
        let wake = Arc::clone(&self.0.borrow().readable[index].wake);
        wake.wait_until(bound, |counts| counts.exited).exited
    }

    /// Posts so far to the `index`-th registration, without waiting.
    pub fn posts(&self, index: usize) -> usize {
        self.0.borrow().readable[index].wake.counts().posts
    }
}

impl AppLifecycle for FakeRuntime {
    fn application_id(&self) -> Option<String> {
        None
    }
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        Ok(())
    }
    fn is_remote(&self) -> bool {
        false
    }
    fn activate(&self) {}
    fn connect_activate(&self, _callback: Rc<dyn Fn()>) {}
    fn hold(&self) -> Box<dyn UiApplicationHold> {
        unimplemented!("the loop never holds the application")
    }
    fn run(&self, _args: &[&str]) -> u8 {
        0
    }
    fn quit(&self) {}
}

impl ActionBus for FakeRuntime {
    fn activate_action(&self, _name: &str) {}
    fn add_action(&self, _name: &str, _callback: Rc<dyn Fn()>) {}
    fn has_action(&self, _name: &str) -> bool {
        false
    }
}

impl PreferencesHost for FakeRuntime {
    fn configure_preferences(
        &self,
        _model: PreferencesModel,
        _snapshot: Rc<dyn Fn() -> PreferencesModel>,
        _open_windows: Rc<dyn Fn() -> OpenWindows>,
        _click_picker: Option<Rc<dyn WindowPicker>>,
        _on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
    ) {
    }
}

impl Timers for FakeRuntime {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        let mut registrations = self.0.borrow_mut();
        registrations.every.push(interval);
        registrations.polls.push(callback);
    }
    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), tessera_ui::UiRuntimeError> {
        let mut registrations = self.0.borrow_mut();
        let refused = registrations
            .refuse_watch
            .as_ref()
            .filter(|_| registrations.readable.len() >= registrations.accepted_watches);
        if let Some(error) = refused {
            return Err(tessera_ui::UiRuntimeError::Provider(error.clone()));
        }
        let wake = Arc::new(Wake::default());
        let guard = ExitGuard(Arc::clone(&wake));
        let posting = Arc::clone(&wake);
        registrations.readable.push(WakeSlot { callback, wake });
        Ok(WakeRegistration::new(
            move || {
                let _alive = &guard;
                posting.post();
            },
            || {},
        ))
    }
    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        self.0
            .borrow_mut()
            .timers
            .push((delay, Instant::now() + delay, callback));
    }
}

impl HudHost for FakeRuntime {
    fn create_hud(
        &self,
        _timeout: Duration,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn HudSurface> {
        unimplemented!("the loop never shows the HUD")
    }
}

impl TrayHost for FakeRuntime {
    fn create_tray(
        &self,
        _icon: tessera_ui::tray::TrayIcon,
        _tree: &tessera_ui::toolkit::component::Tree,
        _localizer: Arc<tessera_i18n::Localizer>,
        _on_action: tessera_ui::tray::TrayActionCallback,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        Err(tessera_ui::tray::TrayError::Unsupported("fake runtime"))
    }
    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        Rc::new(tessera_ui::NativeNotificationProvider::default())
    }
}
