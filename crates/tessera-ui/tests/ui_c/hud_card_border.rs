// SPDX-License-Identifier: GPL-3.0-or-later
//! The card's own border width is one logical value of the core
//! `HudCard`, not a measure a provider invents.

use tessera_ui::hud::HUD_CARD;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_test_support::test_support::drawn_leaves;

/// GTK (`border: none`, hud.rs:114), macOS (a masked material without a stroke,
/// hud_native.rs:184,247) and Windows (`fill_rounded(.., None, ..)`, hud_paint.rs:233) draw no
/// card outline today.
#[test]
fn the_card_draws_no_outline_by_default() {
    assert_eq!(HUD_CARD.border_width, 0);
    assert_eq!(DrawnValues::DEFAULT.hud.border_width, HUD_CARD.border_width);
}

#[test]
fn the_border_width_is_a_leaf_of_the_drawn_hud_tree() {
    let leaf = |values: &DrawnValues| {
        drawn_leaves(values)
            .into_iter()
            .find(|(path, _)| *path == "hud.border_width")
            .map(|(_, value)| value)
    };
    assert_eq!(leaf(&DrawnValues::DEFAULT).as_deref(), Some("0"));
    assert_eq!(
        leaf(&tessera_ui_test_support::test_support::DRAWN_PROBE).as_deref(),
        Some("211")
    );
}
