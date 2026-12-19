// SPDX-License-Identifier: GPL-3.0-or-later
use crate::geometry::{Insets, Rect};

use super::compute::{LayoutRequest, SplitInput};
use super::split::window_floor;
use super::{LayoutError, LayoutId, Placement, SmartGapsMode, WindowMinimumSize, WindowTile, bsp};

/// The learned minimum and maximum sizes of the windows, in window order: the
/// width and the height each window refuses to shrink below or grow past,
/// zero when unknown.
#[derive(Clone, Copy)]
pub(super) struct Floors<'a> {
    pub(super) widths: &'a [u32],
    pub(super) heights: &'a [u32],
    pub(super) ceiling_widths: &'a [u32],
    pub(super) ceiling_heights: &'a [u32],
}

/// The areas and insets a request's margins leave for the layout.
pub(super) struct MarginPlan {
    /// The work area minus the screen padding: every frame must stay inside.
    pub(super) screen_padded_area: Rect,
    /// The area the layout splits, after the outer frame margin.
    pub(super) area: Rect,
    /// The inset each slot gives up to become a window frame.
    pub(super) window_insets: Insets,
    /// The learned width floors as column widths, frame margin included.
    pub(super) floor_columns: Vec<u32>,
    /// The learned height floors as row heights, frame margin included.
    pub(super) floor_rows: Vec<u32>,
    /// The learned width ceilings as column widths, frame margin included.
    pub(super) ceiling_columns: Vec<u32>,
    /// The learned height ceilings as row heights, frame margin included.
    pub(super) ceiling_rows: Vec<u32>,
}

/// Applies the screen padding and the frame margins of `request`.
pub(super) fn margin_plan(
    request: &LayoutRequest<'_>,
    floors: Floors<'_>,
) -> Result<MarginPlan, LayoutError> {
    let LayoutRequest {
        layout,
        area,
        windows,
        options,
        frame_margins,
        global_visible_window_count,
        smart_gaps,
        zoomed,
        ..
    } = *request;
    let collapse_outer_gaps = match smart_gaps {
        SmartGapsMode::Off => false,
        SmartGapsMode::SingleTiled => windows.len() <= 1,
        SmartGapsMode::SingleOrZoomed => windows.len() <= 1 || zoomed,
    };
    let effective_outer = if collapse_outer_gaps {
        Insets::default()
    } else {
        options.margins
    };
    let screen_padded_area = area.inset(effective_outer).ok_or(LayoutError::EmptyArea)?;
    let margins_active = frame_margins.enabled
        && layout != LayoutId::Floating
        && !(layout == LayoutId::Maximized && frame_margins.smart)
        && (!frame_margins.smart || global_visible_window_count > 1);
    let (area_insets, window_insets) = if margins_active {
        frame_margin_insets(frame_margins.size)
    } else {
        (Insets::default(), Insets::default())
    };
    let area = screen_padded_area
        .inset(area_insets)
        .ok_or(LayoutError::EmptyArea)?;

    // The frame margin is applied to every window frame, so a column ends up
    // `left + right` wider (a row `top + bottom` taller) than the window it
    // holds. A learned minimum or maximum is a window size, not a slot size:
    // inflate it by that amount, otherwise the margin eats the bound and the
    // window still refuses the slot.
    let inflate = |bounds: &[u32], margin: u32| -> Vec<u32> {
        bounds
            .iter()
            .map(|bound| {
                if *bound > 0 {
                    bound.saturating_add(margin)
                } else {
                    0
                }
            })
            .collect()
    };
    let floor_columns = inflate(floors.widths, window_insets.left + window_insets.right);
    let floor_rows = inflate(floors.heights, window_insets.top + window_insets.bottom);
    let ceiling_columns = inflate(
        floors.ceiling_widths,
        window_insets.left + window_insets.right,
    );
    let ceiling_rows = inflate(
        floors.ceiling_heights,
        window_insets.top + window_insets.bottom,
    );

    Ok(MarginPlan {
        screen_padded_area,
        area,
        window_insets,
        floor_columns,
        floor_rows,
        ceiling_columns,
        ceiling_rows,
    })
}

/// Turns the layout's slots into placements: frame margin, minimum size,
/// floors and the containment checks.
pub(super) fn finish_placements(
    request: &LayoutRequest<'_>,
    floors: Floors<'_>,
    plan: &MarginPlan,
    frames: &[Rect],
) -> Result<Vec<Placement>, LayoutError> {
    let LayoutRequest {
        windows,
        minimum_size,
        ..
    } = *request;
    let MarginPlan {
        screen_padded_area,
        window_insets,
        ..
    } = *plan;
    let placements = windows
        .iter()
        .zip(frames)
        .enumerate()
        .map(|(index, (tile, slot))| {
            let floor = window_floor(floors.widths, index);
            let height_floor = window_floor(floors.heights, index);
            let frame = slot
                .inset(window_insets)
                .ok_or(LayoutError::DegenerateGeometry)?;
            // Deliberately enforce the core/backend containment contract, even
            // when an minimum would exceed the work area.
            let frame = apply_minimum_size(frame, minimum_size)?;
            // A window that refuses to shrink keeps its own size, so a frame
            // below the learned minimum would overlap its neighbour. The
            // layouts that have columns or rows give the window that space;
            // the ones that cannot report the failure instead of overlapping.
            if (floor > 0 && floor > frame.width())
                || (height_floor > 0 && height_floor > frame.height())
            {
                return Err(LayoutError::FloorsExceedArea);
            }
            if screen_padded_area.intersection(frame) == Some(frame) {
                Ok(Placement {
                    window: tile.window,
                    frame,
                })
            } else {
                Err(LayoutError::DegenerateGeometry)
            }
        })
        .collect::<Result<Vec<_>, _>>()?;

    // The minimum size grows a frame around its centre, which can push it into
    // a neighbour even when it stays inside the area. Slots that already share
    // space (maximized, the stacked two-pane secondary) overlap by design;
    // any other overlap means the area cannot honour the minimum.
    if minimum_size != WindowMinimumSize::default() {
        for (first, (slot, placement)) in frames.iter().zip(&placements).enumerate() {
            for (other_slot, other) in frames.iter().zip(&placements).skip(first + 1) {
                if slot.intersection(*other_slot).is_none()
                    && placement.frame.intersection(other.frame).is_some()
                {
                    return Err(LayoutError::DegenerateGeometry);
                }
            }
        }
    }
    Ok(placements)
}

/// Splits a frame margin of `size` pixels into the area inset and the
/// per-frame inset.
///
/// Each frame gives up `size / 2` on its leading edges and the rest on its
/// trailing edges, so two neighbours are exactly `size` apart. The area takes
/// the complementary split, so the outer gap is `size` as well, odd sizes
/// included.
pub(super) fn frame_margin_insets(size: u32) -> (Insets, Insets) {
    let leading = size / 2;
    let trailing = size - leading;
    let window = Insets {
        top: leading,
        right: trailing,
        bottom: trailing,
        left: leading,
    };
    let area = Insets {
        top: trailing,
        right: leading,
        bottom: leading,
        left: trailing,
    };
    (area, window)
}

/// Projects a stateful BSP tree over `input.area`, checking that its leaves
/// are exactly `windows`, in order.
pub(super) fn bsp_tree_frames(
    tree: &bsp::BspTree,
    windows: &[WindowTile],
    input: SplitInput<'_>,
) -> Result<Vec<Rect>, LayoutError> {
    let frames = tree.placements_with_floors(
        input.area,
        input.floor_columns,
        input.floor_rows,
        input.ceiling_columns,
        input.ceiling_rows,
    )?;
    if frames.len() != windows.len()
        || frames
            .iter()
            .zip(windows)
            .any(|((window, _), tile)| *window != tile.window)
    {
        return Err(LayoutError::DegenerateGeometry);
    }
    Ok(frames.into_iter().map(|(_, frame)| frame).collect())
}

pub(super) fn apply_minimum_size(
    frame: Rect,
    minimum: WindowMinimumSize,
) -> Result<Rect, LayoutError> {
    let width = frame.width().max(minimum.width);
    let height = frame.height().max(minimum.height);
    let x = i64::from(frame.x()) - i64::from(width - frame.width()) / 2;
    let y = i64::from(frame.y()) - i64::from(height - frame.height()) / 2;
    Rect::new(
        i32::try_from(x).map_err(|_| LayoutError::DegenerateGeometry)?,
        i32::try_from(y).map_err(|_| LayoutError::DegenerateGeometry)?,
        width,
        height,
    )
    .ok_or(LayoutError::DegenerateGeometry)
}
