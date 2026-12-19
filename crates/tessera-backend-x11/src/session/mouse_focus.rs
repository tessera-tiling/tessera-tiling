// SPDX-License-Identifier: GPL-3.0-or-later
//! Focus-follows-mouse hysteresis: which hovered window takes focus and when the pointer may
//! be warped.

use std::time::{Duration, Instant};

use tessera_backend::WindowId;
use tessera_core::ops::{FOCUS_GUARD, HOVER_FOCUS_DELAY, REFOCUS_COOLDOWN, WARP_GUARD};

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
    pub const fn new(hover_delay: Duration) -> Self {
        Self {
            hover_delay,
            refocus_cooldown: REFOCUS_COOLDOWN,
            warp_guard: WARP_GUARD,
            focus_guard: FOCUS_GUARD,
        }
    }
}

impl Default for MouseFocusConfig {
    fn default() -> Self {
        Self::new(HOVER_FOCUS_DELAY)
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

    pub const fn config(&self) -> MouseFocusConfig {
        self.config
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
        !button_held
            && self.last_focus.is_none_or(|(_, then)| {
                now.saturating_duration_since(then) >= self.config.focus_guard
            })
    }

    /// The pointer is over `target` at `now`; whether it takes focus now.
    pub fn should_focus(&mut self, target: WindowId, now: Instant) -> bool {
        if self
            .last_warp
            .is_some_and(|then| now.saturating_duration_since(then) < self.config.warp_guard)
        {
            return false;
        }
        match self.candidate {
            Some((window, since)) if window == target => {
                if !self.emitted
                    && now.saturating_duration_since(since) >= self.config.hover_delay
                    && self.cooldown_elapsed(target, now)
                {
                    self.emitted = true;
                    self.last_focus = Some((target, now));
                    return true;
                }
            }
            _ => {
                self.candidate = Some((target, now));
                self.emitted = false;
            }
        }
        false
    }

    /// Hysteresis only guards a switch to another window; re-focusing the window that already
    /// got pointer focus is never delayed.
    fn cooldown_elapsed(&self, target: WindowId, now: Instant) -> bool {
        self.last_focus.is_none_or(|(window, then)| {
            window == target || now.saturating_duration_since(then) >= self.config.refocus_cooldown
        })
    }

    pub fn candidate(&self) -> Option<WindowId> {
        self.candidate.map(|(window, _)| window)
    }

    /// When the hovered candidate may first be focused: the hover delay, pushed back by the
    /// refocus cooldown. `None` without a candidate, or once it was focused. The warp guard
    /// needs no term: a candidate is only taken outside it.
    pub fn next_deadline(&self) -> Option<Instant> {
        let (window, since) = self.candidate.filter(|_| !self.emitted)?;
        let mut due = since + self.config.hover_delay;
        if let Some((focused, then)) = self.last_focus
            && focused != window
        {
            due = due.max(then + self.config.refocus_cooldown);
        }
        Some(due)
    }
}

#[cfg(test)]
mod tests {
    use tessera_core::ops::{DRAG_POLL, LIFECYCLE_DEBOUNCE};

    use super::*;

    #[test]
    fn the_defaults_are_the_documented_timings() {
        let config = MouseFocusConfig::default();
        assert_eq!(config.hover_delay, Duration::from_millis(150));
        assert_eq!(config.refocus_cooldown, Duration::ZERO);
        assert_eq!(config.warp_guard, Duration::from_millis(250));
        assert_eq!(config.focus_guard, Duration::from_millis(500));
        assert_eq!(LIFECYCLE_DEBOUNCE, Duration::from_millis(30));
        assert_eq!(DRAG_POLL, Duration::from_millis(16));
    }

    /// The loop wakes when a hovered window may be focused: after the hover delay, and not
    /// again once focused or while the pointer is in the warp guard.
    #[test]
    fn a_hover_candidate_is_due_after_the_hover_delay() {
        let start = Instant::now();
        let window = WindowId::new(3);
        let mut filter = MouseFocusFilter::new(MouseFocusConfig::default());
        assert_eq!(filter.next_deadline(), None);

        assert!(!filter.should_focus(window, start));
        let due = start + HOVER_FOCUS_DELAY;
        assert_eq!(filter.next_deadline(), Some(due));
        assert!(!filter.should_focus(window, due - Duration::from_millis(1)));
        assert!(filter.should_focus(window, due));
        assert_eq!(filter.next_deadline(), None, "already focused");

        filter.record_warp(due);
        assert!(!filter.should_focus(window, due + WARP_GUARD - Duration::from_millis(1)));
        assert_eq!(filter.next_deadline(), None, "no candidate in the guard");
        let after = due + WARP_GUARD;
        assert!(
            !filter.should_focus(window, after),
            "the guard ended: a new rest starts"
        );
        assert!(filter.should_focus(window, after + HOVER_FOCUS_DELAY));
    }

    #[test]
    fn a_warp_is_refused_with_a_button_held_or_right_after_a_pointer_focus() {
        let start = Instant::now();
        let window = WindowId::new(9);
        let mut filter = MouseFocusFilter::new(MouseFocusConfig::default());
        assert!(filter.can_warp(false, start));
        assert!(!filter.can_warp(true, start), "button held");

        filter.should_focus(window, start);
        let focused = start + HOVER_FOCUS_DELAY;
        assert!(filter.should_focus(window, focused));
        assert!(!filter.can_warp(false, focused + FOCUS_GUARD - Duration::from_millis(1)));
        assert!(filter.can_warp(false, focused + FOCUS_GUARD));
    }

    #[test]
    fn the_refocus_cooldown_delays_only_a_switch_to_another_window() {
        let start = Instant::now();
        let (first, second) = (WindowId::new(1), WindowId::new(2));
        let cooldown = Duration::from_millis(400);
        let mut filter = MouseFocusFilter::new(MouseFocusConfig {
            refocus_cooldown: cooldown,
            ..MouseFocusConfig::default()
        });
        filter.should_focus(first, start);
        let focused = start + HOVER_FOCUS_DELAY;
        assert!(filter.should_focus(first, focused));

        let hover = focused + Duration::from_millis(10);
        filter.should_focus(second, hover);
        assert_eq!(filter.next_deadline(), Some(focused + cooldown));
        assert!(!filter.should_focus(second, hover + HOVER_FOCUS_DELAY));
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
