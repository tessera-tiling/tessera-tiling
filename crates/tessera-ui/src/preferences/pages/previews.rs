// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawings of the Preferences window: a layout preview, a Mouse option diagram,
//! the spacing preview and the preview of a notice. Each is one node with a stable id and the
//! catalog text a screen reader speaks in place of the picture.
//!
//! A node carries only what its kind brings (the layout, the spacing, the geometry of a diagram).
//! What a provider draws comes from one call on that data: [`picture_plan`] for a picture of
//! layouts and [`diagram_plan`] for a Mouse option diagram. Both hand back scene units, colour
//! roles and lengths, so the provider converts the unit and calls its native drawing.

use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions};

use crate::preferences::diagram::{DiagramFit, DiagramGeometry, RowDiagram, stroke_color};
use crate::preferences::{AreaInitials, PreferencesModel, layout_message};
use crate::preview::PreviewColor;
use crate::preview::{
    CellKind, LayoutSpacing, PicturePlan, SAMPLE_WINDOWS, ThumbnailCell, build_scene_in,
    main_pane_ratio_fraction, scene_plan, screen_frame_height, spacing_plan, stands_still,
    thumbnail_cells_with, thumbnail_hidden_with,
};
use crate::toolkit::component::{
    Miniature, MiniaturePiece, NodeKind, PreviewFrame, PreviewSpacing, TextRef, TreeNode,
};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::LayoutSpec;

/// The drawing of `layout` under `parent`, named by the layout; `key` is its place among the
/// drawings of the page (the layout key).
pub fn layout_preview(
    parent: &NodeId,
    key: &str,
    layout: LayoutId,
    drawn: &DrawnValues,
) -> TreeNode {
    spaced_layout_preview(parent, key, layout, drawn, None)
}

/// [`layout_preview`] whose windows keep the gap and the screen edges `spacing` names (the
/// Layouts page shows the layout in use with the spacing the user set).
pub fn spaced_layout_preview(
    parent: &NodeId,
    key: &str,
    layout: LayoutId,
    drawn: &DrawnValues,
    layout_spacing: Option<LayoutSpacing>,
) -> TreeNode {
    TreeNode::new(parent.keyed("preview", key), NodeKind::Preview)
        .with_text(TextRef::new(layout_message(layout)))
        // Beside its layout's name (or the card that names it) the picture adds nothing.
        .with_decorative(true)
        .with_preview(PreviewFrame {
            layout: Some(layout),
            aspect: picture_aspect(drawn),
            // The picture is never wider than its area, so a card that holds it has a
            // natural width of its own instead of the width of the page.
            cap_width: Some(f64::from(drawn.preview.area.width())),
            spacing: None,
            layout_spacing,
            windows: None,
            options: None,
        })
}

/// The small picture of `layout` beside a name (the `.lv` in a list row or a cell
/// of the table): `width` wide, the proportions of the area the layouts are drawn in, with
/// the windows every picture opens by default.
pub fn thumbnail_preview(
    parent: &NodeId,
    key: &str,
    layout: LayoutId,
    drawn: &DrawnValues,
    width: f64,
) -> TreeNode {
    let mut thumbnail = layout_preview(parent, key, layout, drawn);
    if let Some(frame) = &mut thumbnail.preview {
        frame.cap_width = Some(width);
    }
    thumbnail
}

/// The large picture of `layout` of the Layouts page: it takes the
/// width of the card that holds it, opens `windows` sample windows, keeps the gap and the
/// screen edges `layout_spacing` names and arranges the windows with the main pane of `options`.
pub fn sample_preview(
    parent: &NodeId,
    key: &str,
    layout: LayoutId,
    drawn: &DrawnValues,
    layout_spacing: Option<LayoutSpacing>,
    windows: u32,
    options: Option<LayoutOptions>,
) -> TreeNode {
    let mut picture = spaced_layout_preview(parent, key, layout, drawn, layout_spacing);
    if let Some(frame) = &mut picture.preview {
        frame.cap_width = None;
        frame.windows = Some(windows);
        frame.options = options;
    }
    picture
}

/// The picture of the windows `initials` names in `layout`, with the main pane `model` sets: one
/// piece per window the layout arranges that shows, each with its letter, the floating windows
/// over them ([`thumbnail_cells_with`]), and how many windows another one covers.
pub(super) fn miniature_of(
    model: &PreferencesModel,
    layout: LayoutId,
    initials: &AreaInitials,
) -> Miniature {
    let options = LayoutOptions {
        main_pane_count: usize::try_from(model.main_pane_count).unwrap_or(usize::MAX),
        main_pane_ratio: main_pane_ratio_fraction(model.main_pane_ratio_percent),
        margins: Insets::default(),
    };
    let piece = |cell: ThumbnailCell| MiniaturePiece {
        window: cell.window,
        rect: cell.rect,
        letter: cell.letter,
        main: cell.kind == CellKind::Main,
    };
    let (floating, tiled): (Vec<_>, Vec<_>) =
        thumbnail_cells_with(layout, initials, &options, &model.drawn)
            .into_iter()
            .partition(|cell| cell.kind == CellKind::Floating);
    Miniature {
        layout,
        tiled: tiled.into_iter().map(piece).collect(),
        floating: floating.into_iter().map(piece).collect(),
        hidden: thumbnail_hidden_with(layout, initials, &options, &model.drawn),
        picture_aspect: None,
    }
}

/// The height of the picture of a layout for its width: the area the picture is drawn in.
pub(super) fn picture_aspect(drawn: &DrawnValues) -> f64 {
    let area = drawn.preview.area;
    f64::from(area.height()) / f64::from(area.width())
}

/// The picture of a Mouse option under `parent`; `key` is the control id of its row. Its text
/// is the sentence that says what the picture shows.
pub fn row_diagram(parent: &NodeId, key: &str, diagram: RowDiagram) -> TreeNode {
    TreeNode::new(parent.keyed("diagram", key), NodeKind::Diagram)
        .with_text(TextRef::new(diagram.description_id()))
        .with_diagram(diagram.geometry())
}

/// The gap and the screen edges the user set, as the picture of the Layouts page keeps them.
#[must_use]
pub fn layout_spacing_of(model: &PreferencesModel) -> LayoutSpacing {
    let general = &model.general;
    LayoutSpacing {
        gap: general.window_margins.then_some(general.window_margin_size),
        margins: general.screen_padding,
    }
}

/// The spacing the picture of the Spacing page shows: the layout in use with the main pane
/// the Layouts page sets, the margins at the screen edges and the gap between the windows as
/// the session has them, and whether the menu bar keeps its strip at the top. The page never
/// reads the session for it: the state reads it once and hands the values here.
#[must_use]
pub fn spacing_of(model: &PreferencesModel) -> PreviewSpacing {
    let spacing = layout_spacing_of(model);
    PreviewSpacing {
        layout: model.selected_layout,
        main_pane_count: model.main_pane_count,
        main_pane_ratio_percent: model.main_pane_ratio_percent,
        gap: spacing.gap,
        margins: spacing.margins,
        menu_bar: !model.general.ignore_menu_bar,
        highlight: None,
    }
}

/// Maximum logical width of the Spacing preview, in the preferences window's units.
pub const SPACING_PREVIEW_MAX_WIDTH: i32 = 420;

/// The preview of the margins of the Spacing page. The margins are the page's controls, so
/// the picture follows them; `spacing` is what the user set, which the state reads from the
/// session and hands to the page.
pub fn spacing_preview(parent: &NodeId, spacing: PreviewSpacing, drawn: &DrawnValues) -> TreeNode {
    let screen = drawn.screen;
    // The frame is as tall as the picture asks plus the strip of the menu bar when it shows.
    let height = screen_frame_height(screen.width, spacing.menu_bar, drawn);
    TreeNode::new(parent.child("spacing-preview"), NodeKind::Preview)
        .with_text(TextRef::new(
            tessera_i18n::ids::UI_SPACING_PREVIEW_DESCRIPTION,
        ))
        // The picture is narrower than the column; it is centred.
        .with_layout(LayoutSpec {
            centered: true,
            ..LayoutSpec::of(NodeKind::Preview)
        })
        .with_preview(PreviewFrame {
            layout: None,
            aspect: f64::from(height) / f64::from(screen.width),
            cap_width: Some(f64::from(screen.width.min(SPACING_PREVIEW_MAX_WIDTH))),
            spacing: Some(spacing),
            layout_spacing: None,
            windows: None,
            options: None,
        })
}

/// What the picture `frame` declares draws in a `width` × `height` rectangle at `time_ms` of
/// its loop: a layout's picture with its windows in their poses, or the picture of the spacing.
/// `None` when the rectangle is empty, the layout refuses its windows or the frame names
/// neither. A provider with a clock asks again at each frame, and reads how the picture moves
/// from [`PicturePlan::clock`].
#[must_use]
pub fn picture_plan(
    frame: &PreviewFrame,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
    time_ms: u32,
) -> Option<PicturePlan> {
    frame_plan(frame, drawn, width, height, Some(time_ms))
}

/// What the picture `frame` draws once every window has arrived and settled: what a provider
/// shows while it does not animate, with no clock to run. `None` as [`picture_plan`].
#[must_use]
pub fn picture_plan_settled(
    frame: &PreviewFrame,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
) -> Option<PicturePlan> {
    frame_plan(frame, drawn, width, height, None)
}

/// The plan of `frame` at `time_ms`, or settled when it is `None`.
fn frame_plan(
    frame: &PreviewFrame,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
    time_ms: Option<u32>,
) -> Option<PicturePlan> {
    match (frame.spacing, frame.layout) {
        (Some(spacing), _) => spacing_plan(&spacing, drawn, width, height),
        (None, Some(layout)) => {
            let windows = frame.windows.map_or(SAMPLE_WINDOWS, u64::from);
            let scene = build_scene_in(
                layout,
                &frame.options.unwrap_or_default(),
                windows,
                drawn.preview.area,
            )?
            .with_spacing(frame.layout_spacing);
            // A thumbnail beside a name (`.lv`) stands still, every window in place; only the
            // big sample picture plays its loop.
            let still = stands_still(frame);
            let time_ms = time_ms
                .filter(|_| !still)
                .unwrap_or_else(|| scene.settled_ms());
            let mut plan = scene_plan(&scene, drawn, width, height, time_ms)?;
            if still && let Some(clock) = &mut plan.clock {
                clock.loop_ms = 0;
            }
            Some(plan)
        }
        (None, None) => None,
    }
}

/// A Mouse option diagram in a `width` × `height` rectangle, ready to draw: its geometry, how
/// the grid sits in the rectangle and the colour of its strokes.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagramPlan {
    /// The grid, the strokes and the shapes, as the node declares them.
    pub geometry: DiagramGeometry,
    /// How the grid sits in the rectangle.
    pub fit: DiagramFit,
    /// The colour of every stroke.
    pub stroke: PreviewColor,
}

/// The diagram `geometry` declares, in a `width` × `height` rectangle; `dark` tells the scheme
/// the stroke colour follows.
#[must_use]
pub fn diagram_plan(
    geometry: &DiagramGeometry,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
    dark: bool,
) -> DiagramPlan {
    DiagramPlan {
        geometry: geometry.clone(),
        fit: DiagramFit::of(width, height),
        stroke: stroke_color(drawn, dark),
    }
}
