// SPDX-License-Identifier: GPL-3.0-or-later
//! Line weights: the pointer-resizable shares of the columns and rows of the
//! four-column, grid, column and row layouts.
//!
//! A drag between two windows of the same group cannot be expressed as a
//! main pane ratio, so each line (column or row of the grid, column of the
//! four-column layout) and each cell inside a line carries a relative weight
//! instead. The slots are laid out as `[line 0 .. line L-1, cell 0 .. cell N-1]`
//! with the cells in window order; the column and row layouts have cells
//! only, and their main pane ratio still sets the span of each group. All
//! weights at [`DEFAULT_WEIGHT`] (or no weights at all) give the equal split
//! the layouts always had.

use super::LayoutError;
use super::LayoutId;
use super::grid::grid_line_sizes;
use super::split::*;

/// Weight of a line or cell nobody resized.
pub const DEFAULT_WEIGHT: u16 = 500;
/// Smallest weight a drag or a stored value may set.
pub const MIN_WEIGHT: u16 = 100;
/// Largest weight a drag or a stored value may set.
pub const MAX_WEIGHT: u16 = 10_000;

/// Whether every line of `weights` keeps a usable share: at least the part of
/// an equal share that [`MIN_WEIGHT`] is of [`DEFAULT_WEIGHT`] (a fifth). The
/// limits of one weight cannot say it, as weights are relative: 125 is a
/// quarter of a line beside 500 and a strip beside 9940.
pub fn weights_are_usable(weights: &[u16]) -> bool {
    let total: u64 = weights.iter().map(|weight| u64::from(*weight)).sum();
    let lines = weights.len() as u64;
    weights.iter().all(|weight| {
        u64::from(*weight) * lines * u64::from(DEFAULT_WEIGHT) >= total * u64::from(MIN_WEIGHT)
    })
}

/// `weights` with the same shares and at most [`DEFAULT_WEIGHT`] for each line.
/// An earlier version stored lists near [`MAX_WEIGHT`], where no line has room
/// to take weight from its neighbour.
pub(crate) fn scaled_down(weights: &[u16]) -> Vec<u16> {
    let total: u64 = weights.iter().map(|weight| u64::from(*weight)).sum();
    let equal_total = weights.len() as u64 * u64::from(DEFAULT_WEIGHT);
    if total <= equal_total {
        return weights.to_vec();
    }
    // Rounded down, so the sum stays in bounds and a usable line stays usable.
    weights
        .iter()
        .map(|weight| u16::try_from(u64::from(*weight) * equal_total / total))
        .map(|weight| weight.unwrap_or(MAX_WEIGHT).clamp(MIN_WEIGHT, MAX_WEIGHT))
        .collect()
}

/// Number of weight slots of `layout` over `count` windows, or `None` when
/// the layout has no resizable lines.
///
/// Weights describe one arrangement: a list of another length (a different
/// window count) is ignored by the layouts and the lines start equal again.
pub fn weight_slot_count(layout: LayoutId, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    match layout {
        LayoutId::FourColumnLeft | LayoutId::FourColumnRight => Some(FOUR_COLUMNS + count),
        LayoutId::Column | LayoutId::Row => Some(count),
        LayoutId::Grid => Some(grid_line_sizes(count).len() + count),
        // Spelled out so a new layout must decide whether its lines are resizable.
        LayoutId::Tall
        | LayoutId::TallRight
        | LayoutId::Wide
        | LayoutId::TwoPane
        | LayoutId::TwoPaneRight
        | LayoutId::ThreeColumnLeft
        | LayoutId::MiddleWide
        | LayoutId::ThreeColumnRight
        | LayoutId::Maximized
        | LayoutId::Floating
        | LayoutId::WidescreenTall
        | LayoutId::WidescreenTallRight
        | LayoutId::Bsp
        | LayoutId::Centered
        | LayoutId::AdaptiveColumns => None,
    }
}

/// The number of columns of the four-column layouts.
pub(super) const FOUR_COLUMNS: usize = 4;

/// The weights of `layout` over `count` windows: `weights` when it has the
/// right length, otherwise nothing (every line equal).
pub(super) fn matching(layout: LayoutId, count: usize, weights: &[u16]) -> &[u16] {
    match weight_slot_count(layout, count) {
        Some(slots) if slots == weights.len() => weights,
        _ => &[],
    }
}

/// The weight at `slot`, [`DEFAULT_WEIGHT`] when absent.
pub(super) fn weight_at(weights: &[u16], slot: usize) -> u16 {
    weights.get(slot).copied().unwrap_or(DEFAULT_WEIGHT)
}

/// Splits `length` into panes sized by `weights`, with the cumulative boundary
/// rounding of [`divide`]; equal weights give exactly [`divide`].
pub(super) fn divide_weighted(
    start: i32,
    length: u32,
    weights: &[u16],
) -> Result<Vec<(i32, u32)>, LayoutError> {
    if weights.windows(2).all(|pair| pair[0] == pair[1]) {
        return divide(start, length, weights.len());
    }
    let total: f64 = weights.iter().map(|weight| f64::from(*weight)).sum();
    let mut cumulative = 0.0;
    let mut edges = vec![0_u32];
    for weight in weights {
        cumulative += f64::from(*weight);
        edges.push((f64::from(length) * cumulative / total).round() as u32);
    }
    edges
        .windows(2)
        .map(|pair| {
            let size = pair[1] - pair[0];
            if size == 0 {
                return Err(LayoutError::DegenerateGeometry);
            }
            Ok((shifted(start, &[pair[0]])?, size))
        })
        .collect()
}

/// [`divide_weighted`] that keeps the floors of the windows in `range`.
pub(super) fn divide_weighted_with_floors(
    strip: Strip<'_>,
    weights: &[u16],
) -> Result<Vec<(i32, u32)>, LayoutError> {
    let mut panes = divide_weighted(strip.start, strip.length, weights)?;
    restack(&mut panes, strip, false)?;
    Ok(panes)
}
