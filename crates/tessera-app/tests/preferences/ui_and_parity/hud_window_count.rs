// SPDX-License-Identifier: GPL-3.0-or-later
//! The managed-window count reaches the HUD only inside the layout card.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

/// A change of the managed-window count with no layout change shows no
/// notice: `enables-window-count-hud` adds the count to the layout card and
/// there is no standalone count message.
#[test]
fn a_count_change_without_a_layout_change_shows_no_notice() {
    use tessera_ui::preferences::PreferencesChange;

    let mut fx = fixture("layouts:\n  - tall\nenables-window-count-hud: true\n");
    let before = fx.session.state().managed_window_count();
    fx.take_feedback();

    let handled = fx
        .session
        .handle(Input::Preferences(PreferencesChange::MoveWindowToArea {
            window: tessera_core::layout::WindowId::new(1),
            area: 2,
        }));
    handled.result.unwrap();
    let ticked = fx.session.handle(Input::Tick);
    ticked.result.unwrap();

    assert_ne!(
        fx.session.state().managed_window_count(),
        before,
        "the move must change the count for this test to prove anything"
    );
    let shown: Vec<String> = handled
        .feedback
        .into_iter()
        .chain(ticked.feedback)
        .map(|notice| notice.text)
        .collect();
    assert!(
        shown.is_empty(),
        "a count change alone must not show a notice: {shown:?}"
    );
}
