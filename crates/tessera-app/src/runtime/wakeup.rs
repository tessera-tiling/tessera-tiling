// SPDX-License-Identifier: GPL-3.0-or-later
//! When the controller loop runs.
//!
//! A backend with a readiness descriptor wakes the loop when the descriptor
//! becomes readable, at the session's nearest deadline, or at a heartbeat,
//! whichever comes first. A backend without one keeps the fixed poll. Input
//! queued from another thread (a tray activation, a daemon signal) wakes it
//! through a [`crate::platform::wake_channel`].

pub mod machine;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use tessera_core::timing::POLL_INTERVAL;

use tessera_i18n::Localizer;
use tessera_ui::ApplicationHandle;

use crate::message_ids;
use crate::wiring::App;

use crate::platform::WakeFd;
use crate::runtime::wakeup::machine::{WakeEffect, WakeEvent, WakeState, next_wake, wake_step};

/// A duplicate of `session`'s readiness descriptor for the runtime to own, or
/// `None` when the backend has none or the copy cannot be made.
pub fn duplicate_wake_fd(session: &App, localizer: &Localizer) -> Option<WakeFd> {
    session
        .wake_fd()
        .and_then(|fd| match fd.try_clone_to_owned() {
            Ok(fd) => Some(fd),
            Err(error) => {
                tracing::warn!(%error, "{}", localizer.text(message_ids::DESCRIPTOR_DUPLICATE));
                None
            }
        })
}

/// The `rearm` source of [`drive`] for `session`: once its backend was
/// re-opened it yields the new session's descriptor, and nothing before.
pub fn follow_backend(
    session: Rc<RefCell<App>>,
    localizer: Localizer,
) -> impl FnMut() -> Option<Option<WakeFd>> + 'static {
    move || {
        let mut session = session.borrow_mut();
        session
            .take_backend_reopened()
            .then(|| duplicate_wake_fd(&session, &localizer))
    }
}

/// Why the loop has no wake channel.
#[derive(Debug, Clone, thiserror::Error)]
pub enum WakeUnavailable {
    /// The channel could not be created.
    #[error("cannot create the wake channel")]
    Create(#[source] std::sync::Arc<std::io::Error>),
    /// This platform has no wake channel; the fixed poll serves instead.
    #[error("this platform has no wake channel")]
    Unsupported,
    /// No channel was made for this session.
    #[error("no wake channel")]
    Missing,
}

use crate::platform::{LoopWaker, WakeReceiver};

/// Queues on `sender` and wakes the loop, for an input that another thread
/// produces. A closed queue means the loop is gone, so nothing is woken.
pub fn waking_sender<T: Send + 'static>(
    sender: Sender<T>,
    waker: LoopWaker,
) -> impl Fn(T) + Send + Sync + 'static {
    let sender = std::sync::Mutex::new(sender);
    move |value| {
        let sent = sender
            .lock()
            .map(|sender| sender.send(value).is_ok())
            .unwrap_or(false);
        if sent {
            waker.wake();
        }
    }
}

/// Runs `tick` on `runtime`'s main context until it returns `false`.
///
/// With `wake_fd`, the first tick runs one `POLL_INTERVAL` after the
/// start, and each later one when the descriptor is readable, when `wakes`
/// was woken, or when the sleep [`next_wake`] computes from `deadline` ends.
/// Without it, or when the runtime cannot watch the descriptor, `tick` runs
/// every `POLL_INTERVAL`.
///
/// A re-opened backend has a new descriptor and the old one is dead: after
/// each tick `rearm` is asked for it. `Some(fd)` moves the watch to `fd`;
/// `Some(None)` ends the watch and leaves the heartbeat. A loop that started
/// on the fixed poll keeps it.
pub fn drive(
    runtime: &ApplicationHandle,
    wake_fd: Option<WakeFd>,
    wakes: Option<WakeReceiver>,
    tick: impl FnMut() -> bool + 'static,
    deadline: impl Fn() -> Option<Instant> + 'static,
    rearm: impl FnMut() -> Option<Option<WakeFd>> + 'static,
    localizer: &Localizer,
) {
    let wakeups = Rc::new(Wakeups {
        runtime: runtime.clone(),
        tick: RefCell::new(Box::new(tick)),
        deadline: Box::new(deadline),
        state: Cell::new(WakeState::default()),
        rearm: RefCell::new(Box::new(rearm)),
        locale: localizer.locale(),
        descriptor_watch: RefCell::new(None),
        channel_watch: RefCell::new(None),
    });
    let wakes = wakes.map(Rc::new);
    if let Some(fd) = wake_fd {
        let watched = wakeups.watch_readable(fd);
        if let Err(error) = watched {
            tracing::warn!(%error, "{}", localizer.text(message_ids::DESCRIPTOR_WATCH));
            wakeups.step(WakeEvent::WatchFailed);
            fixed_poll(runtime, wakes, move || (wakeups.tick.borrow_mut())());
            return;
        }
        if let Some(wakes) = wakes
            && !watch_wakes(runtime, &wakeups, Rc::clone(&wakes), localizer)
        {
            wakeups.step(WakeEvent::WatchFailed);
            fixed_poll(runtime, Some(wakes), move || {
                wakeups.wake();
                !wakeups.state().stopped()
            });
            return;
        }
        wakeups.arm(POLL_INTERVAL);
        return;
    }
    fixed_poll(runtime, wakes, move || (wakeups.tick.borrow_mut())());
}

/// The fallback: `tick` every `POLL_INTERVAL`, draining `wakes` first.
fn fixed_poll(
    runtime: &ApplicationHandle,
    wakes: Option<Rc<WakeReceiver>>,
    mut tick: impl FnMut() -> bool + 'static,
) {
    runtime.timers().every(
        POLL_INTERVAL,
        Box::new(move || {
            if let Some(wakes) = &wakes {
                wakes.drain();
            }
            tick()
        }),
    );
}

/// Runs a tick whenever another thread woke the loop through `wakes`.
fn watch_wakes(
    runtime: &ApplicationHandle,
    wakeups: &Rc<Wakeups>,
    wakes: Rc<WakeReceiver>,
    localizer: &Localizer,
) -> bool {
    let fd = match wakes.reader() {
        Ok(Some(fd)) => fd,
        // A channel with nothing to watch: the fixed poll serves.
        Ok(None) => return true,
        Err(error) => {
            tracing::warn!(%error, "{}", localizer.text(message_ids::WAKE_CHANNEL_DUPLICATE));
            return false;
        }
    };
    let on_wake = Rc::downgrade(wakeups);
    let watched = crate::platform::watch_readable(runtime, fd, move || {
        let Some(on_wake) = on_wake.upgrade() else {
            return false;
        };
        // A persistent failure leaves the descriptor readable: keep watching and the
        // loop spins. Stop the watch instead; the tick keeps running on its timer.
        let healthy = wakes.drain();
        on_wake.wake();
        !on_wake.state().stopped() && healthy
    });
    match watched {
        Err(error) => {
            tracing::warn!(%error, "{}", localizer.text(message_ids::WAKE_CHANNEL_WATCH));
            false
        }
        Ok(watch) => {
            *wakeups.channel_watch.borrow_mut() = Some(watch);
            true
        }
    }
}

/// The loop's tick and the one timer it keeps armed.
///
/// Readiness of the descriptor notifies the loop. A runtime timer cannot be
/// cancelled, so a new timer replaces the previous by generation: an older
/// timer fires and does nothing.
struct Wakeups {
    runtime: ApplicationHandle,
    tick: RefCell<Box<dyn FnMut() -> bool>>,
    deadline: Box<dyn Fn() -> Option<Instant>>,
    /// The timer and watch generations and the stop flag.
    state: Cell<WakeState>,
    /// Asked after each tick for the descriptor of a re-opened backend.
    rearm: RefCell<Box<dyn FnMut() -> Option<Option<WakeFd>>>>,
    /// For the warning a later watch can owe; the loop's localizer is not kept.
    locale: &'static str,
    descriptor_watch: RefCell<Option<crate::platform::DescriptorWatch>>,
    channel_watch: RefCell<Option<crate::platform::DescriptorWatch>>,
}

impl Wakeups {
    fn state(&self) -> WakeState {
        self.state.get()
    }

    fn step(&self, event: WakeEvent) -> WakeEffect {
        let (state, effect) = wake_step(self.state.get(), event);
        self.state.set(state);
        effect
    }

    /// Runs one tick, then sleeps until the next wake-up.
    fn wake(self: &Rc<Self>) {
        if self.state().stopped() {
            return;
        }
        // A tick that re-entered the main loop is still running: the outer
        // call re-arms when it returns.
        let Ok(mut tick) = self.tick.try_borrow_mut() else {
            return;
        };
        let started = Instant::now();
        let keep_running = tick();
        drop(tick);
        if !keep_running {
            self.step(WakeEvent::Stop);
            self.descriptor_watch.borrow_mut().take();
            self.channel_watch.borrow_mut().take();
            // The descriptor watches keep `self` until they fire again, which
            // may be never; the tick, and what it owns (the daemon's signal
            // source), is released now so the signals are torn down at stop.
            drop(self.tick.replace(Box::new(|| false)));
            return;
        }
        let reopened = (self.rearm.borrow_mut())();
        if let Some(fd) = reopened {
            self.follow(fd);
        }
        // The deadline first: one the session reports as "now" is then not
        // ahead of the instant the sleep is measured from.
        let deadline = (self.deadline)();
        self.arm(next_wake(started, Instant::now(), deadline));
    }

    /// Wakes the loop whenever `fd` is readable, replacing the previous watch.
    fn watch_readable(self: &Rc<Self>, fd: WakeFd) -> Result<(), tessera_ui::UiRuntimeError> {
        let mut state = self.state.get();
        let generation = state.next_watch();
        self.state.set(state);
        self.descriptor_watch.borrow_mut().take();
        let wakeups = Rc::downgrade(self);
        let watch = crate::platform::watch_readable(&self.runtime, fd, move || {
            let Some(wakeups) = wakeups.upgrade() else {
                return false;
            };
            // The backend this descriptor belonged to was replaced; its other
            // end is closed, so it would read as ready for ever.
            if wakeups.step(WakeEvent::Readable { generation }) != WakeEffect::RunTick {
                return false;
            }
            wakeups.wake();
            !wakeups.state().stopped()
        })?;
        *self.descriptor_watch.borrow_mut() = Some(watch);
        Ok(())
    }

    /// Moves the watch to the descriptor of a re-opened backend. Without
    /// one, the old watch ends and the heartbeat keeps the loop ticking.
    fn follow(self: &Rc<Self>, fd: Option<WakeFd>) {
        let Some(fd) = fd else {
            let mut state = self.state.get();
            state.next_watch();
            self.state.set(state);
            self.descriptor_watch.borrow_mut().take();
            return;
        };
        if let Err(error) = self.watch_readable(fd) {
            let localizer = Localizer::with_locale(self.locale);
            tracing::warn!(%error, "{}", localizer.text(message_ids::DESCRIPTOR_WATCH));
        }
    }

    /// Arms the timer that runs the next tick.
    ///
    /// The timer already armed runs the tick no later than a new one would,
    /// so it is kept unless the new deadline is due earlier: arming another
    /// only leaves the runtime a timer to keep and fire for nothing.
    fn arm(self: &Rc<Self>, delay: Duration) {
        let mut state = self.state.get();
        let Some(generation) = state.arm(Instant::now() + delay) else {
            return;
        };
        self.state.set(state);
        let wakeups = Rc::clone(self);
        self.runtime.timers().once_after(
            delay,
            Box::new(move || {
                if wakeups.step(WakeEvent::Deadline { generation }) == WakeEffect::RunTick {
                    wakeups.wake();
                }
            }),
        );
    }
}
