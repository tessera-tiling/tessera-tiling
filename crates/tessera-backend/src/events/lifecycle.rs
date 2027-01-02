// SPDX-License-Identifier: GPL-3.0-or-later
use crate::WindowId;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleState {
    Unmapped,
    Mapped,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleTransition {
    Mapped(WindowId),
    /// Minimized or withdrawn, not destroyed.
    Unmapped(WindowId),
    Destroyed(WindowId),
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    settled: LifecycleState,
    pending: Option<(LifecycleState, Instant)>,
}

/// Reparenting, workspace switches, and re-maps can flap visibility for a few milliseconds.
/// An opposite observation inside the debounce cancels the transition. Destruction is immediate
/// and terminal.
pub struct WindowLifecycle {
    debounce: Duration,
    windows: HashMap<WindowId, Entry>,
}

impl WindowLifecycle {
    pub fn new(debounce: Duration) -> Self {
        Self {
            debounce,
            windows: HashMap::new(),
        }
    }

    pub fn state(&self, window: WindowId) -> Option<LifecycleState> {
        self.windows.get(&window).map(|entry| entry.settled)
    }

    pub fn has_pending(&self) -> bool {
        self.windows.values().any(|entry| entry.pending.is_some())
    }

    /// The earliest pending transition lets the loop sleep until a debounce ends.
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

    pub fn on_destroy(&mut self, window: WindowId) -> Option<LifecycleTransition> {
        self.windows
            .remove(&window)
            .map(|_| LifecycleTransition::Destroyed(window))
    }

    fn observe(&mut self, window: WindowId, target: LifecycleState, now: Instant) {
        let entry = self.windows.entry(window).or_insert(Entry {
            settled: LifecycleState::Unmapped,
            pending: None,
        });
        if entry.settled == target {
            entry.pending = None;
        } else if entry.pending.is_none_or(|(pending, _)| pending != target) {
            entry.pending = Some((target, now));
        }
    }

    /// Reports settled transitions in window ID order so the output is deterministic.
    pub fn poll(&mut self, now: Instant) -> Vec<LifecycleTransition> {
        let mut settled = Vec::new();
        for (&window, entry) in &mut self.windows {
            if let Some((target, since)) = entry.pending
                && now.saturating_duration_since(since) >= self.debounce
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

    #[test]
    fn next_deadline_advances_to_the_next_pending_transition() {
        let start = Instant::now();
        let delay = Duration::from_millis(30);
        let mut lifecycle = WindowLifecycle::new(delay);
        assert_eq!(lifecycle.next_deadline(), None);
        lifecycle.on_map(WindowId::new(1), start);
        lifecycle.on_map(WindowId::new(2), start + Duration::from_millis(10));
        assert_eq!(lifecycle.next_deadline(), Some(start + delay));
        lifecycle.poll(start + delay);
        let next = start + delay + Duration::from_millis(10);
        assert_eq!(lifecycle.next_deadline(), Some(next));
        lifecycle.poll(next);
        assert_eq!(lifecycle.next_deadline(), None);
    }

    #[test]
    fn map_unmap_destroy_are_debounced_and_ordered() {
        let start = Instant::now();
        let mut lifecycle = WindowLifecycle::new(Duration::from_millis(30));
        let first = WindowId::new(30);
        let second = WindowId::new(10);
        lifecycle.on_map(first, start);
        lifecycle.on_map(second, start);
        assert!(lifecycle.poll(start + Duration::from_millis(29)).is_empty());
        assert_eq!(
            lifecycle.poll(start + Duration::from_millis(30)),
            vec![
                LifecycleTransition::Mapped(second),
                LifecycleTransition::Mapped(first)
            ]
        );
        lifecycle.on_unmap(first, start + Duration::from_millis(40));
        lifecycle.on_map(first, start + Duration::from_millis(45));
        assert!(!lifecycle.has_pending());
        lifecycle.on_unmap(first, start + Duration::from_millis(50));
        assert_eq!(
            lifecycle.on_destroy(first),
            Some(LifecycleTransition::Destroyed(first))
        );
        assert!(lifecycle.poll(start + Duration::from_secs(1)).is_empty());
    }
}
