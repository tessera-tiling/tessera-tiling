// SPDX-License-Identifier: GPL-3.0-or-later
//! The thumbnail of a layout beside its entry in the tray menu.

use tessera_core::layout::LayoutId;

use super::{menu_tiles_for, scaled};
use crate::preview::plan::{inset, keep_apart, round};
use crate::preview::{PreviewColor, PreviewRect, RoundRect, TILE_GAP_FLOOR_PX};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::layout::Weight;

/// One tile of the thumbnail in the tray menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTilePlan {
    /// The path the tile fills (a main window) or strokes (any other), in pixels of the
    /// thumbnail: the tile inset by half the outline's width.
    pub shape: RoundRect,
    /// Whether the tile is filled; any other is only outlined.
    pub main: bool,
}

/// The "+N" over the thumbnail of the tray menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBadgePlan {
    /// The text: a plus and the count of the windows hidden behind a tile.
    pub label: String,
    /// Size of the text, in pixels.
    pub text_size: f64,
    /// Weight of the text.
    pub weight: Weight,
    /// The centre of the text: the centre of the first filled tile, so that the text never lies
    /// on the backdrop.
    pub center: (f64, f64),
}

/// The thumbnail of a layout beside its entry in the tray menu, in logical pixels of an image
/// of `size`. The core supplies the menu's fixed light-surface accent colours: the tiles follow
/// the theme `Accent` role, never a brand value.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuThumbnailPlan {
    /// Width and height of the image.
    pub size: (f64, f64),
    /// The translucent rounded rectangle behind the tiles.
    pub backdrop: RoundRect,
    /// Colour of the backdrop.
    pub backdrop_color: PreviewColor,
    /// Opacity of the backdrop, from 0 to 1.
    pub backdrop_opacity: f64,
    /// Accent colour of the tiles: the theme `Accent` role.
    pub accent: PreviewColor,
    /// Ink colour of the badge.
    pub ink: PreviewColor,
    /// Width of the outline of a tile that is not filled.
    pub stroke_width: f64,
    /// The tiles, back to front.
    pub tiles: Vec<MenuTilePlan>,
    /// The "+N" for the windows that lie under a tile; `None` when none does.
    pub badge: Option<MenuBadgePlan>,
}

/// The thumbnail of `layout` in the tray menu, at the size `drawn.menu` gives it. `None` when
/// the layout engine refuses the layout.
#[must_use]
pub fn menu_thumbnail_plan(layout: LayoutId, drawn: &DrawnValues) -> Option<MenuThumbnailPlan> {
    let menu = &drawn.menu;
    let (tiles, hidden) = menu_tiles_for(layout)?;
    let size = (menu.thumbnail_width, menu.thumbnail_height());
    let rects: Vec<PreviewRect> = tiles
        .iter()
        .map(|(rect, _)| scaled(*rect, size, 0.0, drawn))
        .collect();
    // The floating cascade lies over itself on purpose and keeps its places.
    let rects = if layout == LayoutId::Floating {
        rects
    } else {
        keep_apart(&rects, size.0, size.1, TILE_GAP_FLOOR_PX)
    };
    let tiles: Vec<MenuTilePlan> = rects
        .into_iter()
        .zip(tiles)
        .map(|(rect, (_, main))| MenuTilePlan {
            shape: round(inset(rect, menu.tile_border_width / 2.0), menu.tile_radius),
            main,
        })
        .collect();
    let badge = (hidden > 0)
        .then(|| tiles.iter().find(|tile| tile.main).or(tiles.first()))
        .flatten()
        .map(|tile| MenuBadgePlan {
            label: format!("+{hidden}"),
            text_size: menu.badge_text_size,
            weight: menu.badge_text_weight,
            center: (
                tile.shape.rect.x + tile.shape.rect.width / 2.0,
                tile.shape.rect.y + tile.shape.rect.height / 2.0,
            ),
        });
    Some(MenuThumbnailPlan {
        size,
        backdrop: round(
            PreviewRect {
                x: 0.0,
                y: 0.0,
                width: size.0,
                height: size.1,
            },
            menu.thumbnail_radius,
        ),
        backdrop_color: menu.backdrop,
        backdrop_opacity: menu.backdrop_alpha,
        accent: drawn.light.preview.accent.fill,
        ink: drawn.light.preview.accent.dots,
        stroke_width: menu.tile_border_width,
        tiles,
        badge,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Maximized stacks every window on one frame (`+2`);
    /// two-pane stacks its second and third windows on one frame (`+1`);
    /// every other layout shows all three.
    #[test]
    fn the_other_layouts_show_every_window() {
        for layout in LayoutId::ALL {
            let (_, hidden) = menu_tiles_for(layout).expect("menu tiles");
            let expected = match layout {
                LayoutId::Maximized => 2,
                LayoutId::TwoPane | LayoutId::TwoPaneRight => 1,
                _ => 0,
            };
            assert_eq!(hidden, expected, "{layout:?}");
        }
        let (tall, _) = menu_tiles_for(LayoutId::Tall).expect("tall");
        assert_eq!(tall.iter().filter(|tile| tile.1).count(), 1);
    }

    /// The thumbnail of a layout entry fits the image the menu shows it in: every tile lies
    /// inside it, whole.
    #[test]
    fn a_layout_entry_thumbnail_fits_the_menu_image() {
        let drawn = DrawnValues::DEFAULT;
        let plan = menu_thumbnail_plan(LayoutId::Grid, &drawn)
            .expect("a layout entry draws its thumbnail");
        assert_eq!(plan.tiles.len(), 3);
        assert!(plan.badge.is_none());
        let (width, height) = plan.size;
        assert!(plan.tiles.iter().all(|tile| {
            let rect = tile.shape.rect;
            rect.x >= 0.0
                && rect.y >= 0.0
                && rect.width > 0.0
                && rect.height > 0.0
                && rect.x + rect.width <= width
                && rect.y + rect.height <= height
        }));
    }

    /// Windows stacked on one frame show once; the rest count as hidden.
    #[test]
    fn menu_tiles_show_stacked_windows_once_and_count_the_rest_as_hidden() {
        for (layout, shown, hidden) in [
            (LayoutId::Maximized, 1, 2),
            (LayoutId::TwoPane, 2, 1),
            (LayoutId::Grid, 3, 0),
            (LayoutId::Tall, 3, 0),
        ] {
            let (tiles, count) = menu_tiles_for(layout).expect("tiles");
            assert_eq!((tiles.len(), count), (shown, hidden), "{layout:?}");
            assert!(
                tiles.iter().any(|(_, main)| *main),
                "{layout:?}: a main tile"
            );
        }
    }
}
