// SPDX-License-Identifier: GPL-3.0-or-later
//! A window drop held back while the system's own drag tiling places the window.

use std::time::Instant;

use tessera_core::layout::WindowId;

use super::DropTarget;

/// A drop waiting for the system's tiler: handled once, at `until`, instead of one relayout
/// per frame the tiler writes (each of which Tessera would answer with its own write).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeldDrop {
    pub window: WindowId,
    pub target: DropTarget,
    pub until: Instant,
}

/// The one drop held back, if any.
///
/// Pattern: none; a single slot with three transitions (hold, cancel, release).
#[derive(Debug, Default)]
pub struct DropHold {
    held: Option<HeldDrop>,
}

impl DropHold {
    /// Holds `drop`. A second drop of the held window replaces the first (the release
    /// supersedes it); the drop of another window pushes the held one out, returned for
    /// the caller to settle.
    pub fn hold(&mut self, drop: HeldDrop) -> Option<HeldDrop> {
        self.held
            .replace(drop)
            .filter(|older| older.window != drop.window)
    }

    /// The pointer has `window` again: its next release is a drop of its own.
    pub fn cancel(&mut self, window: WindowId) {
        self.held.take_if(|held| held.window == window);
    }

    /// The held drop whose time came at `now`.
    pub fn take_due(&mut self, now: Instant) -> Option<HeldDrop> {
        self.held.take_if(|held| held.until <= now)
    }

    /// The window whose drop is held.
    pub fn window(&self) -> Option<WindowId> {
        self.held.map(|held| held.window)
    }

    /// The instant the held drop is due.
    pub fn deadline(&self) -> Option<Instant> {
        self.held.map(|held| held.until)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::operation::{Clock, TestClock};

    fn drop_of(window: u64, until: Instant) -> HeldDrop {
        HeldDrop {
            window: WindowId::new(window),
            target: DropTarget::Unknown,
            until,
        }
    }

    #[test]
    fn a_second_drop_of_the_same_window_replaces_the_first() {
        let clock = TestClock::default();
        let start = clock.now();
        let mut hold = DropHold::default();
        assert_eq!(hold.hold(drop_of(1, start)), None);
        clock.advance(Duration::from_millis(5));
        let later = clock.now();
        assert_eq!(hold.hold(drop_of(1, later)), None);
        assert_eq!(hold.deadline(), Some(later));
    }

    #[test]
    fn the_drop_of_another_window_pushes_the_held_one_out() {
        let clock = TestClock::default();
        let start = clock.now();
        let mut hold = DropHold::default();
        hold.hold(drop_of(1, start));
        assert_eq!(hold.hold(drop_of(2, start)), Some(drop_of(1, start)));
        assert_eq!(hold.window(), Some(WindowId::new(2)));
    }

    #[test]
    fn a_drop_is_released_only_when_due_and_cancelled_by_a_new_grab() {
        let clock = TestClock::default();
        let start = clock.now();
        let due = start + Duration::from_millis(400);
        let mut hold = DropHold::default();
        hold.hold(drop_of(1, due));
        assert_eq!(hold.take_due(start), None);
        clock.advance(Duration::from_millis(400));
        assert_eq!(hold.take_due(clock.now()), Some(drop_of(1, due)));
        assert_eq!(hold.window(), None);
        hold.hold(drop_of(1, due));
        hold.cancel(WindowId::new(2));
        assert!(hold.window().is_some());
        hold.cancel(WindowId::new(1));
        assert_eq!(hold.deadline(), None);
    }
}
