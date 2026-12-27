// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer hit-test of the session: when a resting pointer counts as entering a window.

use std::time::{Duration, Instant};

use tessera_backend::WindowId;
use tessera_backend::timing::BackendTimings;

/// The pointer hit-test: where the pointer was last seen and since when, whether that rest was
/// already resolved, the on-screen window (`T`, the adapter's own) it rested on, and the
/// managed window reported.
///
#[derive(Debug)]
pub struct HoverTracker<T> {
    settle: Duration,
    candidate: Option<((i32, i32), Instant)>,
    resolved: bool,
    top: Option<T>,
    entered: Option<WindowId>,
}

impl<T> HoverTracker<T> {
    pub fn new(settle: Duration) -> Self {
        Self {
            settle,
            candidate: None,
            resolved: false,
            top: None,
            entered: None,
        }
    }
}

impl<T> Default for HoverTracker<T> {
    fn default() -> Self {
        Self::new(BackendTimings::DEFAULT.hover_settle)
    }
}

impl<T: PartialEq> HoverTracker<T> {
    /// Whether the pointer at `point` has rested long enough, and this rest was not resolved
    /// yet: true once per rest, and never while a button is down (`button_down` is read only
    /// then, a drag is not a hover).
    pub fn rested(
        &mut self,
        point: (i32, i32),
        now: Instant,
        button_down: impl FnOnce() -> bool,
    ) -> bool {
        let Some(since) = tessera_backend::timing::hover_candidate_since(
            &mut self.candidate,
            &mut self.resolved,
            point,
            now,
        ) else {
            return false;
        };
        if !tessera_backend::timing::hover_rest_due(
            now.saturating_duration_since(since),
            self.settle,
            button_down,
        ) {
            return false;
        }
        self.resolved = true;
        true
    }
    /// Whether the pointer at `point` still rests where the last rest was resolved.
    pub fn still_rests(&self, point: (i32, i32)) -> bool {
        self.resolved && self.candidate.is_some_and(|(last, _)| last == point)
    }

    /// Records the window on top at the pointer; whether it is another than the last one.
    pub fn top_changed(&mut self, top: Option<T>) -> bool {
        if top == self.top {
            return false;
        }
        self.top = top;
        true
    }

    /// Records the managed window under the pointer (`None` for a window that is not one);
    /// the window to report as entered, if it is not the one already reported.
    pub fn entered(&mut self, entered: Option<WindowId>) -> Option<WindowId> {
        let report = entered.filter(|_| entered != self.entered);
        self.entered = entered;
        report
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn window(n: u64) -> WindowId {
        WindowId::new(n)
    }

    #[test]
    fn a_pointer_at_rest_resolves_once_after_the_settle_time_unless_a_button_is_down() {
        let settle = BackendTimings::DEFAULT.hover_settle;
        let mut hover = HoverTracker::<u8>::default();
        let t0 = Instant::now();
        let at = (10, 20);

        assert!(!hover.rested(at, t0, || false), "first sight of a point");
        assert!(
            !hover.rested(at, t0 + settle - Duration::from_millis(1), || false),
            "not rested long enough"
        );
        assert!(
            !hover.rested(at, t0 + settle, || true),
            "a button is down: a drag, not a hover"
        );
        assert!(hover.rested(at, t0 + settle, || false));
        assert!(
            !hover.rested(at, t0 + settle * 2, || false),
            "one resolution per rest"
        );
        assert!(!hover.rested((11, 20), t0 + settle * 3, || false), "moved");
        assert!(hover.rested((11, 20), t0 + settle * 4, || false));
    }

    #[test]
    fn the_window_under_the_pointer_is_reported_only_when_it_changes() {
        let mut hover = HoverTracker::<u8>::default();
        assert!(hover.top_changed(Some(1)));
        assert!(!hover.top_changed(Some(1)));
        assert!(hover.top_changed(None));
        assert!(hover.top_changed(Some(1)));
    }

    #[test]
    fn a_managed_window_is_entered_once_until_the_pointer_enters_another() {
        let mut hover = HoverTracker::<u8>::default();
        assert_eq!(hover.entered(Some(window(1))), Some(window(1)));
        assert_eq!(
            hover.entered(Some(window(1))),
            None,
            "the same window under a changed frame is not an entry"
        );
        assert_eq!(
            hover.entered(None),
            None,
            "an unmanaged window reports nothing"
        );
        assert_eq!(
            hover.entered(Some(window(1))),
            Some(window(1)),
            "back from an unmanaged window is an entry"
        );
        assert_eq!(hover.entered(Some(window(2))), Some(window(2)));
    }
}
