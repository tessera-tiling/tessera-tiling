// SPDX-License-Identifier: GPL-3.0-or-later
//! What the daemon loop and the poller threads share: the command queue, the reported events
//! and the timer/wake scheduler.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tessera_ui::{WakeRegistration, WakeTrigger};

use super::{HudCommand, PaneCommand, PaneEvent, Queued};

struct Periodic {
    next: Instant,
    every: Duration,
    dead: bool,
    callback: ThreadBound<Box<dyn FnMut() -> bool>>,
}

/// A timer callback box. The `Timers` trait hands out `Box<dyn FnMut() -> bool>`
/// without `Send` — its contract is one thread (the Qt provider keeps them on
/// the main thread). The shell only touches these boxes on the daemon thread:
/// `every`/`once_after` are called there and `tick` runs there. They are
/// claimed `Send` so the scheduler can sit in the shared state; nothing moves
/// them across threads in practice.
struct ThreadBound<T>(T);

// SAFETY: boxes reach the scheduler through its mutex and run one at a time on
// the daemon thread; the thread that created one never touches it again.
unsafe impl<T> Send for ThreadBound<T> {}

type OnceCallback = ThreadBound<Box<dyn FnOnce()>>;

#[derive(Default)]
struct SchedState {
    periodic: Vec<Periodic>,
    once: Vec<(Instant, OnceCallback)>,
    wakes: HashMap<u64, ThreadBound<Box<dyn FnMut() -> bool>>>,
    queued_wakes: VecDeque<u64>,
    next_id: u64,
    /// When the last [`Shared::tick`] returned.
    ran: Option<Instant>,
}

/// Everything the loop and the poller threads share.
pub(crate) struct Shared {
    pub(crate) guide_event: Mutex<Option<tessera_ui::panel::PanelEvent>>,
    pub(super) queue: Mutex<VecDeque<Queued>>,
    sched: Mutex<SchedState>,
    pub(super) events: Mutex<VecDeque<PaneEvent>>,
}

impl Shared {
    #[must_use]
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            guide_event: Mutex::new(None),
            queue: Mutex::new(VecDeque::new()),
            sched: Mutex::new(SchedState::default()),
            events: Mutex::new(VecDeque::new()),
        })
    }

    fn push(&self, queued: Queued) {
        self.queue.lock().expect("queue").push_back(queued);
    }

    pub(crate) fn guide(&self, panel: Option<super::guide::Placed>) {
        self.push(Queued::Guide(panel.map(Box::new)));
    }
    /// Keeps `event` for the guide, unless one that ended it waits already.
    pub(crate) fn guide_reports(&self, event: tessera_ui::panel::PanelEvent) {
        let mut waiting = self.guide_event.lock().unwrap();
        *waiting = Some(event.after(waiting.take()));
    }
    pub(crate) fn send_pane(&self, command: PaneCommand) {
        self.push(Queued::Pane(command));
    }

    /// What the painted windows reported since the last call.
    pub(crate) fn take_events(&self) -> VecDeque<PaneEvent> {
        std::mem::take(&mut *self.events.lock().expect("events"))
    }

    /// Queues an assistive technology's action on a pane window; callable from any thread.
    pub(crate) fn send_action(&self, window: iced::window::Id, request: accesskit::ActionRequest) {
        self.push(Queued::Action(window, request));
    }

    pub(crate) fn send(&self, command: HudCommand) {
        self.push(Queued::Cmd(command));
    }

    pub(crate) fn request_quit(&self) {
        self.push(Queued::Quit);
    }

    pub(crate) fn take_queue(&self) -> VecDeque<Queued> {
        std::mem::take(&mut *self.queue.lock().expect("queue"))
    }

    /// Runs the timer and wake callbacks due since the last call, on the loop
    /// thread. Callbacks run outside the lock so they may register more.
    pub(crate) fn tick(&self) {
        let now = Instant::now();
        let (due_once, mut periodic) = {
            let mut state = self.sched.lock().expect("sched");
            let (run, later): (Vec<_>, Vec<_>) = std::mem::take(&mut state.once)
                .into_iter()
                .partition(|(at, _)| *at <= now);
            state.once = later;
            let periodic = std::mem::take(&mut state.periodic);
            (run, periodic)
        };
        for (_, callback) in due_once {
            (callback.0)();
        }
        // The guard of the take must end before the loop: each turn locks again.
        let queued = std::mem::take(&mut self.sched.lock().expect("sched").queued_wakes);
        for id in queued {
            let Some(mut callback) = self.sched.lock().expect("sched").wakes.remove(&id) else {
                continue;
            };
            if (callback.0)() {
                self.sched.lock().expect("sched").wakes.insert(id, callback);
            }
        }
        for timer in &mut periodic {
            if timer.next <= now {
                timer.next = now + timer.every;
                if !(timer.callback.0)() {
                    timer.dead = true;
                }
            }
        }
        periodic.retain(|timer| !timer.dead);
        let mut state = self.sched.lock().expect("sched");
        state.periodic.append(&mut periodic);
        state.ran = Some(Instant::now());
    }

    /// Whether the tick due at `due` came due while the last one was still running. The library
    /// queues a tick every period, so a callback slower than the period would otherwise put ticks
    /// in front of every other message.
    pub(crate) fn stale(&self, due: Instant) -> bool {
        self.sched
            .lock()
            .expect("sched")
            .ran
            .is_some_and(|ran| due < ran)
    }

    pub(crate) fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        self.sched.lock().expect("sched").periodic.push(Periodic {
            next: Instant::now() + interval,
            every: interval,
            dead: false,
            callback: ThreadBound(callback),
        });
    }

    pub(crate) fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        self.sched
            .lock()
            .expect("sched")
            .once
            .push((Instant::now() + delay, ThreadBound(callback)));
    }
}

/// The wake halves; built from an `Arc<Shared>` so the closures own it.
pub(crate) fn register_wake(
    shared: &Arc<Shared>,
    callback: Box<dyn FnMut() -> bool>,
) -> (WakeRegistration, WakeTrigger) {
    let mut state = shared.sched.lock().expect("sched");
    state.next_id += 1;
    let id = state.next_id;
    state.wakes.insert(id, ThreadBound(callback));
    drop(state);
    let post = {
        let shared = Arc::clone(shared);
        move || {
            shared
                .sched
                .lock()
                .expect("sched")
                .queued_wakes
                .push_back(id);
        }
    };
    let unregister = {
        let shared = Arc::clone(shared);
        move || {
            shared.sched.lock().expect("sched").wakes.remove(&id);
        }
    };
    WakeRegistration::new(post, unregister)
}
