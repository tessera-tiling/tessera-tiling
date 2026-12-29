// SPDX-License-Identifier: GPL-3.0-or-later
use crate::geometry::Rect;

use super::adaptive_columns::*;
use super::centered::*;
use super::column::*;
use super::four_column::*;
use super::grid::*;
use super::margins::{Floors, bsp_tree_frames, finish_placements, margin_plan};
use super::row::*;
use super::tall::*;
use super::tall_right::*;
use super::three_column::*;
use super::two_pane::*;
use super::wide::*;
use super::widescreen_tall::*;
use super::{
    LayoutError, LayoutId, LayoutOptions, OutputWidth, Placement, SmartGapsMode, WidthLimits,
    WindowFrameMargins, WindowMinimumSize, WindowTile, bsp, weights,
};

/// Computes placements for `windows` inside `area`.
///
/// The returned vector preserves input order. Empty input yields an empty
/// vector; every other request either produces non-empty frames fully inside
/// `area` or an error. `LayoutId::Floating` is the only exception: it places nothing
/// (the backend keeps the frames), without margins or bounds checks.
pub fn compute_layout(
    layout: LayoutId,
    area: Rect,
    windows: &[WindowTile],
    options: &LayoutOptions,
) -> Result<Vec<Placement>, LayoutError> {
    compute_layout_with_margins(LayoutRequest::new(layout, area, windows, options))
}

/// Computes placements with outer and per-frame margins.
/// `request.global_visible_window_count` is intentionally supplied by the
/// caller: smart margins count tiled windows on the active workspace across
/// every output, not just this output's tiles; floating windows never count.
pub fn compute_layout_with_margins(
    request: LayoutRequest<'_>,
) -> Result<Vec<Placement>, LayoutError> {
    compute_layout_from(request, &[], &[], FrameSource::Layout, true)
}

/// Everything a constrained layout computation needs.
///
/// Bundling the parameters keeps the public entry points small and lets the
/// floor-aware variant extend the request without growing the argument list.
#[derive(Clone, Copy, Debug)]
pub struct LayoutRequest<'a> {
    pub layout: LayoutId,
    pub area: Rect,
    pub windows: &'a [WindowTile],
    pub options: &'a LayoutOptions,
    pub frame_margins: WindowFrameMargins,
    /// Tiled windows on the active workspace across every output, used by the
    /// smart margins; floating windows never count.
    pub global_visible_window_count: usize,
    /// Minimum size of each tiled frame.
    ///
    /// Minimum dimensions are applied independently after frame margins by
    /// expanding around the frame center. Floating places nothing, so the backend keeps the frames.
    ///
    /// Compatibility limitation: the layout can return a minimum-sized frame larger
    /// than the screen and only adjusts the focused window's origin afterward.
    /// Tessera rejects any expanded frame outside the padded area instead, because
    /// core placements must remain in-bounds and the backend contract provides no
    /// equivalent focused-window clamp. An expanded frame that grows into a
    /// neighbour it did not share space with is rejected the same way, so an
    /// oversized request never weakens the geometry safety invariant nor produces
    /// overlapping tiles.
    pub minimum_size: WindowMinimumSize,
    /// When outer screen gaps collapse automatically.
    pub smart_gaps: SmartGapsMode,
    /// Whether a window is currently zoomed on this output.
    pub zoomed: bool,
    /// Maximum width of each tiled frame (0 = no ceiling), in window order.
    ///
    /// A window that refuses to grow keeps its ceiling, and the layout caps
    /// its slot there so the neighbour receives the leftover space.
    pub ceiling_widths: &'a [u32],
    /// Maximum height of each tiled frame (0 = no ceiling), in window order.
    pub ceiling_heights: &'a [u32],
    /// Physical width of the output, measured or estimated.
    pub width: OutputWidth,
    /// Width bounds of the `centered` and `adaptive-columns` layouts.
    pub width_limits: WidthLimits,
}

impl<'a> LayoutRequest<'a> {
    /// A request without margins, a global window count, a minimum size or ceilings.
    pub fn new(
        layout: LayoutId,
        area: Rect,
        windows: &'a [WindowTile],
        options: &'a LayoutOptions,
    ) -> Self {
        Self {
            layout,
            area,
            windows,
            options,
            frame_margins: WindowFrameMargins::default(),
            global_visible_window_count: 0,
            minimum_size: WindowMinimumSize::default(),
            smart_gaps: SmartGapsMode::Off,
            zoomed: false,
            ceiling_widths: &[],
            ceiling_heights: &[],
            width: OutputWidth::estimated(area.width()),
            width_limits: WidthLimits::DEFAULT,
        }
    }
}

/// Computes placements with margins, a minimum size and per-window floors.
///
/// `floors` and `height_floors` have one entry per window, in window order:
/// the minimum width and height that window accepts, or zero when nothing is
/// known (a missing entry means zero). A window that refuses to shrink below
/// its real minimum size keeps that size, and the columns or rows that still
/// have slack give the space up, so no window overlaps its neighbour.
///
/// A width floor reaches the layouts that split the area into columns and a
/// height floor the ones that stack windows:
/// [`LayoutId::honours_width_floors`] and [`LayoutId::honours_height_floors`]
/// say which layout takes which. The other layouts ignore them. When the
/// floors do not fit the area at all, or a layout cannot move its slots to
/// honour them, the layout refuses ([`LayoutError::is_refusal`]) instead of
/// overlapping anything.
pub fn compute_layout_with_floors(
    request: LayoutRequest<'_>,
    floors: &[u32],
    height_floors: &[u32],
) -> Result<Vec<Placement>, LayoutError> {
    compute_layout_from(request, floors, height_floors, FrameSource::Layout, true)
}

impl LayoutId {
    /// Whether the layout splits the area into columns and can widen one of
    /// them to a learned width floor.
    ///
    /// The layouts that stack the windows (`row`), cover the area with every
    /// window (`maximized`) or place nothing (`floating`) have no column to
    /// widen, so a width floor never reaches them.
    ///
    /// Width *ceilings* are different: every layout takes them, as a cap on the
    /// column, or, where no neighbour can take the surplus (`maximized`,
    /// `row`, a lone window), as a window centred in the area.
    pub const fn honours_width_floors(self) -> bool {
        !matches!(self, Self::Maximized | Self::Floating | Self::Row)
    }

    /// Whether the layout stacks the windows and can heighten one of them to a
    /// learned height floor.
    ///
    /// The layouts that place the windows side by side (`column`), cover the
    /// area with every window (`maximized`) or place nothing (`floating`)
    /// have no row to heighten, so a height floor never reaches them.
    pub const fn honours_height_floors(self) -> bool {
        !matches!(self, Self::Maximized | Self::Floating | Self::Column)
    }
}

impl LayoutError {
    /// Whether the layout refused to place the windows because they do not
    /// fit the area, so the overflow policy takes over instead of overlapping
    /// them.
    ///
    /// The core refuses with [`LayoutError::FloorsExceedArea`] when the
    /// learned floors do not fit and with [`LayoutError::DegenerateGeometry`]
    /// when the area is too small for the requested frames.
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        self.is_floor_refusal() || matches!(self, Self::DegenerateGeometry)
    }

    /// A split or a window could not retain its established floor.
    #[must_use]
    pub const fn is_floor_refusal(&self) -> bool {
        matches!(
            self,
            Self::FloorsExceedArea
                | Self::StripFloorsExceedArea { .. }
                | Self::GroupFloorsExceedArea(_)
        )
    }
}

/// Where the tiled frames of a request come from.
#[derive(Clone, Copy)]
enum FrameSource<'a> {
    /// The stateless layout function of `request.layout`.
    Layout,
    /// A stateful BSP tree whose leaves are exactly `request.windows`, in
    /// tree order.
    BspTree(&'a bsp::BspTree),
    /// The stateless layout function with the pointer-resized line weights
    /// of the four-column, grid, column and row layouts ([`super::weights`]).
    Weights(&'a [u16]),
}

/// Computes placements like [`compute_layout_with_floors`] for a layout with
/// resizable lines (`4column-*`, `grid`), sized by `weights`.
///
/// A `weights` list that does not have [`super::weight_slot_count`] entries
/// for the window count is ignored: the lines start equal again. Every other
/// layout ignores the weights.
pub fn compute_layout_with_weights(
    request: LayoutRequest<'_>,
    floors: &[u32],
    height_floors: &[u32],
    weights: &[u16],
) -> Result<Vec<Placement>, LayoutError> {
    compute_layout_from(
        request,
        floors,
        height_floors,
        FrameSource::Weights(weights),
        true,
    )
}

/// Computes placements for a stateful BSP tree with the same constraints as
/// [`compute_layout_with_floors`]: screen padding, frame margins, the minimum
/// size and the learned floors.
///
/// `request.windows` (and the floors) must list the tree's windows in tree
/// order; any other window set is rejected with
/// [`LayoutError::DegenerateGeometry`]. A request whose layout is not
/// [`LayoutId::Bsp`] ignores the tree.
pub fn compute_layout_with_bsp_tree(
    request: LayoutRequest<'_>,
    tree: &bsp::BspTree,
    floors: &[u32],
    height_floors: &[u32],
) -> Result<Vec<Placement>, LayoutError> {
    compute_layout_from(
        request,
        floors,
        height_floors,
        FrameSource::BspTree(tree),
        true,
    )
}

/// What a tiled layout splits: the area after the margins, the window count,
/// the options, the learned floors and ceilings as column widths and row
/// heights, and the output width with the bounds of the width-aware layouts.
///
/// Built once per request so every layout takes the same single argument.
#[derive(Clone, Copy)]
pub(super) struct SplitInput<'a> {
    pub(super) area: Rect,
    pub(super) count: usize,
    pub(super) options: &'a LayoutOptions,
    pub(super) floor_columns: &'a [u32],
    pub(super) floor_rows: &'a [u32],
    pub(super) ceiling_columns: &'a [u32],
    pub(super) ceiling_rows: &'a [u32],
    pub(super) width: OutputWidth,
    pub(super) width_limits: WidthLimits,
}

fn compute_layout_from(
    request: LayoutRequest<'_>,
    floors: &[u32],
    height_floors: &[u32],
    source: FrameSource<'_>,
    annotate: bool,
) -> Result<Vec<Placement>, LayoutError> {
    let LayoutRequest {
        layout,
        windows,
        options,
        ..
    } = request;
    if windows.is_empty() {
        return Ok(Vec::new());
    }
    if options.main_pane_count == 0 {
        return Err(LayoutError::InvalidMainPaneCount);
    }
    // Floating places nothing (the backend keeps the frames), so it must run before the margin
    // inset (an empty inset must not turn it into `EmptyArea`) and before the
    // bounds guard below.
    if layout == LayoutId::Floating {
        return floating(windows);
    }

    let floors = Floors {
        widths: floors,
        heights: height_floors,
        ceiling_widths: request.ceiling_widths,
        ceiling_heights: request.ceiling_heights,
    };
    let plan = margin_plan(&request, floors)?;
    let input = SplitInput {
        area: plan.area,
        count: windows.len(),
        options,
        floor_columns: &plan.floor_columns,
        floor_rows: &plan.floor_rows,
        ceiling_columns: &plan.ceiling_columns,
        ceiling_rows: &plan.ceiling_rows,
        width: request.width,
        width_limits: request.width_limits,
    };
    let line_weights = match source {
        FrameSource::Weights(weights) => weights::matching(layout, windows.len(), weights),
        FrameSource::Layout | FrameSource::BspTree(_) => &[],
    };

    let result = (|| {
        Ok(match layout {
            LayoutId::Tall => tall(input)?,
            LayoutId::TallRight => tall_right(input)?,
            LayoutId::Wide => wide(input)?,
            LayoutId::TwoPane => two_pane(input, PaneSide::Left)?,
            LayoutId::TwoPaneRight => two_pane(input, PaneSide::Right)?,
            LayoutId::ThreeColumnLeft => three_column(input, MainColumn::Left)?,
            LayoutId::MiddleWide => three_column(input, MainColumn::Middle)?,
            LayoutId::ThreeColumnRight => three_column(input, MainColumn::Right)?,
            LayoutId::FourColumnLeft => {
                four_column(input, FourColumnMain::MiddleLeft, line_weights)?
            }
            LayoutId::FourColumnRight => {
                four_column(input, FourColumnMain::MiddleRight, line_weights)?
            }
            LayoutId::Maximized => maximized(input.area, input.count),
            LayoutId::Column => column(input, line_weights)?,
            LayoutId::Row => row(input, line_weights)?,
            LayoutId::WidescreenTall => widescreen_tall(input, PaneSide::Left)?,
            LayoutId::WidescreenTallRight => widescreen_tall(input, PaneSide::Right)?,
            LayoutId::Bsp => match source {
                FrameSource::Layout | FrameSource::Weights(_) => bsp::default_frames(input)?,
                FrameSource::BspTree(tree) => bsp_tree_frames(tree, windows, input)?,
            },
            LayoutId::Grid => grid(input, line_weights)?,
            LayoutId::Centered => centered(input)?,
            LayoutId::AdaptiveColumns => adaptive_columns(input)?,
            // Floating returns before the tiled path, so this arm is unreachable.
            LayoutId::Floating => unreachable!("floating layouts return before the margin inset"),
        })
    })();
    let frames = result.map_err(|error| match error {
        LayoutError::StripFloorsExceedArea {
            axis,
            first,
            end,
            available,
            ..
        } => {
            let (floors, gap) = match axis {
                super::SizeAxis::Width => (
                    floors.widths,
                    plan.window_insets.left + plan.window_insets.right,
                ),
                super::SizeAxis::Height => (
                    floors.heights,
                    plan.window_insets.top + plan.window_insets.bottom,
                ),
            };
            let required: u64 = floors
                .iter()
                .skip(first)
                .take(end - first)
                .copied()
                .map(u64::from)
                .sum();
            LayoutError::StripFloorsExceedArea {
                axis,
                first,
                end,
                required: required + u64::from(gap) * (end - first).saturating_sub(1) as u64,
                available: available.saturating_sub(gap),
            }
        }
        LayoutError::GroupFloorsExceedArea(mut group) => {
            let gap = match group.axis {
                super::SizeAxis::Width => plan.window_insets.left + plan.window_insets.right,
                super::SizeAxis::Height => plan.window_insets.top + plan.window_insets.bottom,
            };
            let gap_total = u64::from(gap);
            group.required = group
                .required
                .saturating_sub(gap_total * group.bounded as u64)
                + gap_total * group.parts.saturating_sub(1) as u64;
            group.available = group.available.saturating_sub(gap);
            group.gap = gap;
            if annotate {
                let values = match group.axis {
                    super::SizeAxis::Width => floors.widths,
                    super::SizeAxis::Height => floors.heights,
                };
                // Raising one floor reveals tied maxima without changing the original plan.
                let mut changed = values.to_vec();
                for index in group.first..group.end.min(windows.len()) {
                    let Some(&value) = values.get(index) else {
                        continue;
                    };
                    if value == 0 {
                        continue;
                    }
                    let Some(next) = value.checked_add(1) else {
                        group.contributors.clear();
                        break;
                    };
                    changed[index] = next;
                    let (widths, heights) = match group.axis {
                        super::SizeAxis::Width => (changed.as_slice(), floors.heights),
                        super::SizeAxis::Height => (floors.widths, changed.as_slice()),
                    };
                    match compute_layout_from(request, widths, heights, source, false) {
                        Err(LayoutError::GroupFloorsExceedArea(probe))
                            if probe.axis == group.axis
                                && probe.first == group.first
                                && probe.end == group.end =>
                        {
                            if probe.required > group.required {
                                group.contributors.push(windows[index].window);
                            }
                        }
                        _ => {
                            group.contributors.clear();
                            break;
                        }
                    }
                    changed[index] = value;
                }
            }
            LayoutError::GroupFloorsExceedArea(group)
        }
        other => other,
    })?;

    if frames.len() != windows.len() {
        return Err(LayoutError::DegenerateGeometry);
    }
    let frames = if plan
        .ceiling_columns
        .iter()
        .chain(&plan.ceiling_rows)
        .any(|&ceiling| ceiling > 0)
    {
        let overlapping = layout == LayoutId::Maximized;
        centre_capped(clamp_to_ceilings(frames, &plan), &plan, overlapping)
    } else {
        frames
    };

    finish_placements(&request, floors, &plan, &frames)
}
fn clamp_to_ceilings(mut frames: Vec<Rect>, plan: &super::margins::MarginPlan) -> Vec<Rect> {
    let right = i64::from(plan.area.x()) + i64::from(plan.area.width());
    let bottom = i64::from(plan.area.y()) + i64::from(plan.area.height());
    for (index, frame) in frames.iter_mut().enumerate() {
        let width = plan.ceiling_columns.get(index).copied().unwrap_or(0);
        let height = plan.ceiling_rows.get(index).copied().unwrap_or(0);
        let width_floor = plan.floor_columns.get(index).copied().unwrap_or(0);
        let height_floor = plan.floor_rows.get(index).copied().unwrap_or(0);
        let mut x = frame.x();
        let mut y = frame.y();
        let mut frame_width = frame.width();
        let mut frame_height = frame.height();
        if width > 0 && width >= width_floor && frame_width > width {
            if i64::from(x) + i64::from(frame_width) == right {
                x = i32::try_from(right - i64::from(width)).unwrap_or(x);
            }
            frame_width = width;
        }
        if height > 0 && height >= height_floor && frame_height > height {
            if i64::from(y) + i64::from(frame_height) == bottom {
                y = i32::try_from(bottom - i64::from(height)).unwrap_or(y);
            }
            frame_height = height;
        }
        if (frame_width != frame.width() || frame_height != frame.height())
            && let Some(capped) = Rect::new(x, y, frame_width, frame_height)
        {
            *frame = capped;
        }
    }
    frames
}

/// Centres every slot a ceiling holds below its size, on the axis the cap
/// reaches, when no other window shares that band (a lone window, a full-width
/// row, a full-height column) or when the layout overlaps its windows on
/// purpose (`maximized`). A window next to a neighbour is left
/// alone: the layout already gave the surplus to the neighbour.
fn centre_capped(
    mut frames: Vec<Rect>,
    plan: &super::margins::MarginPlan,
    overlapping: bool,
) -> Vec<Rect> {
    let spans = |frame: Rect| {
        let (x, y) = (i64::from(frame.x()), i64::from(frame.y()));
        (
            x,
            x + i64::from(frame.width()),
            y,
            y + i64::from(frame.height()),
        )
    };
    let originals = frames.clone();
    let alone = |index: usize, horizontal_band: bool| {
        overlapping
            || originals.iter().enumerate().all(|(other, frame)| {
                let (x0, x1, y0, y1) = spans(originals[index]);
                let (a0, a1, b0, b1) = spans(*frame);
                other == index
                    || if horizontal_band {
                        b1 <= y0 || b0 >= y1
                    } else {
                        a1 <= x0 || a0 >= x1
                    }
            })
    };
    let area = plan.area;
    for (index, frame) in originals.iter().enumerate() {
        let wide = plan.ceiling_columns.get(index).copied().unwrap_or(0);
        let high = plan.ceiling_rows.get(index).copied().unwrap_or(0);
        let center_width = wide > 0 && frame.width() >= wide && alone(index, true);
        let center_height = high > 0 && frame.height() >= high && alone(index, false);
        let centered_x = if center_width {
            area.x() + i32::try_from((area.width() - wide) / 2).unwrap_or(0)
        } else {
            frame.x()
        };
        let centered_y = if center_height {
            area.y() + i32::try_from((area.height() - high) / 2).unwrap_or(0)
        } else {
            frame.y()
        };
        let (x, y, width, height) = (frame.x(), frame.y(), frame.width(), frame.height());
        let candidates = [
            (center_width && center_height)
                .then(|| Rect::new(centered_x, centered_y, wide, high))
                .flatten(),
            center_width
                .then(|| Rect::new(centered_x, y, wide, height))
                .flatten(),
            center_height
                .then(|| Rect::new(x, centered_y, width, high))
                .flatten(),
        ];
        if let Some(candidate) = candidates.into_iter().flatten().find(|candidate| {
            overlapping || clear_of_other_slots(index, *candidate, &originals, &frames)
        }) {
            frames[index] = candidate;
        }
    }
    frames
}

fn clear_of_other_slots(
    index: usize,
    candidate: Rect,
    originals: &[Rect],
    placed: &[Rect],
) -> bool {
    originals.iter().enumerate().all(|(other, original)| {
        other == index
            || candidate
                .intersection(if other < index {
                    placed[other]
                } else {
                    *original
                })
                .is_none()
    })
}

/// Floating layouts produce no placements. `FloatingLayout` returns
/// no frame assignments, so the manager leaves every window where the user put
/// it. Returning the current frames instead would re-send geometry the user
/// never asked to change, and a single window without a frame would fail the
/// whole output.
fn floating(_windows: &[WindowTile]) -> Result<Vec<Placement>, LayoutError> {
    Ok(Vec::new())
}

/// Every window covers the inset area; the overlap is intentional. Smart frame
/// margins do not remove screen padding, as in
///::adjustedFrame` (except its built-in-display
/// padding opt-out). This function does not choose the stacking order.
fn maximized(area: Rect, count: usize) -> Vec<Rect> {
    vec![area; count]
}
