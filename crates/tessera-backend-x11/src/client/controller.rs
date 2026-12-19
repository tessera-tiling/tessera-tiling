// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry request encoding and reconciliation, and the window lifecycle debounce.

mod geometry_controller;

// `focus` is private: the pointer-warp tests reach this helper through here.
pub use crate::contracts::focus::calculate_warp_coordinates;
pub use geometry_controller::{GeometryController, XSession, encode_frame_request};

use std::collections::HashMap;
use std::time::{Duration, Instant};

use tessera_backend::operation::{Clock, OperationId};
use tessera_backend::{BackendError, GeometryOutcome, GeometryStatus, WindowId};
use tessera_core::geometry::Rect;
use x11rb::protocol::xproto::{ConfigureWindowAux, Window};
use x11rb::rust_connection::RustConnection;

/// Settled visibility of a client window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleState {
    Unmapped,
    Mapped,
}

/// A lifecycle change that survived the debounce window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleTransition {
    /// Settled `Unmapped -> Mapped`.
    Mapped(WindowId),
    /// Settled `Mapped -> Unmapped` (minimize, desktop switch, withdraw). Not a
    /// destruction: the client may be mapped again.
    Unmapped(WindowId),
    /// `DestroyNotify`: terminal, never debounced.
    Destroyed(WindowId),
}

#[derive(Clone, Copy, Debug)]
struct LifecycleEntry {
    settled: LifecycleState,
    pending: Option<(LifecycleState, Instant)>,
}

/// Clock-injected window lifecycle state machine.
///
/// `MapNotify`/`UnmapNotify` pairs are noisy: reparenting, workspace switches
/// and re-maps flap a window for a few milliseconds. A transition is reported
/// only after it stayed stable for the debounce interval; an opposite event
/// inside the interval cancels it. `DestroyNotify` is immediate and terminal.
pub struct WindowLifecycle {
    debounce: Duration,
    windows: HashMap<WindowId, LifecycleEntry>,
}

impl WindowLifecycle {
    pub fn new(debounce: Duration) -> Self {
        Self {
            debounce,
            windows: HashMap::new(),
        }
    }

    pub fn debounce(&self) -> Duration {
        self.debounce
    }

    pub fn state(&self, window: WindowId) -> Option<LifecycleState> {
        self.windows.get(&window).map(|entry| entry.settled)
    }

    /// Whether any transition still waits for its debounce interval.
    pub fn has_pending(&self) -> bool {
        self.windows.values().any(|entry| entry.pending.is_some())
    }

    /// When the oldest pending transition has been stable for the debounce
    /// interval, so the drain at that instant commits it.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.windows
            .values()
            .filter_map(|entry| entry.pending.map(|(_, since)| since + self.debounce))
            .min()
    }

    pub fn on_map(&mut self, window: WindowId, now: Instant) {
        self.observe(window, LifecycleState::Mapped, now);
    }

    pub fn on_unmap(&mut self, window: WindowId, now: Instant) {
        self.observe(window, LifecycleState::Unmapped, now);
    }

    /// Terminal event: returns a transition only for a window seen before.
    pub fn on_destroy(&mut self, window: WindowId) -> Option<LifecycleTransition> {
        self.windows
            .remove(&window)
            .map(|_| LifecycleTransition::Destroyed(window))
    }

    fn observe(&mut self, window: WindowId, target: LifecycleState, now: Instant) {
        let entry = self.windows.entry(window).or_insert(LifecycleEntry {
            settled: LifecycleState::Unmapped,
            pending: None,
        });
        if entry.settled == target {
            // The opposite transition flapped back: cancel it.
            entry.pending = None;
        } else if entry.pending.is_none_or(|(pending, _)| pending != target) {
            entry.pending = Some((target, now));
        }
    }

    /// Commits every transition that has been stable for the debounce
    /// interval, ordered by window id for deterministic output.
    pub fn poll(&mut self, now: Instant) -> Vec<LifecycleTransition> {
        let debounce = self.debounce;
        let mut settled = Vec::new();
        for (&window, entry) in &mut self.windows {
            if let Some((target, since)) = entry.pending
                && now.saturating_duration_since(since) >= debounce
            {
                entry.settled = target;
                entry.pending = None;
                settled.push(match target {
                    LifecycleState::Mapped => LifecycleTransition::Mapped(window),
                    LifecycleState::Unmapped => LifecycleTransition::Unmapped(window),
                });
            }
        }
        settled.sort_by_key(|transition| match transition {
            LifecycleTransition::Mapped(id)
            | LifecycleTransition::Unmapped(id)
            | LifecycleTransition::Destroyed(id) => id.raw(),
        });
        settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loop sleeps until a debounce ends, so it reports the instant it is due.
    #[test]
    fn debounces_report_when_they_are_due() {
        let start = Instant::now();
        let mut lifecycle = WindowLifecycle::new(Duration::from_millis(30));
        assert_eq!(lifecycle.next_deadline(), None);
        lifecycle.on_map(WindowId::new(1), start);
        lifecycle.on_map(WindowId::new(2), start + Duration::from_millis(10));
        assert_eq!(
            lifecycle.next_deadline(),
            Some(start + Duration::from_millis(30))
        );
        lifecycle.poll(start + Duration::from_millis(30));
        assert_eq!(
            lifecycle.next_deadline(),
            Some(start + Duration::from_millis(40))
        );
        lifecycle.poll(start + Duration::from_millis(40));
        assert_eq!(lifecycle.next_deadline(), None);
    }
}
