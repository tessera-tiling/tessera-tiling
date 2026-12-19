// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform-neutral decoding of the pick by click, and the window a click names: which low-level keyboard input the shared
//! [`tessera_backend::facets::PickMachine`] sees, apart from the Win32 calls that observe it.
//!
//! `system` (Windows only) turns `WH_MOUSE_LL` / `WH_KEYBOARD_LL` records into
//! [`PickInput`], swallows what the machine says to swallow, and asks the OS which window lies
//! under the point of a `PickStep::Clicked`. Every press the pick sees and its release are
//! swallowed, the cancelling ones too (a right-button release would open a context menu below,
//! an X button release would send Back/Forward), so no orphan release reaches the window below.

#![cfg_attr(not(windows), allow(dead_code))]
use crate::hotkeys::VK_ESCAPE;
use crate::types::Hwnd;
use tessera_backend::facets::PickInput;
use tessera_core::rules::{PickCandidate, pick_candidate_eligible};

/// The pick meaning of a key press by virtual-key code; only Escape matters.
pub(crate) fn key_input(vk_code: u32) -> Option<PickInput> {
    (vk_code == VK_ESCAPE).then_some(PickInput::Escape)
}

/// The window a pick click names, if any. `hit` is what `WindowFromPoint` reports (the root
/// window and its process facts); `covering` is the process facts of the top-level window the
/// z-order puts at the point, disabled ones included. This function keeps no rule of its own:
/// [`pick_candidate_eligible`] owns the own-process rule.
pub(crate) fn pick_target(
    hit: Option<(Hwnd, PickCandidate)>,
    covering: Option<PickCandidate>,
    own_pid: u32,
) -> Option<Hwnd> {
    let (hwnd, candidate) = hit?;
    pick_candidate_eligible(own_pid, candidate, covering).then_some(hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_is_pick_input_and_other_keys_pass() {
        assert_eq!(
            key_input(crate::hotkeys::VK_ESCAPE),
            Some(PickInput::Escape)
        );
        assert_eq!(key_input(0x41), None);
    }
}

#[cfg(test)]
mod target_tests {
    use super::*;

    const OWN: u32 = 10;
    const PREFS: Hwnd = Hwnd::new(1);
    const BEHIND: Hwnd = Hwnd::new(2);

    fn candidate(process_id: u32, enabled: bool) -> PickCandidate {
        PickCandidate {
            process_id,
            enabled,
        }
    }

    #[test]
    fn a_hit_in_our_own_process_names_no_window() {
        assert_eq!(
            pick_target(Some((PREFS, candidate(OWN, true))), None, OWN),
            None
        );
    }

    #[test]
    fn a_disabled_window_of_ours_above_the_hit_names_no_window() {
        assert_eq!(
            pick_target(
                Some((BEHIND, candidate(99, true))),
                Some(candidate(OWN, false)),
                OWN
            ),
            None
        );
    }

    #[test]
    fn the_hit_stands_when_it_is_the_topmost_window() {
        assert_eq!(
            pick_target(
                Some((BEHIND, candidate(99, true))),
                Some(candidate(99, true)),
                OWN
            ),
            Some(BEHIND)
        );
    }

    #[test]
    fn an_enabled_window_of_ours_above_the_hit_names_no_window() {
        assert_eq!(
            pick_target(
                Some((BEHIND, candidate(99, true))),
                Some(candidate(OWN, true)),
                OWN
            ),
            None
        );
    }

    #[test]
    fn a_disabled_foreign_window_above_the_hit_is_not_ours_to_judge() {
        assert_eq!(
            pick_target(
                Some((BEHIND, candidate(99, true))),
                Some(candidate(98, false)),
                OWN
            ),
            Some(BEHIND)
        );
    }

    #[test]
    fn no_hit_names_no_window() {
        assert_eq!(pick_target(None, Some(candidate(OWN, false)), OWN), None);
        assert_eq!(pick_target(None, None, OWN), None);
    }

    #[test]
    fn without_a_stacked_window_the_hit_stands() {
        assert_eq!(
            pick_target(Some((BEHIND, candidate(99, true))), None, OWN),
            Some(BEHIND)
        );
    }

    #[test]
    fn the_disabled_preferences_window_is_skipped_and_the_next_click_names_the_other_application() {
        // First click: Preferences (ours, disabled) is stacked over the window the hit-test found.
        let over_preferences = pick_target(
            Some((BEHIND, candidate(99, true))),
            Some(candidate(OWN, false)),
            OWN,
        );
        assert_eq!(over_preferences, None);
        // Second click, where another application's window is the topmost: that window is named.
        let on_the_application = pick_target(
            Some((BEHIND, candidate(99, true))),
            Some(candidate(99, true)),
            OWN,
        );
        assert_eq!(on_the_application, Some(BEHIND));
    }
}
