// SPDX-License-Identifier: GPL-3.0-or-later
//! The controller without a window: a runtime that runs the timers and the wake
//! callbacks, and shows no HUD, tray or preferences.

/// A timer of the headless loop; `interval` is `None` for a one-shot.
struct HeadlessTimer {
    due: std::time::Instant,
    interval: Option<std::time::Duration>,
    callback: Box<dyn FnMut() -> bool>,
}

type WakeCallbacks = std::rc::Rc<
    std::cell::RefCell<std::collections::HashMap<u64, Option<Box<dyn FnMut() -> bool>>>>,
>;

/// The runtime of a controller without a UI provider: a loop on the calling thread that
/// runs timers and cross-thread wakes until `quit`. No window, no HUD, no preferences.
pub struct HeadlessRuntime {
    actions: tessera_ui::ActionRegistry,
    timers: std::cell::RefCell<Vec<HeadlessTimer>>,
    wakes: WakeCallbacks,
    next_wake: std::cell::Cell<u64>,
    posts: std::sync::mpsc::Sender<u64>,
    received: std::sync::mpsc::Receiver<u64>,
    quit: std::cell::Cell<bool>,
    remote: std::cell::Cell<bool>,
    /// The session-bus connection that owns the application id, held for the process life.
    #[cfg(target_os = "linux")]
    bus: std::cell::OnceCell<zbus::Connection>,
    /// The tray and the notifier of the session: the FreeDesktop ones.
    #[cfg(target_os = "linux")]
    tray: tessera_ui_platform_freedesktop::FreedesktopTrayHost,
}

impl HeadlessRuntime {
    pub fn new() -> Self {
        let (posts, received) = std::sync::mpsc::channel();
        Self {
            actions: tessera_ui::ActionRegistry::default(),
            timers: std::cell::RefCell::default(),
            wakes: WakeCallbacks::default(),
            next_wake: std::cell::Cell::new(0),
            posts,
            received,
            quit: std::cell::Cell::new(false),
            remote: std::cell::Cell::new(false),
            #[cfg(target_os = "linux")]
            bus: std::cell::OnceCell::new(),
            #[cfg(target_os = "linux")]
            tray: tessera_ui_platform_freedesktop::FreedesktopTrayHost::default(),
        }
    }

    fn add_timer(&self, delay: std::time::Duration, timer: HeadlessTimer) {
        self.timers.borrow_mut().push(HeadlessTimer {
            due: std::time::Instant::now() + delay,
            ..timer
        });
    }

    /// Runs every due timer once; a callback may add timers while it runs.
    fn run_due_timers(&self) {
        let now = std::time::Instant::now();
        let due: Vec<_> = self
            .timers
            .borrow_mut()
            .extract_if(.., |timer| timer.due <= now)
            .collect();
        for mut timer in due {
            if (timer.callback)()
                && let Some(interval) = timer.interval
            {
                self.add_timer(interval, timer);
            }
        }
    }

    /// Runs the wake `id`; an unregistered wake is skipped.
    fn run_wake(&self, id: u64) {
        let Some(mut callback) = self.wakes.borrow_mut().get_mut(&id).and_then(Option::take) else {
            return;
        };
        let keep = callback();
        let mut wakes = self.wakes.borrow_mut();
        match wakes.get_mut(&id) {
            Some(slot) if keep => *slot = Some(callback),
            _ => {
                wakes.remove(&id);
            }
        }
    }
}

struct HeadlessHold;
impl tessera_ui::UiApplicationHold for HeadlessHold {}

/// The HUD of a controller without a window: it shows nothing.
struct HeadlessHud;
impl tessera_ui::HudSurface for HeadlessHud {
    fn place_within(&self, _area: tessera_core::geometry::Rect) {}
    fn show(&self, _tree: &tessera_ui::toolkit::component::Tree) {}
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: std::time::Duration) {}
    fn placement(&self) -> tessera_ui::hud::HudPlacement {
        tessera_ui::hud::HudPlacement::Surface
    }
}

impl tessera_ui::AppLifecycle for HeadlessRuntime {
    fn application_id(&self) -> Option<String> {
        Some(crate::APPLICATION_ID.to_owned())
    }

    /// On Linux the session-bus name arbitrates the instance, as `GApplication` does; the
    /// other platforms claim it before (`claim_single_instance`).
    #[cfg(target_os = "linux")]
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        use zbus::fdo::{RequestNameFlags, RequestNameReply};
        let failed = |error: zbus::Error| tessera_ui::UiRuntimeError::Provider(error.to_string());
        let bus = zbus::block_on(zbus::Connection::session()).map_err(failed)?;
        let reply = zbus::block_on(
            bus.request_name_with_flags(crate::APPLICATION_ID, RequestNameFlags::DO_NOT_QUEUE),
        )
        .map_err(failed)?;
        self.remote.set(reply == RequestNameReply::Exists);
        let _ = self.bus.set(bus);
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        Ok(())
    }

    fn is_remote(&self) -> bool {
        self.remote.get()
    }
    fn activate(&self) {
        if !self.remote.get() {
            self.actions.activate();
        }
    }
    fn connect_activate(&self, callback: std::rc::Rc<dyn Fn()>) {
        self.actions.connect(callback);
    }
    fn hold(&self) -> Box<dyn tessera_ui::UiApplicationHold> {
        Box::new(HeadlessHold)
    }
    fn run(&self, _args: &[&str]) -> u8 {
        use std::sync::mpsc::RecvTimeoutError;
        while !self.quit.get() {
            let due = self.timers.borrow().iter().map(|timer| timer.due).min();
            let received = match due {
                Some(due) => self
                    .received
                    .recv_timeout(due.saturating_duration_since(std::time::Instant::now())),
                // The loop holds a sender, so the channel never disconnects.
                None => self
                    .received
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
            };
            if let Ok(id) = received {
                self.run_wake(id);
            }
            self.run_due_timers();
        }
        0
    }
    fn quit(&self) {
        self.quit.set(true);
    }
}

impl tessera_ui::ActionBus for HeadlessRuntime {
    // shortcut: a remote headless instance forwards no action to the live one, upgrade when
    // a headless controller must answer `reopen-backend` over the bus.
    fn activate_action(&self, name: &str) {
        if !self.remote.get() {
            self.actions.run(name);
        }
    }
    fn add_action(&self, name: &str, callback: std::rc::Rc<dyn Fn()>) {
        self.actions.add(name, callback);
    }
    fn has_action(&self, name: &str) -> bool {
        self.actions.has(name)
    }
}

impl tessera_ui::PreferencesHost for HeadlessRuntime {
    fn configure_preferences(
        &self,
        _model: tessera_ui::PreferencesModel,
        _snapshot: std::rc::Rc<dyn Fn() -> tessera_ui::PreferencesModel>,
        _open_windows: std::rc::Rc<dyn Fn() -> tessera_ui::preferences::OpenWindows>,
        _click_picker: Option<std::rc::Rc<dyn tessera_ui::preferences::WindowPicker>>,
        _on_change: std::rc::Rc<
            dyn Fn(tessera_ui::PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>,
        >,
    ) {
    }
}

impl tessera_ui::Timers for HeadlessRuntime {
    fn every(&self, interval: std::time::Duration, callback: Box<dyn FnMut() -> bool>) {
        self.add_timer(
            interval,
            HeadlessTimer {
                due: std::time::Instant::now(),
                interval: Some(interval),
                callback,
            },
        );
    }
    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        let id = self.next_wake.replace(self.next_wake.get() + 1);
        self.wakes.borrow_mut().insert(id, Some(callback));
        let posts = self.posts.clone();
        let wakes = std::rc::Rc::clone(&self.wakes);
        Ok(tessera_ui::WakeRegistration::new(
            move || {
                let _ = posts.send(id);
            },
            move || {
                wakes.borrow_mut().remove(&id);
            },
        ))
    }
    fn once_after(&self, delay: std::time::Duration, callback: Box<dyn FnOnce()>) {
        let mut once = Some(callback);
        self.add_timer(
            delay,
            HeadlessTimer {
                due: std::time::Instant::now(),
                interval: None,
                callback: Box::new(move || {
                    if let Some(callback) = once.take() {
                        callback();
                    }
                    false
                }),
            },
        );
    }
}

impl tessera_ui::HudHost for HeadlessRuntime {
    fn create_hud(
        &self,
        _timeout: std::time::Duration,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn tessera_ui::HudSurface> {
        Box::new(HeadlessHud)
    }
}

impl tessera_ui::TrayHost for HeadlessRuntime {
    #[cfg(target_os = "linux")]
    fn set_tray_backend(&self, backend: std::rc::Rc<dyn tessera_ui::tray::TrayProvider>) {
        self.tray.set_tray_backend(backend);
    }
    #[cfg(target_os = "linux")]
    fn create_tray(
        &self,
        icon: tessera_ui::tray::TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        on_action: tessera_ui::tray::TrayActionCallback,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        self.tray
            .create_tray(icon, tree, localizer, on_action, drawn)
    }
    #[cfg(not(target_os = "linux"))]
    fn create_tray(
        &self,
        icon: tessera_ui::tray::TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        on_action: tessera_ui::tray::TrayActionCallback,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        use tessera_ui::tray::TrayProvider as _;
        tessera_ui::tray::UnsupportedTrayProvider::new(super::HEADLESS_UI.as_str())
            .spawn(icon, tree, &_drawn, localizer, on_action)
    }
    #[cfg(target_os = "linux")]
    fn create_notifier(
        &self,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> std::rc::Rc<dyn tessera_ui::NotificationStrategy> {
        self.tray.create_notifier(drawn, callback)
    }
    #[cfg(not(target_os = "linux"))]
    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> std::rc::Rc<dyn tessera_ui::NotificationStrategy> {
        std::rc::Rc::new(tessera_ui::NativeNotificationProvider::default())
    }
}

impl Default for HeadlessRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    #[test]
    fn the_headless_tray_spawns_the_offered_tray() {
        use super::HeadlessRuntime;
        use std::rc::Rc;
        use std::sync::{Arc, Mutex};
        use tessera_ui::TrayHost as _;
        use tessera_ui::toolkit::{component::Tree, drawn::DrawnValues, tray::tray_menu};
        use tessera_ui::tray::{
            NoopTrayHandle, TrayActionCallback, TrayError, TrayHandle, TrayIcon, TrayMenuModel,
            TrayProvider,
        };

        #[derive(Default)]
        struct Offered(Mutex<Vec<DrawnValues>>);

        impl TrayProvider for Offered {
            fn spawn(
                &self,
                _icon: TrayIcon,
                _tree: &Tree,
                drawn: &DrawnValues,
                _localizer: Arc<tessera_i18n::Localizer>,
                _on_action: TrayActionCallback,
            ) -> Result<Box<dyn TrayHandle>, TrayError> {
                self.0.lock().expect("seen").push(*drawn);
                Ok(Box::new(NoopTrayHandle))
            }
        }

        let runtime = HeadlessRuntime::new();
        let offered = Rc::new(Offered::default());
        runtime.set_tray_backend(offered.clone());
        let layout = tessera_core::layout::LayoutId::Tall;
        let model = TrayMenuModel::new(true, layout, vec![layout]);
        let drawn = DrawnValues::for_design(tessera_ui::Design::Gnome);
        let handle = runtime.create_tray(
            model.icon(),
            &tray_menu(&model),
            Arc::new(tessera_i18n::Localizer::with_locale("en")),
            Arc::new(|_| {}),
            drawn,
        );
        assert!(handle.is_ok(), "{:?}", handle.err());
        assert_eq!(offered.0.lock().expect("seen").as_slice(), [drawn]);
    }
}
