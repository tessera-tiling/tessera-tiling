// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts of the HUD use named text styles, each a value of `DrawnValues`; the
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

/// A text without a style takes the ink of the desktop theme, which the dark card can hide.
#[test]
fn every_text_of_a_swap_comparison_takes_its_type_from_the_card() {
    use tessera_ui::hud::HudPictureSource;
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::toolkit::hud::HudParts;
    let mut notice = HudNotice::told(Level::Info, "offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    let tree = hud(&notice);
    let parts = HudParts::of(&tree)
        .and_then(|parts| parts.comparison)
        .expect("an offer compares two layouts");
    let drawn = DrawnValues::DEFAULT;
    let values = |node: &TreeNode| {
        let style = node
            .drawn_text
            .unwrap_or_else(|| panic!("{} names no text style", node.id));
        assert_ne!(style, DrawnText::HudTitle, "{} is no title", node.id);
        let text = drawn.text(style);
        (text.size, text.weight, text.color)
    };
    let card = drawn.hud;
    for secondary in [parts.now_caption, parts.suggested_caption, parts.arrow] {
        assert_eq!(
            values(secondary),
            (card.detail_font_size, card.detail_font_weight, card.detail)
        );
    }
    for name in [parts.now_name, parts.suggested_name] {
        assert_eq!(
            values(name),
            (card.detail_font_size, card.title_font_weight, card.text)
        );
    }
    assert!(parts.arrow.decorative);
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
