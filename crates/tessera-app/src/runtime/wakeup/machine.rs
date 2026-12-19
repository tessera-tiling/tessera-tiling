// SPDX-License-Identifier: GPL-3.0-or-later
//! The loop's wake-up decisions as a pure state machine.
//!
//! `wakeup` owns the runtime handles and the timers. This module owns the
//! decisions: no clock, no I/O, no platform code. Callers pass in the events
//! and run the effects.

use std::time::{Duration, Instant};

use tessera_core::timing::HEARTBEAT;

/// How long the loop sleeps after a tick that started at `tick_started`,
/// given the session's nearest deadline as of `now`.
///
/// A deadline that passed before the tick began was already seen by it (the
/// tick reads the clock later), so it is not a reason to wake again: a
/// deadline that stays in the past, such as a hover the session refuses to
/// focus, would otherwise make the loop spin. A deadline the tick itself
/// set, such as events it left in the connection's buffer, is due at once.
pub fn next_wake(tick_started: Instant, now: Instant, deadline: Option<Instant>) -> Duration {
    let heartbeat = now + HEARTBEAT;
    let wake = deadline
        .filter(|deadline| *deadline > tick_started)
        .map_or(heartbeat, |deadline| deadline.min(heartbeat));
    wake.saturating_duration_since(now)
}

/// What happened to the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeEvent {
    /// The descriptor of watch `generation` is readable.
    Readable { generation: u64 },
    /// A watch could not be set up or was lost.
    WatchFailed,
    /// The timer of `generation` fired.
    Deadline { generation: u64 },
    /// The tick asked to end the loop.
    Stop,
}

/// What the caller does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeEffect {
    /// Nothing: the event is stale or the loop is stopped.
    Ignore,
    /// Run one tick, then arm the next timer.
    RunTick,
    /// End this watch: its backend was replaced or the loop stopped.
    EndWatch,
    /// Run the tick on the fixed poll instead.
    FallBackToPoll,
    /// Drop the watches, the timer and the tick.
    Release,
}

/// The generation counters and the stop flag.
///
/// A runtime timer cannot be cancelled, so a new timer replaces the previous
/// one by generation: an older timer fires and does nothing. A watch of an
/// older generation belongs to a backend that was replaced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WakeState {
    armed: u64,
    armed_at: Option<Instant>,
    watch: u64,
    stopped: bool,
}

impl WakeState {
    /// Whether the loop ended.
    pub fn stopped(&self) -> bool {
        self.stopped
    }

    /// The generation of the watch that may run the tick.
    pub fn watch(&self) -> u64 {
        self.watch
    }

    /// Starts a new watch and returns its generation; older watches end.
    pub fn next_watch(&mut self) -> u64 {
        self.watch = self.watch.wrapping_add(1);
        self.watch
    }

    /// Arms the timer due at `due` and returns its generation, or `None`.
    ///
    /// The timer already armed runs the tick no later than a new one would,
    /// so it is kept unless the new deadline is due earlier: arming another
    /// only leaves the runtime a timer to keep and fire for nothing.
    pub fn arm(&mut self, due: Instant) -> Option<u64> {
        if self.armed_at.is_some_and(|armed_at| armed_at <= due) {
            return None;
        }
        self.armed = self.armed.wrapping_add(1);
        self.armed_at = Some(due);
        Some(self.armed)
    }
}

/// Applies `event` to `state`.
pub fn wake_step(mut state: WakeState, event: WakeEvent) -> (WakeState, WakeEffect) {
    let effect = match event {
        WakeEvent::Readable { generation } => {
            if state.stopped || state.watch != generation {
                WakeEffect::EndWatch
            } else {
                WakeEffect::RunTick
            }
        }
        WakeEvent::WatchFailed => {
            state.next_watch();
            WakeEffect::FallBackToPoll
        }
        WakeEvent::Deadline { generation } => {
            if state.stopped || state.armed != generation {
                WakeEffect::Ignore
            } else {
                state.armed_at = None;
                WakeEffect::RunTick
            }
        }
        WakeEvent::Stop => {
            state.stopped = true;
            state.armed = state.armed.wrapping_add(1);
            state.armed_at = None;
            WakeEffect::Release
        }
    };
    (state, effect)
}
