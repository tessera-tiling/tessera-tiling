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
mod tests;
