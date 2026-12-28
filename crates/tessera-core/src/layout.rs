// SPDX-License-Identifier: GPL-3.0-or-later
//! Tiling layouts.
//!
//! Frames are expressed in screen-root/global desktop coordinates and are always derived
//! from an already-discovered work area. Split boundaries use cumulative
//! rounding so the panes on one axis cover the area exactly, without gaps,
//! overlaps, or out-of-bounds frames.

mod adaptive_columns;
pub mod bsp;
mod centered;
mod column;
mod compute;
mod four_column;
mod grid;
mod id;
mod margins;
mod row;
mod split;
mod suggest;
mod swap_plan;
mod swap_search;
mod tall;
mod tall_right;
mod three_column;
mod two_pane;
mod types;
mod weights;
mod wide;
mod widescreen_tall;

pub use compute::{
    LayoutRequest, compute_layout, compute_layout_with_bsp_tree, compute_layout_with_floors,
    compute_layout_with_margins, compute_layout_with_weights,
};
pub use id::{LAYOUT_META, LayoutId, LayoutMeta};
pub use split::{apply_ceilings, apply_floors};
pub use suggest::{
    Aspect, LARGE_MIN_WIDTH_MM, OutputClass, PORTRAIT_MAX_ASPECT, SUPER_ULTRAWIDE_MIN_ASPECT,
    SwapCandidateOutput, SwapScore, ULTRAWIDE_MIN_ASPECT, classify_output, score_swap_candidate,
    suggest_builtin_swap_layout, suggest_layout,
};
pub use swap_plan::{SwapInverse, SwapSearchPlan, SwapWitness};
pub use swap_search::{SwapChoice, SwapRanking, SwapSearchResult};
pub use types::{
    ADAPTIVE_MAX_COLUMNS, ESTIMATE_LOGICAL_PPI, LayoutOptions, OutputWidth, Placement,
    ScreenPadding, SmartGapsMode, WidthLimits, WindowFrameMargins, WindowId, WindowMinimumSize,
    WindowTile,
};
pub(crate) use weights::scaled_down;
pub use weights::{DEFAULT_WEIGHT, MAX_WEIGHT, MIN_WEIGHT, weight_slot_count, weights_are_usable};

/// Maximum layout changes kept until a custom layout evaluation drains them.
pub const MAX_QUEUED_LAYOUT_CHANGES: usize = 64;

/// A window a layout script is asked to place: its snapshot, the frame the
/// script starts from and whether it holds focus.
#[derive(Clone, Copy, Debug)]
pub struct LayoutWindow<'a> {
    pub window: &'a crate::observed::Window,
    /// Backend frame, or the work area when the backend reports none.
    pub frame: crate::geometry::Rect,
    pub is_focused: bool,
}

/// Selects the windows a layout script places: drops `minimized` (the native
/// path minimizes them), puts the focused application's windows first when the
/// focused window has an identity, keeps input order otherwise, and defaults
/// each frame to `area`.
pub fn layout_windows<'a>(
    windows: impl IntoIterator<Item = &'a crate::observed::Window>,
    minimized: &[WindowId],
    focused: Option<WindowId>,
    area: crate::geometry::Rect,
) -> Vec<LayoutWindow<'a>> {
    let placed: Vec<LayoutWindow<'a>> = windows
        .into_iter()
        .filter(|window| !minimized.contains(&window.id()))
        .map(|window| LayoutWindow {
            window,
            frame: window.observed.frame.unwrap_or(area),
            is_focused: focused == Some(window.id()),
        })
        .collect();
    let Some(application) = placed
        .iter()
        .find(|window| window.is_focused)
        .map(|window| window.window.application_identity())
        .filter(|identity| !identity.is_empty())
    else {
        return placed;
    };
    let (mut first, rest): (Vec<_>, Vec<_>) = placed
        .into_iter()
        .partition(|window| window.window.application_identity() == application);
    first.extend(rest);
    first
}

/// Reasons a layout request cannot produce valid frames.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum LayoutError {
    /// Applying the configured margins left no usable area.
    #[error("area is empty after applying margins")]
    EmptyArea,
    /// `main_pane_count` was zero.
    #[error("main pane count must be at least 1")]
    InvalidMainPaneCount,
    /// `main_pane_ratio` was not a finite value strictly between 0 and 1.
    #[error("main pane ratio must be a finite value between 0 and 1")]
    InvalidMainPaneRatio,
    /// The requested split cannot produce non-empty in-bounds panes.
    #[error("area is too small for the requested layout")]
    DegenerateGeometry,
    /// The learned minimum sizes of the windows do not fit the area.
    #[error("learned minimum sizes do not fit the area")]
    FloorsExceedArea,
    /// The contiguous group of windows whose minimums exceed its split.
    #[error(
        "minimum sizes of slots {first}..{end} require {required} of {available} points on {axis:?}"
    )]
    StripFloorsExceedArea {
        axis: SizeAxis,
        first: usize,
        end: usize,
        required: u64,
        available: u32,
    },
    /// An outer split failed; its parts can contain several window slots.
    #[error(transparent)]
    GroupFloorsExceedArea(SplitGroupViolation),
}

/// Axis of a size constraint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SizeAxis {
    Width,
    Height,
}

/// Minimum demand of a group of split parts on one axis.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error(
    "minimum sizes of slots {first}..{end} require {required} of {available} points on {axis:?}"
)]
pub struct SplitGroupViolation {
    pub axis: SizeAxis,
    pub first: usize,
    pub end: usize,
    pub required: u64,
    pub available: u32,
    pub parts: usize,
    pub(crate) bounded: usize,
    pub gap: u32,
    /// Windows whose established floors contribute to this split.
    pub contributors: Vec<WindowId>,
}

impl LayoutError {
    pub(crate) fn floor_group(&self) -> Option<(SizeAxis, std::ops::Range<usize>)> {
        match self {
            Self::StripFloorsExceedArea {
                axis, first, end, ..
            } => Some((*axis, *first..*end)),
            Self::GroupFloorsExceedArea(group) => Some((group.axis, group.first..group.end)),
            _ => None,
        }
    }
}
