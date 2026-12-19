// SPDX-License-Identifier: GPL-3.0-or-later
//! Which refused frame requests must not be sent again.
//!
//! A window manager that clamped or ignored a request will answer an identical
//! one the same way while nothing about the window changed. Remembering the
//! refusal lets an adapter answer `Suppressed` without another round-trip. The
//! decision is the same for every backend; only the clock and the frame reads
//! are the adapter's.

use std::collections::HashMap;
use std::time::Instant;

use tessera_core::conciliation::REARM_FLOOR;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use super::GeometryOutcome;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Refusal {
    requested: Rect,
    effective: Rect,
    at: Instant,
}

/// The refusals remembered per window.
#[derive(Debug, Default)]
pub struct RefusalMemory {
    refusals: HashMap<WindowId, Refusal>,
}

impl RefusalMemory {
    /// Remembers `outcome` when it is a refusal; a window manager answer that
    /// applied the frame leaves the memory as it was.
    pub fn record(&mut self, outcome: &GeometryOutcome, at: Instant) {
        if outcome.status.is_refusal() {
            self.refusals.insert(
                outcome.window,
                Refusal {
                    requested: outcome.requested,
                    effective: outcome.effective,
                    at,
                },
            );
        }
    }

    /// True when `before` is the effective frame an identical earlier request
    /// for `window` was refused at. A refusal older than [`REARM_FLOOR`] is
    /// forgotten: the conciliator re-armed the order and it goes out again.
    pub fn repeats(&mut self, window: WindowId, target: Rect, before: Rect, now: Instant) -> bool {
        if self
            .refusals
            .get(&window)
            .is_some_and(|old| now.saturating_duration_since(old.at) >= REARM_FLOOR)
        {
            self.refusals.remove(&window);
        }
        self.refusals
            .get(&window)
            .is_some_and(|old| old.requested == target && old.effective == before)
    }

    /// Drops the refusal of `window`.
    pub fn forget(&mut self, window: WindowId) {
        self.refusals.remove(&window);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::facets::GeometryStatus;

    const WINDOW: WindowId = WindowId::new(7);

    fn rect(width: u32) -> Rect {
        Rect::new(0, 0, width, 100).expect("a positive frame")
    }

    fn refused(requested: Rect, effective: Rect, status: GeometryStatus) -> GeometryOutcome {
        GeometryOutcome::new(WINDOW, requested, effective, status)
    }

    #[test]
    fn a_clamped_request_repeats_only_from_the_same_frame() {
        let t0 = Instant::now();
        let mut memory = RefusalMemory::default();
        memory.record(&refused(rect(500), rect(400), GeometryStatus::Clamped), t0);
        assert!(memory.repeats(WINDOW, rect(500), rect(400), t0));
        assert!(!memory.repeats(WINDOW, rect(500), rect(300), t0));
        assert!(!memory.repeats(WINDOW, rect(600), rect(400), t0));
    }

    #[test]
    fn an_applied_outcome_is_not_remembered() {
        let t0 = Instant::now();
        let mut memory = RefusalMemory::default();
        memory.record(&refused(rect(500), rect(500), GeometryStatus::Applied), t0);
        assert!(!memory.repeats(WINDOW, rect(500), rect(500), t0));
    }

    #[test]
    fn a_refusal_is_forgotten_at_the_rearm_floor() {
        let t0 = Instant::now();
        let mut memory = RefusalMemory::default();
        memory.record(&refused(rect(500), rect(400), GeometryStatus::Rejected), t0);
        let just_before = t0 + REARM_FLOOR - Duration::from_millis(1);
        assert!(memory.repeats(WINDOW, rect(500), rect(400), just_before));
        assert!(!memory.repeats(WINDOW, rect(500), rect(400), t0 + REARM_FLOOR));
        assert!(!memory.repeats(WINDOW, rect(500), rect(400), t0));
    }

    #[test]
    fn forget_drops_the_refusal() {
        let t0 = Instant::now();
        let mut memory = RefusalMemory::default();
        memory.record(&refused(rect(500), rect(400), GeometryStatus::Clamped), t0);
        memory.forget(WINDOW);
        assert!(!memory.repeats(WINDOW, rect(500), rect(400), t0));
    }
}
