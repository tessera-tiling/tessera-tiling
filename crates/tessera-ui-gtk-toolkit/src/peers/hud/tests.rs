// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::display_available;
use gtk4::cairo::{Context, Format, ImageSurface};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HUD_SCHEME, Hud, HudNotice};

fn resolved_miniature(mini: &Miniature, drawn: DrawnValues) -> ResolvedNode {
    use tessera_ui::toolkit::{
        component::{NodeKind, TreeNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let node = TreeNode::new(
        NodeId::root(Surface::Hud).child("preview"),
        NodeKind::Preview,
    )
    .with_miniature(mini.clone());
    ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: drawn.hud.thumbnail_width,
            height: drawn.hud.thumbnail_height(),
        }),
        &Localizer::with_locale("en"),
        Rc::new(drawn),
    )
}

/// The pixels the thumbnail of `miniature` paints, with `drawn`, on a canvas of the card's
/// size.
fn painted_with(miniature: &Miniature, drawn: DrawnValues) -> Vec<u8> {
    let (width, height) = thumbnail_size(&drawn);
    let mut surface = ImageSurface::create(Format::ARgb32, width, height).expect("a surface");
    let cr = Context::new(&surface).expect("a context");
    gtk4::init().expect("GTK display required");
    let area = gtk4::DrawingArea::new();
    thumbnail_painter(
        resolved_miniature(miniature, drawn),
        super::super::factory::Style::install(),
    )(&area, &cr, f64::from(width), f64::from(height), miniature);
    drop(cr);
    surface.data().expect("the pixels").to_vec()
}

fn painted(miniature: &Miniature) -> Vec<u8> {
    painted_with(miniature, DrawnValues::DEFAULT)
}

fn miniature_of(layout: LayoutId) -> Miniature {
    let card = HudNotice::layout_card(layout, None, Some(3), &Localizer::with_locale("en"));
    Hud::tree(&card)
        .nodes()
        .find_map(|node| node.miniature.clone())
        .expect("a layout card carries the miniature of its thumbnail")
}

#[test]
fn artwork_hud_thumbnail_matches_neutral_painted_result() {
    gtk4::init().unwrap();
    let mini = miniature_of(LayoutId::Tall);
    let (w, h) = thumbnail_size(&DrawnValues::DEFAULT);
    let context = tessera_ui::preview::artwork::PictureContext {
        // The area of `painted` has no window, so its own scheme is light.
        dark: HUD_SCHEME.is_dark(),
        high_contrast: false,
        size: (f64::from(w), f64::from(h)),
        playback: tessera_ui::preview::artwork::Playback::Still,
    };
    let expected = resolved_miniature(&mini, DrawnValues::DEFAULT)
        .picture_artwork(context)
        .unwrap()
        .paint(w as u32, h as u32)
        .unwrap();
    let actual = painted(&mini);
    let mut errors = 0;
    for (a, p) in actual
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.pixels.rgba.as_chunks::<4>().0)
    {
        let c = |v: u8| ((u16::from(v) * u16::from(p[3]) + 127) / 255) as u8;
        let want = [c(p[2]), c(p[1]), c(p[0]), p[3]];
        if a.iter().zip(want).any(|(v, w)| v.abs_diff(w) > 1) {
            errors += 1;
        }
    }
    assert!(errors < (w * h / 200) as usize, "{errors} incorrect pixels");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_floating_layout_draws_its_windows_over_the_empty_canvas() {
    if !display_available("the_floating_layout_draws_its_windows_over_the_empty_canvas") {
        return;
    }
    gtk4::test_synced(|| {
        let floating = miniature_of(LayoutId::Floating);
        assert!(
            floating.tiled.is_empty() && !floating.floating.is_empty(),
            "the core puts the windows of a floating layout in the floating pieces"
        );
        let empty = Miniature {
            floating: Vec::new(),
            ..floating.clone()
        };
        assert_ne!(painted(&floating), painted(&empty));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_tiled_layout_still_draws_its_windows() {
    if !display_available("a_tiled_layout_still_draws_its_windows") {
        return;
    }
    gtk4::test_synced(|| {
        let tiled = miniature_of(LayoutId::Tall);
        let empty = Miniature {
            tiled: Vec::new(),
            ..tiled.clone()
        };
        assert_ne!(painted(&tiled), painted(&empty));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_floating_window_is_outlined_with_the_dash_of_the_card() {
    if !display_available("a_floating_window_is_outlined_with_the_dash_of_the_card") {
        return;
    }
    gtk4::test_synced(|| {
        let floating = miniature_of(LayoutId::Floating);
        let as_tiled = Miniature {
            tiled: floating.floating.clone(),
            floating: Vec::new(),
            ..floating.clone()
        };
        // The approved card draws its tiles without a border; the dash is the outline.
        let mut drawn = DrawnValues::DEFAULT;
        drawn.hud.tile_border_width = 1.0;
        assert_ne!(
            painted_with(&floating, drawn),
            painted_with(&as_tiled, drawn),
            "the same windows float dashed and tile solid"
        );
    });
}
