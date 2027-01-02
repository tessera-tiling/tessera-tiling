// SPDX-License-Identifier: GPL-3.0-or-later
//! What the daemon loop and the poller threads share: the command queue, the reported events
//! and the timer/wake scheduler.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tessera_ui::application::{ArmedTimer, WakeSchedule};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::{WakeRegistration, WakeTrigger};

use super::{HudCommand, LoopWaker, PaneCommand, PaneEvent, Queued};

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
    /// What runs at the end of every turn.
    turns: Vec<ThreadBound<Box<dyn FnMut()>>>,
    schedule: WakeSchedule,
    /// [`Shared::tick`] runs: the loop arms its timer after it, so what its callbacks register
    /// needs no post.
    ticking: bool,
}

/// Everything the loop and the poller threads share.
pub(crate) struct Shared {
    pub(crate) guide_event: Mutex<Option<tessera_ui::panel::PanelEvent>>,
    pub(super) queue: Mutex<VecDeque<Queued>>,
    sched: Mutex<SchedState>,
    events: Mutex<VecDeque<PaneEvent>>,
    pub(crate) waker: LoopWaker,
}

impl Shared {
    #[must_use]
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            guide_event: Mutex::new(None),
            queue: Mutex::new(VecDeque::new()),
            sched: Mutex::new(SchedState::default()),
            events: Mutex::new(VecDeque::new()),
            waker: LoopWaker::default(),
        })
    }

    fn push(&self, queued: Queued) {
        self.queue.lock().expect("queue").push_back(queued);
        self.waker.wake();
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

    /// The node that takes the focus of the pane `key` when the queue runs.
    pub(crate) fn focus_ahead(&self, key: u64) -> Option<NodeId> {
        let queue = self.queue.lock().expect("queue");
        queue.iter().rev().find_map(|queued| match queued {
            Queued::Pane(PaneCommand::Focus(pane, node)) if *pane == key => Some(node.clone()),
            _ => None,
        })
    }

    /// Keeps what a painted window reported for the page, which hears it in the next turn.
    pub(super) fn report(&self, event: PaneEvent) {
        self.events.lock().expect("events").push_back(event);
        self.waker.wake();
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
            state.ticking = true;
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
        let mut turns = std::mem::take(&mut self.sched.lock().expect("sched").turns);
        for turn in &mut turns {
            (turn.0)();
        }
        let mut state = self.sched.lock().expect("sched");
        state.periodic.append(&mut periodic);
        turns.append(&mut state.turns);
        state.turns = turns;
        state.schedule.ran();
        state.ticking = false;
    }

    /// The one timer the loop needs until its next turn: for the nearest callback, for the
    /// nearest of `deadlines`, or for the next frame while something `moves`.
    pub(crate) fn due(
        &self,
        moves: bool,
        deadlines: impl IntoIterator<Item = Instant>,
    ) -> Option<ArmedTimer> {
        let mut state = self.sched.lock().expect("sched");
        let SchedState {
            once,
            periodic,
            schedule,
            ..
        } = &mut *state;
        let once = once.iter().map(|(at, _)| *at);
        let callbacks = once.chain(periodic.iter().map(|timer| timer.next));
        schedule.arm(Instant::now(), moves, callbacks.chain(deadlines))
    }

    /// Runs `callback` at the end of every turn, after the timers and the wakes. It starts none.
    pub(crate) fn every_turn(&self, callback: Box<dyn FnMut()>) {
        let mut state = self.sched.lock().expect("sched");
        state.turns.push(ThreadBound(callback));
    }

    pub(crate) fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        let mut state = self.sched.lock().expect("sched");
        state.periodic.push(Periodic {
            next: Instant::now() + interval,
            every: interval,
            dead: false,
            callback: ThreadBound(callback),
        });
        self.rearm(&state);
    }

    pub(crate) fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        let mut state = self.sched.lock().expect("sched");
        let at = Instant::now() + delay;
        state.once.push((at, ThreadBound(callback)));
        self.rearm(&state);
    }

    /// Has the loop arm its timer for a callback that came between two turns.
    fn rearm(&self, state: &SchedState) {
        if !state.ticking {
            self.waker.wake();
        }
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
            shared.waker.wake();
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
