// SPDX-License-Identifier: GPL-3.0-or-later
//! The move shortcuts pressed in the same turn of the event loop as the click on a cycle row: the
//! page has drawn its rows again and the new row has not taken the focus yet.

use super::common::{gallery_model, open_panel};
use crate::support;
use crate::support::fixtures::{ALT, KEY_DOWN, KEY_UP, QmlProbe};
use tessera_ui::preferences::PreferencesChange;

/// Clicks the row at `clicked` of a cycle of two and hands `key` with Alt to the window before the
/// event loop runs: the two layouts change places, once.
fn click_then_move(clicked: usize, key: i32) {
    let probe = QmlProbe::write_file(
        "LayoutsDrag.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/LayoutsDrag.qml"
        )),
    );
    let mut model = gallery_model();
    let cycle = model.layouts.active_cycle.clone();
    // The page draws its rows again only when the click shows another layout.
    model.selected_layout = cycle[1 - clicked];
    let panel = open_panel(&probe.url, model);
    assert!(panel.root.invoke_text("clickRow", cycle[clicked].key(), 0));
    assert!(
        panel.root.press_key("", key, ALT, ""),
        "the shortcut was lost after the click"
    );
    support::settle();
    let sent: Vec<_> = panel
        .changes
        .borrow()
        .iter()
        .filter_map(|change| match change {
            PreferencesChange::SetLayoutCycle(cycle) => Some(cycle.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(sent, [vec![cycle[1], cycle[0]]]);
}

crate::support::qt_tests! {
    fn alt_down_in_the_same_turn_as_the_click_moves_the_row_later() {
        click_then_move(0, KEY_DOWN);
    }

    fn alt_up_in_the_same_turn_as_the_click_moves_the_row_earlier() {
        click_then_move(1, KEY_UP);
    }
}
