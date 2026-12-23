// SPDX-License-Identifier: GPL-3.0-or-later
//! The two lines of the HUD are two named text styles, each a value of `DrawnValues`; the
//! thumbnail draws one piece per window the notice counts.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudNotice;
use tessera_ui::preview::tiles::hud_tiles;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::hud;
use tessera_ui::toolkit::names::DrawnText;

fn card(windows: Option<usize>) -> Tree {
    hud(&HudNotice::layout_card(
        LayoutId::Grid,
        Some("DP-1"),
        windows,
        &Localizer::with_locale("en"),
    ))
}

fn line<'a>(tree: &'a Tree, name: &str) -> &'a TreeNode {
    tree.nodes()
        .find(|node| node.id.to_string().ends_with(&format!("/lines/{name}")))
        .unwrap_or_else(|| panic!("the HUD has a {name} line"))
}

#[test]
fn the_title_and_the_detail_are_drawn_in_their_own_styles() {
    let tree = card(Some(3));
    assert_eq!(line(&tree, "title").drawn_text, Some(DrawnText::HudTitle));
    assert_eq!(line(&tree, "detail").drawn_text, Some(DrawnText::HudDetail));
    assert_eq!(tree.root().drawn_text, None);
}

#[test]
fn the_two_styles_differ_and_read_the_hud_card() {
    let drawn = DrawnValues::DEFAULT;
    let (title, detail) = (
        drawn.text(DrawnText::HudTitle),
        drawn.text(DrawnText::HudDetail),
    );
    assert_ne!(title, detail);
    assert_eq!(title.size, drawn.hud.title_font_size);
    assert_eq!(title.weight, drawn.hud.title_font_weight);
    assert_eq!(title.color, drawn.hud.text);
    assert_eq!(detail.size, drawn.hud.detail_font_size);
    assert_eq!(detail.weight, drawn.hud.detail_font_weight);
    assert_eq!(detail.color, drawn.hud.detail);
    assert!(
        title.weight.css() > detail.weight.css(),
        "the title is the heavier line"
    );
}

#[test]
fn a_floating_layout_draws_floating_pieces_and_every_other_layout_tiled_ones() {
    let miniature = |layout| {
        let tree = hud(&HudNotice::layout_card(
            layout,
            Some("DP-1"),
            Some(3),
            &Localizer::with_locale("en"),
        ));
        tree.nodes()
            .find_map(|node| node.miniature.clone())
            .expect("a layout card has a miniature")
    };
    let floats = miniature(LayoutId::Floating);
    assert!(floats.tiled.is_empty());
    assert_eq!(floats.floating.len(), hud_tiles(LayoutId::Floating).len());
    assert!(floats.floating.iter().all(|piece| !piece.main));
    let grid = miniature(LayoutId::Grid);
    assert!(grid.floating.is_empty());
    assert_eq!(grid.tiled.len(), hud_tiles(LayoutId::Grid).len());
}

/// The picture draws the thumbnail's own four windows
/// whatever count the second line says.
#[test]
fn the_thumbnail_draws_its_own_sample_whatever_the_count() {
    for windows in [Some(1), Some(3), Some(7), None] {
        let tree = card(windows);
        let preview = tree
            .nodes()
            .find(|node| node.kind == NodeKind::Preview)
            .expect("a layout card has a thumbnail");
        let miniature = preview.miniature.as_ref().expect("the thumbnail's pieces");
        assert_eq!(
            miniature.tiled.len(),
            hud_tiles(LayoutId::Grid).len(),
            "{windows:?}"
        );
    }
}
