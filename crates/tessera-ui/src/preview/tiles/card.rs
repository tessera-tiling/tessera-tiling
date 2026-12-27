// SPDX-License-Identifier: GPL-3.0-or-later
//! The thumbnail the notice card and an area card draw: backdrop, tiles and the "+N".

use super::scaled;
use crate::preview::plan::{inset, keep_apart, round};
use crate::preview::{PreviewRect, RoundRect, TILE_GAP_FLOOR_PX};
use crate::toolkit::component::Miniature;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::layout::Weight;
use crate::toolkit::names::ColorSpec;

/// One tile of the thumbnail of the notice card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudTilePlan {
    /// The path the tile fills and its outline strokes, in pixels of the thumbnail: the tile
    /// inset by half the outline's width.
    pub shape: RoundRect,
    /// What fills the tile.
    pub fill: ColorSpec,
    /// What colours the outline.
    pub stroke: ColorSpec,
    /// Width of the outline.
    pub stroke_width: f64,
    /// Dash and gap of the outline; `None` for a solid one (a floating window is dashed).
    pub dash: Option<(f64, f64)>,
}

/// The thumbnail of the notice card: the backdrop and the tile of each window, in logical
/// pixels of an image of `size`. A library converts the unit and paints; it keeps no table of
/// the card's colours or lengths.
#[derive(Clone, Debug, PartialEq)]
pub struct HudThumbnailPlan {
    /// Width and height of the image.
    pub size: (f64, f64),
    /// The rounded rectangle behind the tiles.
    pub backdrop: RoundRect,
    /// What fills it.
    pub backdrop_fill: ColorSpec,
    /// The tiles, back to front: the arranged windows, then the floating ones.
    pub tiles: Vec<HudTilePlan>,
    /// The "+N" for the windows a tile covers; `None` when none is covered.
    pub badge: Option<HudBadgePlan>,
}

/// The "+N" pill at the lower right of the card's thumbnail (`.lv-more`), in pixels of the
/// thumbnail. The library measures the text. The plan anchors the pill's lower-right corner.
#[derive(Clone, Debug, PartialEq)]
pub struct HudBadgePlan {
    /// The text: a plus and the count of the windows a tile covers.
    pub label: String,
    /// Size of the text.
    pub text_size: f64,
    /// Weight of the text.
    pub weight: Weight,
    /// Room before and after the text.
    pub padding: f64,
    /// Height of the pill.
    pub height: f64,
    /// Corner radius of the pill.
    pub radius: f64,
    /// Distance from the right edge of the thumbnail.
    pub right: f64,
    /// Distance from the bottom edge of the thumbnail.
    pub bottom: f64,
    /// Where the lower right corner of the pill sits.
    pub corner: (f64, f64),
    /// What fills the pill.
    pub fill: ColorSpec,
    /// What colours the text.
    pub ink: ColorSpec,
}

impl HudBadgePlan {
    /// Fits the pill around the measured text, rounded up before padding.
    pub fn shape(&self, measured_width: f64) -> RoundRect {
        let width = measured_width.ceil() + 2.0 * self.padding;
        RoundRect {
            rect: PreviewRect {
                x: self.corner.0 - width,
                y: self.corner.1 - self.height,
                width,
                height: self.height,
            },
            radius: self.radius,
        }
    }
}

/// The thumbnail the notice card draws for `miniature`, at the size `drawn.hud` gives it. The
/// outline of the tiles lies inside the image. `None` when the miniature has no window: a
/// notice with nothing to show draws no thumbnail.
#[must_use]
pub fn hud_thumbnail_plan(miniature: &Miniature, drawn: &DrawnValues) -> Option<HudThumbnailPlan> {
    Some(card_thumbnail_plan(miniature, drawn)).filter(|plan| !plan.tiles.is_empty())
}

/// The thumbnail an area card draws for `miniature`: the box of the notice's thumbnail at the
/// size `drawn.hud` gives it, with a tile per window. An area with no window keeps its box.
#[must_use]
pub fn card_thumbnail_plan(miniature: &Miniature, drawn: &DrawnValues) -> HudThumbnailPlan {
    let card = &drawn.hud;
    let size = (
        f64::from(card.thumbnail_width),
        f64::from(card.thumbnail_height()),
    );
    let border = f64::from(card.tile_border_width);
    let place = |rect| scaled(rect, size, border / 2.0, drawn);
    let arranged: Vec<PreviewRect> = miniature
        .tiled
        .iter()
        .map(|piece| place(piece.rect))
        .collect();
    // Floating tiles lie over the others on purpose: only the arranged ones keep apart.
    let tiles: Vec<HudTilePlan> = keep_apart(&arranged, size.0, size.1, TILE_GAP_FLOOR_PX)
        .into_iter()
        .zip(miniature.tiled.iter().map(|piece| (piece, false)))
        .chain(
            miniature
                .floating
                .iter()
                .map(|piece| (place(piece.rect), (piece, true))),
        )
        .map(|(rect, (piece, floating))| HudTilePlan {
            shape: round(inset(rect, border / 2.0), f64::from(card.tile_radius)),
            fill: if piece.main {
                card.main_tile
            } else {
                card.tile_fill
            },
            stroke: card.tile_border,
            stroke_width: border,
            dash: floating.then(|| {
                (
                    f64::from(card.floating_tile_dash.0),
                    f64::from(card.floating_tile_dash.1),
                )
            }),
        })
        .collect();
    HudThumbnailPlan {
        size,
        backdrop: round(
            PreviewRect {
                x: 0.0,
                y: 0.0,
                width: size.0,
                height: size.1,
            },
            f64::from(card.thumbnail_radius),
        ),
        backdrop_fill: card.thumbnail_background,
        tiles,
        badge: (miniature.hidden > 0).then(|| {
            let badge = &drawn.picture.badge;
            HudBadgePlan {
                label: format!("+{}", miniature.hidden),
                text_size: badge.text,
                weight: drawn.menu.badge_text_weight,
                padding: badge.padding,
                height: badge.height,
                radius: badge.radius,
                right: badge.right,
                bottom: badge.bottom,
                corner: (size.0 - badge.right, size.1 - badge.bottom),
                fill: card.thumbnail_background.alpha(100),
                ink: card.tile_border,
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use tessera_core::layout::LayoutId;

    use super::*;

    /// The plan of the notice's thumbnail:
    /// the main window filled with the accent, the others tinted in it, a tiled layout solid.
    /// The library paints those colours; `tessera-ui-macos` tests the painting.
    #[test]
    fn the_notice_thumbnail_fills_the_main_window_on_a_tile() {
        use tessera_i18n::Localizer;

        use crate::hud::{Hud, HudNotice};
        use crate::toolkit::hud::HudParts;

        let en = Localizer::with_locale("en");
        let tree = Hud::tree(&HudNotice::layout_card(LayoutId::Tall, None, None, &en));
        let miniature = HudParts::of(&tree)
            .and_then(|parts| parts.thumbnail)
            .and_then(|node| node.miniature.as_ref())
            .expect("a layout card carries its miniature");
        let card = DrawnValues::DEFAULT.hud;
        let plan = hud_thumbnail_plan(miniature, &DrawnValues::DEFAULT)
            .expect("a layout card draws its thumbnail");
        let mains: Vec<bool> = plan
            .tiles
            .iter()
            .map(|tile| tile.fill == card.main_tile)
            .collect();
        assert_eq!(mains, [true, false, false, false]);
        assert!(
            plan.tiles.iter().all(|tile| tile.dash.is_none()),
            "a tiled layout is solid"
        );
    }

    /// The windows of a floating layout float: every one is outlined with the card's dash.
    #[test]
    fn the_windows_of_a_floating_layout_are_dashed() {
        use tessera_i18n::Localizer;

        use crate::hud::{Hud, HudNotice};
        use crate::toolkit::hud::HudParts;

        let en = Localizer::with_locale("en");
        let tree = Hud::tree(&HudNotice::layout_card(LayoutId::Floating, None, None, &en));
        let miniature = HudParts::of(&tree)
            .and_then(|parts| parts.thumbnail)
            .and_then(|node| node.miniature.as_ref())
            .expect("a layout card carries its miniature");
        let plan = hud_thumbnail_plan(miniature, &DrawnValues::DEFAULT)
            .expect("a layout card draws its thumbnail");
        assert!(!plan.tiles.is_empty());
        assert!(plan.tiles.iter().all(|tile| tile.dash.is_some()));
    }

    #[test]
    fn a_badge_rounds_its_measured_text_and_keeps_its_lower_right_corner() {
        let plan = card_thumbnail_plan(
            &Miniature {
                layout: LayoutId::Maximized,
                tiled: vec![],
                floating: vec![],
                hidden: 2,
                picture_aspect: None,
            },
            &DrawnValues::DEFAULT,
        );
        let badge = plan.badge.expect("hidden windows have a badge");
        let shape = badge.shape(9.25);
        assert_eq!(shape.rect.width, 10.0 + 2.0 * badge.padding);
        assert_eq!(
            (
                shape.rect.x + shape.rect.width,
                shape.rect.y + shape.rect.height
            ),
            badge.corner
        );
    }
}
