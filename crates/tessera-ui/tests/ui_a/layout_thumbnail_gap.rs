// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout thumbnail keeps its tiles apart at the size a surface shows it: at least 2 logical
//! px between two tiles and between a tile and the thumbnail edge. The floating layout stacks
//! its windows over each other on purpose and is left out.

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::AreaInitials;
use tessera_ui::preferences::pages::previews::{picture_plan_settled, thumbnail_preview};
use tessera_ui::preview::tiles::{card_thumbnail_plan, menu_thumbnail_plan, thumbnail_miniature};
use tessera_ui::preview::{
    CellKind, PicturePlan, PreviewRect, thumbnail_cells, thumbnail_hidden, thumbnail_plan,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};

const DRAWN: DrawnValues = DrawnValues::DEFAULT;
/// The least distance, in logical px, a thumbnail keeps between its tiles and to its edge.
const FLOOR: f64 = 2.0;
/// Rounding the plan may carry.
const EPSILON: f64 = 1e-6;

/// The sizes the thumbnail is checked at: the cycle list at 36 × 24 and the width the row
/// declares.
fn sizes() -> [(f64, f64); 2] {
    let row = f64::from(DRAWN.layouts.row_thumbnail_width);
    let area = DRAWN.preview.area;
    [
        (36.0, 24.0),
        (
            row,
            row * f64::from(area.height()) / f64::from(area.width()),
        ),
    ]
}

/// Every tile of `tiles` (in px of a `size` image) at least [`FLOOR`] from the edge of the
/// image and from every tile it does not overlap.
fn assert_apart(what: &str, tiles: &[PreviewRect], size: (f64, f64)) {
    for (index, tile) in tiles.iter().enumerate() {
        let edge = tile
            .x
            .min(tile.y)
            .min(size.0 - (tile.x + tile.width))
            .min(size.1 - (tile.y + tile.height));
        assert!(
            edge >= FLOOR - EPSILON,
            "{what}: tile {index} stands {edge} px from the edge"
        );
        for (other_index, other) in tiles.iter().enumerate().skip(index + 1) {
            let across = (other.x - (tile.x + tile.width)).max(tile.x - (other.x + other.width));
            let down = (other.y - (tile.y + tile.height)).max(tile.y - (other.y + other.height));
            let gap = across.max(down);
            assert!(
                gap >= FLOOR - EPSILON,
                "{what}: tiles {index} and {other_index} stand {gap} px apart"
            );
        }
    }
}

/// `rect` of a plan's scene in px of its image, from the corner of the scene.
fn in_px(plan: &PicturePlan, rect: PreviewRect) -> PreviewRect {
    let scale = plan.fit.scale;
    PreviewRect {
        x: rect.x * scale,
        y: rect.y * scale,
        width: rect.width * scale,
        height: rect.height * scale,
    }
}

fn scene_px(plan: &PicturePlan) -> (f64, f64) {
    (
        plan.scene_size.0 * plan.fit.scale,
        plan.scene_size.1 * plan.fit.scale,
    )
}

/// The thumbnail beside a layout's name (the "Your cycle" list, a table cell).
#[test]
fn the_cycle_thumbnail_keeps_its_tiles_apart() {
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }
        let node = thumbnail_preview(
            &NodeId::root(Surface::Preferences),
            layout.key(),
            layout,
            &DRAWN,
            36.0,
        );
        let frame = node.preview.expect("a thumbnail declares its frame");
        for (width, height) in sizes() {
            let plan = picture_plan_settled(&frame, &DRAWN, width, height).expect("a plan");
            let tiles: Vec<PreviewRect> = plan
                .windows
                .iter()
                .map(|window| in_px(&plan, window.body.rect))
                .collect();
            let mut shown: Vec<PreviewRect> = Vec::new();
            for tile in tiles {
                if !shown.contains(&tile) {
                    shown.push(tile);
                }
            }
            assert_apart(&format!("{layout:?} at {width}"), &shown, scene_px(&plan));
        }
    }
}

/// The thumbnail of an area's card in Preferences.
#[test]
fn the_area_thumbnail_keeps_its_tiles_apart() {
    let initials = AreaInitials {
        tiled: ["A", "B", "C", "D"].map(str::to_owned).to_vec(),
        floating: Vec::new(),
    };
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }
        let cells = thumbnail_cells(layout, &initials, &DRAWN);
        let hidden = thumbnail_hidden(layout, &initials, &DRAWN);
        for (width, height) in sizes() {
            let plan = thumbnail_plan(&cells, hidden, &DRAWN, width, height, None).expect("a plan");
            let tiles: Vec<PreviewRect> = cells
                .iter()
                .zip(&plan.cells)
                .filter(|(cell, _)| cell.kind != CellKind::Floating)
                .map(|(_, planned)| in_px(&plan, planned.body.rect))
                .collect();
            assert_apart(&format!("{layout:?} at {width}"), &tiles, scene_px(&plan));
        }
    }
}

/// The thumbnail of the notice card and of an area card.
#[test]
fn the_card_thumbnail_keeps_its_tiles_apart() {
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }
        let plan = card_thumbnail_plan(&thumbnail_miniature(layout, 4), &DRAWN);
        let border = f64::from(DRAWN.hud.tile_border_width) / 2.0;
        let tiles: Vec<PreviewRect> = plan
            .tiles
            .iter()
            .map(|tile| {
                let rect = tile.shape.rect;
                PreviewRect {
                    x: rect.x - border,
                    y: rect.y - border,
                    width: rect.width + 2.0 * border,
                    height: rect.height + 2.0 * border,
                }
            })
            .collect();
        assert_apart(&format!("{layout:?}"), &tiles, plan.size);
    }
}

/// The thumbnail beside a layout's entry in the tray menu.
#[test]
fn the_menu_thumbnail_keeps_its_tiles_apart() {
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }
        let plan = menu_thumbnail_plan(layout, &DRAWN).expect("a menu thumbnail");
        let border = plan.stroke_width / 2.0;
        let tiles: Vec<PreviewRect> = plan
            .tiles
            .iter()
            .map(|tile| {
                let rect = tile.shape.rect;
                PreviewRect {
                    x: rect.x - border,
                    y: rect.y - border,
                    width: rect.width + 2.0 * border,
                    height: rect.height + 2.0 * border,
                }
            })
            .collect();
        assert_apart(&format!("{layout:?}"), &tiles, plan.size);
    }
}
