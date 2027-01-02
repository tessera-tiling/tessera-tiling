// SPDX-License-Identifier: GPL-3.0-or-later
//! Focus-follows-mouse hysteresis: which hovered window takes focus and when the pointer may
//! be warped.

use std::time::{Duration, Instant};

use tessera_backend::WindowId;
use tessera_backend::timing::BackendTimings;

/// Tunable time constants for focus-follows-mouse.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MouseFocusConfig {
    /// How long the pointer must rest on a window before it takes focus.
    pub hover_delay: Duration,
    /// After a pointer-driven focus, the minimum time before the pointer may move focus to a
    /// *different* window (hysteresis against sweeping across several windows). Zero disables it.
    pub refocus_cooldown: Duration,
    /// Window after a pointer warp during which hover is ignored.
    pub warp_guard: Duration,
    /// Window after a pointer-driven focus during which warping is refused.
    pub focus_guard: Duration,
}

impl MouseFocusConfig {
    pub fn new(hover_delay: Duration) -> Self {
        let timings = BackendTimings::DEFAULT;
        Self {
            hover_delay,
            refocus_cooldown: timings.refocus_cooldown,
            warp_guard: timings.warp_guard,
            focus_guard: timings.focus_guard,
        }
    }
}

impl Default for MouseFocusConfig {
    fn default() -> Self {
        Self::new(BackendTimings::DEFAULT.hover_focus_delay)
    }
}

/// Clock-injected pointer hysteresis for focus-follows-mouse: which hovered window takes focus
/// and when the pointer may be warped. It holds no timer and no window system.
///
/// Pattern: state machine. A hover candidate becomes a focus once it rested for the hover delay
/// outside the warp guard; a warp is refused while a button is held or right after a focus.
#[derive(Debug)]
pub struct MouseFocusFilter {
    config: MouseFocusConfig,
    candidate: Option<(WindowId, Instant)>,
    emitted: bool,
    last_focus: Option<(WindowId, Instant)>,
    last_warp: Option<Instant>,
}

impl MouseFocusFilter {
    pub const fn new(config: MouseFocusConfig) -> Self {
        Self {
            config,
            candidate: None,
            emitted: false,
            last_focus: None,
            last_warp: None,
        }
    }

    pub const fn clear_hover(&mut self) {
        self.candidate = None;
        self.emitted = false;
    }

    pub const fn record_warp(&mut self, now: Instant) {
        self.last_warp = Some(now);
        self.clear_hover();
    }

    /// Whether the pointer may be warped now: no button is held and no pointer-driven focus
    /// happened within the focus guard.
    pub fn can_warp(&self, button_held: bool, now: Instant) -> bool {
        tessera_backend::timing::pointer_warp_allowed(button_held)
            && self.last_focus.is_none_or(|(_, then)| {
                tessera_backend::timing::pointer_warp_guard_elapsed(
                    now.saturating_duration_since(then),
                    self.config.focus_guard,
                )
            })
    }

    /// The pointer is over `target` at `now`; whether it takes focus now.
    pub fn should_focus(&mut self, target: WindowId, now: Instant) -> bool {
        if self.last_warp.is_some_and(|then| {
            !tessera_backend::timing::pointer_warp_guard_elapsed(
                now.saturating_duration_since(then),
                self.config.warp_guard,
            )
        }) {
            return false;
        }
        let Some(since) = tessera_backend::timing::hover_candidate_since(
            &mut self.candidate,
            &mut self.emitted,
            target,
            now,
        ) else {
            return false;
        };
        if tessera_backend::timing::hover_focus_due(
            now.saturating_duration_since(since),
            self.config.hover_delay,
        ) && tessera_backend::timing::pointer_refocus_allowed(
            target,
            self.last_focus,
            now,
            self.config.refocus_cooldown,
        ) {
            self.emitted = true;
            self.last_focus = Some((target, now));
            return true;
        }
        false
    }

    pub fn candidate(&self) -> Option<WindowId> {
        self.candidate.map(|(window, _)| window)
    }

    /// When the hovered candidate may first be focused: the hover delay, pushed back by the
    /// refocus cooldown. `None` without a candidate, or once it was focused. The warp guard
    /// needs no term: a candidate is only taken outside it.
    pub fn next_deadline(&self) -> Option<Instant> {
        let (window, since) = self.candidate.filter(|_| !self.emitted)?;
        Some(tessera_backend::timing::pointer_focus_deadline(
            window,
            since,
            self.config.hover_delay,
            self.last_focus,
            self.config.refocus_cooldown,
        ))
    }
}

#[cfg(test)]
mod tests {
    use tessera_core::ops::{DRAG_POLL, LIFECYCLE_DEBOUNCE};

    use super::*;

    #[test]
    fn the_defaults_are_the_documented_timings() {
        let config = MouseFocusConfig::default();
        let timings = BackendTimings::DEFAULT;
        assert_eq!(config.hover_delay, timings.hover_focus_delay);
        assert_eq!(config.refocus_cooldown, timings.refocus_cooldown);
        assert_eq!(config.warp_guard, timings.warp_guard);
        assert_eq!(config.focus_guard, timings.focus_guard);
        assert_eq!(LIFECYCLE_DEBOUNCE, Duration::from_millis(30));
        assert_eq!(DRAG_POLL, Duration::from_millis(16));
    }

    /// The loop wakes when a hovered window may be focused: after the hover delay, and not
    /// again once focused or while the pointer is in the warp guard.
    #[test]
    fn a_hover_candidate_is_due_after_the_hover_delay() {
        let start = Instant::now();
        let window = WindowId::new(3);
        let timings = BackendTimings::DEFAULT;
        let mut filter = MouseFocusFilter::new(MouseFocusConfig::default());
        assert_eq!(filter.next_deadline(), None);

        assert!(!filter.should_focus(window, start));
        let due = start + timings.hover_focus_delay;
        assert_eq!(filter.next_deadline(), Some(due));
        assert!(!filter.should_focus(window, due - Duration::from_millis(1)));
        assert!(filter.should_focus(window, due));
        assert_eq!(filter.next_deadline(), None, "already focused");

        filter.record_warp(due);
        assert!(!filter.should_focus(window, due + timings.warp_guard - Duration::from_millis(1)));
        assert_eq!(filter.next_deadline(), None, "no candidate in the guard");
        let after = due + timings.warp_guard;
        assert!(
            !filter.should_focus(window, after),
            "the guard ended: a new rest starts"
        );
        assert!(filter.should_focus(window, after + timings.hover_focus_delay));
    }

    #[test]
    fn a_warp_is_refused_with_a_button_held_or_right_after_a_pointer_focus() {
        let start = Instant::now();
        let window = WindowId::new(9);
        let timings = BackendTimings::DEFAULT;
        let mut filter = MouseFocusFilter::new(MouseFocusConfig::default());
        assert!(filter.can_warp(false, start));
        assert!(!filter.can_warp(true, start), "button held");

        filter.should_focus(window, start);
        let focused = start + timings.hover_focus_delay;
        assert!(filter.should_focus(window, focused));
        assert!(!filter.can_warp(
            false,
            focused + timings.focus_guard - Duration::from_millis(1)
        ));
        assert!(filter.can_warp(false, focused + timings.focus_guard));
    }

    #[test]
    fn the_refocus_cooldown_delays_only_a_switch_to_another_window() {
        let start = Instant::now();
        let (first, second) = (WindowId::new(1), WindowId::new(2));
        let hover_delay = BackendTimings::DEFAULT.hover_focus_delay;
        let cooldown = Duration::from_millis(400);
        let mut filter = MouseFocusFilter::new(MouseFocusConfig {
            refocus_cooldown: cooldown,
            ..MouseFocusConfig::default()
        });
        filter.should_focus(first, start);
        let focused = start + hover_delay;
        assert!(filter.should_focus(first, focused));

        let hover = focused + Duration::from_millis(10);
        filter.should_focus(second, hover);
        assert_eq!(filter.next_deadline(), Some(focused + cooldown));
        assert!(!filter.should_focus(second, hover + hover_delay));
        assert!(filter.should_focus(second, focused + cooldown));
    }

    #[test]
    fn a_hover_focuses_once_and_a_leave_starts_a_new_rest() {
        let t0 = Instant::now();
        let window = WindowId::new(1);
        let mut filter = MouseFocusFilter::new(MouseFocusConfig::new(Duration::from_millis(80)));
        assert!(!filter.should_focus(window, t0));
        assert!(!filter.should_focus(window, t0 + Duration::from_millis(79)));
        assert!(filter.should_focus(window, t0 + Duration::from_millis(80)));
        assert!(!filter.should_focus(window, t0 + Duration::from_millis(400)));

        filter.clear_hover();
        assert_eq!(filter.candidate(), None);
        assert!(!filter.should_focus(window, t0 + Duration::from_millis(500)));
    }
}
