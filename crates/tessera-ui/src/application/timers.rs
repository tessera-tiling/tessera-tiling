// SPDX-License-Identifier: GPL-3.0-or-later
//! Timers and cross-thread wake-ups on the provider's main context.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use super::lifecycle::UiRuntimeError;

/// Polls the GTK welcome installation job.
pub const GTK_WELCOME_POLL: Duration = Duration::from_millis(100);
/// Polls the Qt welcome installation job while the surface is mounted.
pub const QT_WELCOME_POLL: Duration = Duration::from_millis(80);
/// Refreshes a preferences page that follows the session.
pub const FOLLOW_REFRESH: Duration = Duration::from_secs(1);
/// Gives the compositor time to accept or reject a clipboard offer.
pub const CLIPBOARD_SETTLE: Duration = Duration::from_millis(150);
/// Queues iced activation after the event loop starts.
pub const ICED_ACTIVATION: Duration = Duration::from_millis(1);
/// Between two frames of what moves in an iced window, and between two tries of what a window is
/// not ready for yet.
pub const ICED_FRAME: Duration = Duration::from_millis(30);
/// Limits how long a modal question can wait unanswered.
pub const MODAL_ANSWER_LIMIT: Duration = Duration::from_secs(300);
/// Samples the shell for a failure while a modal question is pending.
pub const MODAL_FAILURE_POLL: Duration = Duration::from_millis(250);

/// A bounded wait for a shell mailbox. A ready result stops all further polling.
#[derive(Clone, Copy)]
pub struct MailboxWait {
    probes: u32,
    interval: Duration,
}

/// Wait used when opening a provider window.
pub const SHELL_OPEN_WAIT: MailboxWait = MailboxWait {
    probes: 100,
    interval: Duration::from_millis(100),
};
/// Wait used when sending a HUD or shell exit request.
pub const SHELL_READY_WAIT: MailboxWait = MailboxWait {
    probes: 200,
    interval: Duration::from_millis(50),
};

impl MailboxWait {
    /// Probes immediately, then sleeps on each miss, including the last.
    pub fn until<T>(
        self,
        mut probe: impl FnMut() -> Option<T>,
        mut sleep: impl FnMut(Duration),
    ) -> Option<T> {
        for _ in 0..self.probes {
            if let Some(result) = probe() {
                return Some(result);
            }
            sleep(self.interval);
        }
        None
    }
}

/// The one timer a [`WakeSchedule`] asks for. It stays the same value until the loop runs a turn,
/// so a provider may tell by it whether the timer it armed still stands.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ArmedTimer {
    /// When the next turn is due.
    pub at: Instant,
    turn: u64,
}

/// Decides when a loop without timers of its own runs its next turn. Without due work it arms
/// nothing: such a loop sleeps until something is posted to it.
#[derive(Debug, Default)]
pub struct WakeSchedule {
    frame: Option<Instant>,
    turn: u64,
}

impl WakeSchedule {
    /// The timer for the nearest of `deadlines` and, while something `moves`, of the next frame.
    /// Input between two frames does not put the frame off.
    pub fn arm(
        &mut self,
        now: Instant,
        moves: bool,
        deadlines: impl IntoIterator<Item = Instant>,
    ) -> Option<ArmedTimer> {
        self.frame = moves.then(|| self.frame.unwrap_or(now + ICED_FRAME));
        let at = deadlines.into_iter().chain(self.frame).min()?;
        Some(ArmedTimer {
            at,
            turn: self.turn,
        })
    }

    /// The loop ran a turn: the timer armed before it is spent.
    pub fn ran(&mut self) {
        self.frame = None;
        self.turn += 1;
    }
}

/// UI-thread lifetime guard. Dropping it cancels queued and future wake-ups.
pub struct WakeRegistration {
    active: Arc<AtomicBool>,
    unregister: Option<Box<dyn FnOnce()>>,
}

/// The only cross-thread part of a wake registration. Posting is always asynchronous.
#[derive(Clone)]
pub struct WakeTrigger {
    active: Arc<AtomicBool>,
    post: Arc<dyn Fn() + Send + Sync>,
}

impl WakeRegistration {
    /// Providers supply an asynchronous post and UI-thread source teardown.
    pub fn new(
        post: impl Fn() + Send + Sync + 'static,
        unregister: impl FnOnce() + 'static,
    ) -> (Self, WakeTrigger) {
        let active = Arc::new(AtomicBool::new(true));
        (
            Self {
                active: Arc::clone(&active),
                unregister: Some(Box::new(unregister)),
            },
            WakeTrigger {
                active,
                post: Arc::new(post),
            },
        )
    }
}

impl Drop for WakeRegistration {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
        if let Some(unregister) = self.unregister.take() {
            unregister();
        }
    }
}

impl WakeTrigger {
    /// Queues work on the provider's UI thread; a cancelled source is a silent no-op.
    pub fn trigger(&self) {
        if self.active.load(Ordering::Acquire) {
            (self.post)();
        }
    }
}

/// Timer and wake sources of the provider's main context, all below input and painting.
pub trait Timers {
    /// Runs `callback` every `interval` until it returns `false`.
    /// A provider without a timer source drops the request unrun.
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>);
    /// Registers a UI-thread callback, returning its lifetime guard and cross-thread trigger.
    /// Posting never runs inline, including before the loop starts. Returning `false`,
    /// dropping the guard or ending the loop unregisters it; later triggers do nothing.
    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError>;
    /// Runs `callback` once after `delay`. Same as [`Timers::every`]: a provider
    /// without a timer source drops the request unrun.
    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>);
}

#[cfg(test)]
mod tests {
    use super::{ICED_FRAME, WakeRegistration, WakeSchedule};
    use std::cell::Cell;
    use std::rc::Rc;

    use std::time::{Duration, Instant};

    #[test]
    fn idle_wait_arms_only_due_work_and_preserves_posted_wakes() {
        let mut schedule = WakeSchedule::default();
        let now = Instant::now();
        let (near, far) = (now + Duration::from_secs(1), now + Duration::from_secs(8));
        assert_eq!(schedule.arm(now, false, []), None, "nothing is due");

        let armed = schedule.arm(now, false, [far, near]).expect("work is due");
        assert_eq!(armed.at, near);
        assert_eq!(
            schedule.arm(now, false, [near]),
            Some(armed),
            "the timer stands while no turn ran"
        );
        let earlier = now + Duration::from_millis(1);
        let rearmed = schedule.arm(now, false, [near, earlier]);
        assert_eq!(rearmed.map(|timer| timer.at), Some(earlier));
        assert_eq!(schedule.arm(now, false, []), None, "the work was cancelled");

        schedule.ran();
        assert_ne!(
            schedule.arm(now, false, [near]),
            Some(armed),
            "a spent timer is armed anew, also for the same instant"
        );
    }

    #[test]
    fn frames_are_armed_only_while_something_moves() {
        let mut schedule = WakeSchedule::default();
        let now = Instant::now();
        let input = now + ICED_FRAME / 2;
        let at = |timer: Option<super::ArmedTimer>| timer.map(|timer| timer.at);
        assert_eq!(at(schedule.arm(now, true, [])), Some(now + ICED_FRAME));
        assert_eq!(
            at(schedule.arm(input, true, [])),
            Some(now + ICED_FRAME),
            "input does not put the frame off"
        );
        schedule.ran();
        assert_eq!(at(schedule.arm(input, true, [])), Some(input + ICED_FRAME));
        schedule.ran();
        assert_eq!(schedule.arm(input, false, []), None, "it stands still");
    }

    #[test]
    fn activation_refresh_and_clipboard_use_their_existing_deadlines() {
        use super::{CLIPBOARD_SETTLE, FOLLOW_REFRESH, ICED_ACTIVATION};
        let now = Cell::new(Duration::ZERO);
        let ready = |deadline| now.get() >= deadline;
        for (elapsed, expected) in [
            (0, [false, false, false, false]),
            (1, [true, false, false, false]),
            (30, [true, true, false, false]),
            (150, [true, true, true, false]),
            (1000, [true, true, true, true]),
        ] {
            now.set(Duration::from_millis(elapsed));
            assert_eq!(
                [
                    ICED_ACTIVATION,
                    ICED_FRAME,
                    CLIPBOARD_SETTLE,
                    FOLLOW_REFRESH
                ]
                .map(ready),
                expected
            );
        }
    }

    #[test]
    fn the_mailbox_cancels_waits_after_a_reply_and_ignores_a_late_reply() {
        use super::{SHELL_OPEN_WAIT, SHELL_READY_WAIT};
        for (wait, expected_poll) in [(SHELL_OPEN_WAIT, 100), (SHELL_READY_WAIT, 50)] {
            for available_at in [250, 10_000] {
                let now = Cell::new(0);
                let mut probes = Vec::new();
                let mut sleeps = Vec::new();
                let ready = wait.until(
                    || {
                        probes.push(now.get());
                        (now.get() >= available_at).then_some(now.get())
                    },
                    |delay| {
                        assert_eq!(delay, Duration::from_millis(expected_poll));
                        sleeps.push(now.get());
                        now.set(now.get() + expected_poll);
                    },
                );
                if available_at == 250 {
                    let accepted = 250_u64.div_ceil(expected_poll) * expected_poll;
                    assert_eq!(ready, Some(accepted));
                    assert_eq!(probes.split_last(), Some((&accepted, sleeps.as_slice())));
                } else {
                    assert_eq!(ready, None);
                    assert_eq!(now.get(), 10_000);
                    assert_eq!(probes, sleeps);
                }
            }
        }
    }

    #[test]
    fn wake_trigger_only_queues_and_unregistering_discards_pending_work() {
        let (send, receive) = std::sync::mpsc::channel();
        let active = Rc::new(Cell::new(true));
        let cancelled = Rc::clone(&active);
        let (registration, trigger) = WakeRegistration::new(
            move || {
                let _ = send.send(());
            },
            move || cancelled.set(false),
        );
        let calls = Rc::new(Cell::new(0));
        let seen = Rc::clone(&calls);
        let ui_thread = std::thread::current().id();
        let callback = move || {
            assert_eq!(std::thread::current().id(), ui_thread);
            seen.set(seen.get() + 1);
        };
        std::thread::spawn({
            let trigger = trigger.clone();
            move || trigger.trigger()
        })
        .join()
        .unwrap();
        assert_eq!(calls.get(), 0, "posting never calls inline");
        receive.try_recv().unwrap();
        if active.get() {
            callback();
        }
        assert_eq!(calls.get(), 1);
        trigger.trigger();
        drop(registration);
        receive.try_recv().unwrap();
        if active.get() {
            callback();
        }
        trigger.trigger();
        assert!(receive.try_recv().is_err());
        assert_eq!(calls.get(), 1);
    }
}
