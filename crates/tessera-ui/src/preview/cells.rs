// SPDX-License-Identifier: GPL-3.0-or-later
//! The cells of the thumbnail on an area's card: which windows it draws and where.

use tessera_core::layout::{LayoutId, LayoutOptions};

use super::picture::{badge, canvas, scene_size};
use super::plan::{CellPlan, PaletteRole, PictureFit, PicturePlan, inset, keep_apart, round};
use super::{
    PreviewRect, SpacedWindow, SpacingStyle, TILE_GAP_FLOOR_PX, spacing_windows, visible_windows,
};
use crate::preferences::AreaInitials;
use crate::toolkit::component::{Miniature, MiniaturePiece};
use crate::toolkit::drawn::DrawnValues;

/// What a cell of an area's thumbnail is: the layout's main pane, another arranged window, or a
/// floating one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CellKind {
    /// The pane the layout puts first.
    Main,
    /// Another arranged window.
    Tiled,
    /// A floating window.
    Floating,
}

/// One window of an area's thumbnail: where it is drawn, and the letter that stands for its
/// application.
#[derive(Clone, Debug, PartialEq)]
pub struct ThumbnailCell {
    pub window: Option<tessera_core::layout::WindowId>,
    /// Where the window sits on the scene.
    pub rect: PreviewRect,
    /// The letter of its application.
    pub letter: String,
    /// What the cell is.
    pub kind: CellKind,
}

/// The cells of the picture a card's node draws: the arranged windows the core marks as main
/// panes are [`CellKind::Main`], the others [`CellKind::Tiled`], and the floating pieces over
/// them [`CellKind::Floating`] whatever their `main` says.
pub fn miniature_cells(miniature: &Miniature) -> Vec<ThumbnailCell> {
    let cell = |piece: &MiniaturePiece, kind| ThumbnailCell {
        window: piece.window,
        rect: piece.rect,
        letter: piece.letter.clone(),
        kind,
    };
    let tiled = miniature.tiled.iter().map(|piece| {
        let kind = if piece.main {
            CellKind::Main
        } else {
            CellKind::Tiled
        };
        cell(piece, kind)
    });
    let floating = miniature
        .floating
        .iter()
        .map(|piece| cell(piece, CellKind::Floating));
    tiled.chain(floating).collect()
}

/// The windows of the arrangement a thumbnail of `layout` shows for `initials`, spaced as the
/// spacing preview does.
fn thumbnail_windows(
    layout: LayoutId,
    initials: &AreaInitials,
    options: &LayoutOptions,
    values: &DrawnValues,
) -> Vec<SpacedWindow> {
    let spacing = values.thumbnail.spacing;
    spacing_windows(
        layout,
        u64::try_from(initials.tiled.len()).unwrap_or(u64::MAX),
        options,
        SpacingStyle::uniform(Some(spacing), spacing),
    )
    .unwrap_or_default()
}

/// How many windows of the thumbnail lie under another one: the "+N" badge.
pub fn thumbnail_hidden(layout: LayoutId, initials: &AreaInitials, values: &DrawnValues) -> usize {
    thumbnail_hidden_with(layout, initials, &LayoutOptions::default(), values)
}

/// [`thumbnail_hidden`] for the main pane `options` the user set.
pub fn thumbnail_hidden_with(
    layout: LayoutId,
    initials: &AreaInitials,
    options: &LayoutOptions,
    values: &DrawnValues,
) -> usize {
    let windows = thumbnail_windows(layout, initials, options, values);
    windows.len() - visible_windows(&windows).len()
}

/// The cells of the thumbnail of `layout` holding the windows `initials` lists: the arranged
/// ones that show, in the layout's order, the one the layout puts first the main pane, then the
/// floating ones (at most `floating_max`) stacked over them from the lower right, each one up and
/// to the left of the one before.
pub fn thumbnail_cells(
    layout: LayoutId,
    initials: &AreaInitials,
    values: &DrawnValues,
) -> Vec<ThumbnailCell> {
    thumbnail_cells_with(layout, initials, &LayoutOptions::default(), values)
}

/// [`thumbnail_cells`] for the main pane `options` the user set.
pub fn thumbnail_cells_with(
    layout: LayoutId,
    initials: &AreaInitials,
    options: &LayoutOptions,
    values: &DrawnValues,
) -> Vec<ThumbnailCell> {
    let windows = thumbnail_windows(layout, initials, options, values);
    let tiled = visible_windows(&windows)
        .into_iter()
        .map(|index| ThumbnailCell {
            window: initials.tiled[index].window,
            rect: windows[index].rect,
            letter: initials.tiled[index].letter.clone(),
            kind: if windows[index].accent {
                CellKind::Main
            } else {
                CellKind::Tiled
            },
        });
    let thumbnail = &values.thumbnail;
    let area = values.preview.area;
    let (scene_width, scene_height) = (f64::from(area.width()), f64::from(area.height()));
    let floating = initials
        .floating
        .iter()
        .take(thumbnail.floating_max)
        .enumerate()
        .map(|(index, letter)| {
            let step = index as f64;
            ThumbnailCell {
                window: letter.window,
                rect: PreviewRect {
                    x: scene_width
                        * (thumbnail.floating_start.0 - step * thumbnail.floating_step.0),
                    y: scene_height
                        * (thumbnail.floating_start.1 - step * thumbnail.floating_step.1),
                    width: scene_width * thumbnail.floating_size.0,
                    height: scene_height * thumbnail.floating_size.1,
                },
                letter: letter.letter.clone(),
                kind: CellKind::Floating,
            }
        });
    tiled.chain(floating).collect()
}

fn cell(
    thumbnail_cell: &ThumbnailCell,
    rect: PreviewRect,
    unit: f64,
    drawn: &DrawnValues,
) -> CellPlan {
    let (thumbnail, small) = (&drawn.thumbnail, drawn.picture.small);
    let (fill, ink) = match thumbnail_cell.kind {
        CellKind::Main => (PaletteRole::AccentFill, PaletteRole::AccentDots),
        CellKind::Tiled | CellKind::Floating => (PaletteRole::WindowFill, PaletteRole::Ink),
    };
    let floating = thumbnail_cell.kind == CellKind::Floating;
    let (radius, border) = (small.radius * unit, small.border * unit);
    let shadow = if floating {
        (0..thumbnail.shadow_layers)
            .map(|layer| {
                let grow = f64::from(layer) * thumbnail.shadow_growth * unit;
                round(
                    PreviewRect {
                        x: rect.x - grow,
                        y: rect.y + thumbnail.shadow_offset * unit - grow,
                        width: rect.width + 2.0 * grow,
                        height: rect.height + 2.0 * grow,
                    },
                    radius + grow,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    CellPlan {
        body: round(rect, radius),
        fill,
        outline: round(inset(rect, border / 2.0), radius - border / 2.0),
        outline_width: border,
        stroke: PaletteRole::WindowStroke,
        dash: floating.then_some((thumbnail.dash.0 * unit, thumbnail.dash.1 * unit)),
        shadow,
        shadow_color: thumbnail.shadow_color,
        shadow_alpha: thumbnail.shadow_alpha,
        letter: thumbnail_cell.letter.clone(),
        letter_size: thumbnail.letter * unit,
        letter_weight: thumbnail.letter_weight,
        ink,
    }
}

/// The thumbnail of `cells` in a `width` × `height` rectangle, with the badge for the `hidden`
/// windows it leaves out. `None` when the rectangle is empty. With a `picture_aspect` (height over
/// width) the picture keeps that shape, as tall as the rectangle and centered in it.
#[must_use]
pub fn thumbnail_plan(
    cells: &[ThumbnailCell],
    hidden: usize,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
    picture_aspect: Option<f64>,
) -> Option<PicturePlan> {
    if let Some(aspect) = picture_aspect.filter(|aspect| *aspect > 0.0) {
        let picture_width = (height / aspect).min(width);
        let mut plan = thumbnail_plan(cells, hidden, drawn, picture_width, height, None)?;
        plan.fit.left += (width - picture_width) / 2.0;
        return Some(plan);
    }
    let (scene_width, scene_height) = scene_size(drawn);
    let portrait = height > width;
    let fit = if portrait && width > 0.0 {
        PictureFit {
            left: 0.0,
            top: 0.0,
            scale: width / scene_width,
        }
    } else {
        PictureFit::of(width, height, drawn)?
    };
    let unit = fit.unit();
    let height_factor = if portrait {
        height * unit / scene_height
    } else {
        1.0
    };
    let mut canvas = canvas(drawn, fit);
    canvas.shape.rect.height *= height_factor;
    let rects: Vec<PreviewRect> = cells
        .iter()
        .map(|each| PreviewRect {
            y: each.rect.y * height_factor,
            height: each.rect.height * height_factor,
            ..each.rect
        })
        .collect();
    // Floating cells lie over the others on purpose: only the arranged ones keep apart.
    let arranged: Vec<PreviewRect> = cells
        .iter()
        .zip(&rects)
        .filter(|(each, _)| each.kind != CellKind::Floating)
        .map(|(_, rect)| *rect)
        .collect();
    let mut apart = keep_apart(
        &arranged,
        scene_width,
        scene_height * height_factor,
        TILE_GAP_FLOOR_PX * unit,
    )
    .into_iter();
    Some(PicturePlan {
        fit,
        canvas: Some(canvas),
        windows: Vec::new(),
        cells: cells
            .iter()
            .zip(rects)
            .map(|(each, rect)| {
                let rect = if each.kind == CellKind::Floating {
                    rect
                } else {
                    apart.next().unwrap_or(rect)
                };
                cell(each, rect, unit, drawn)
            })
            .collect(),
        badge: badge(hidden, unit, drawn),
        scene_size: (scene_width, scene_height * height_factor),
        clock: None,
        screen: None,
    })
}
