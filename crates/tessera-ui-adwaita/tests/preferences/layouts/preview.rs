// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The card of the layout shown has the same parts in both states: a title and a description;
/// on the layout in use the "In use" seal and no button, on another layout the "Use on" button
/// and no seal.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shown_card_has_the_same_parts_in_both_states() {
    each_page(|page| {
        let description_shown = |key: &str| {
            Page::labels(&page.shown_card())
                .iter()
                .any(|label| label.is_visible() && label.text() == en(key))
        };
        let seal_shown = || {
            Page::labels(&page.shown_card())
                .iter()
                .any(|label| label.is_visible() && label.text() == en("ui-layouts-in-use"))
        };
        // Wide is in use.
        assert!(
            description_shown("ui-layout-wide-description"),
            "description while in use"
        );
        assert!(seal_shown() && page.use_button().is_none());
        page.select(2);
        assert!(
            description_shown("ui-layout-maximized-description"),
            "description on another layout"
        );
        assert!(!seal_shown() && page.use_button().is_some_and(|b| b.is_visible()));
    });
}

/// A confirmed main pane size goes to the session. The drawing itself is not read back.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preview_follows_the_main_pane_controls() {
    each_page(|page| {
        let ratio = find_named(&page.scope, "session.main-pane-ratio")
            .expect("the main pane controls are on this page");
        support::confirm_number(&ratio, "70");
        support::wait_until(|| {
            page.emitted.borrow().last() == Some(&PreferencesChange::SetMainPaneRatio(70))
        });
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetMainPaneRatio(70))
        );
    });
}
