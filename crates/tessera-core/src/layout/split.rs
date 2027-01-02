// SPDX-License-Identifier: GPL-3.0-or-later
//! Splitting primitives shared by the layout algorithms: cumulative
//! divisions, ratio spans and the floors and ceilings of columns and rows.

use std::ops::Range;

use super::{LayoutError, LayoutOptions, SizeAxis};
use crate::geometry::Rect;

pub(super) fn group_error(
    error: LayoutError,
    axis: SizeAxis,
    members: Range<usize>,
    floors: &[u32],
    available: u32,
) -> LayoutError {
    if error != LayoutError::FloorsExceedArea {
        return error;
    }
    LayoutError::GroupFloorsExceedArea(super::SplitGroupViolation {
        axis,
        first: members.start,
        end: members.end,
        required: floors.iter().copied().map(u64::from).sum(),
        available,
        parts: floors.len(),
        bounded: floors.iter().filter(|&&floor| floor != 0).count(),
        gap: 0,
        contributors: Vec::new(),
    })
}

/// The floor of the window at `index`, or zero when nothing is known.
///
/// `floors` is indexed by window order, so a missing entry means "no floor".
pub(super) fn window_floor(floors: &[u32], index: usize) -> u32 {
    floors.get(index).copied().unwrap_or(0)
}

/// The ceiling of the window at `index`, or zero when nothing is known.
///
/// `ceilings` is indexed by window order, so a missing entry means "no ceiling".
pub(super) fn window_ceiling(ceilings: &[u32], index: usize) -> u32 {
    ceilings.get(index).copied().unwrap_or(0)
}

/// The floor of the column (or row) holding the windows in `range`.
///
/// A line that holds several windows keeps the largest floor of them: one
/// window that refuses to shrink is enough to push the whole line.
pub(super) fn column_floor(floors: &[u32], range: Range<usize>) -> u32 {
    range
        .map(|index| window_floor(floors, index))
        .max()
        .unwrap_or(0)
}

/// The ceiling of the column (or row) holding the windows in `range`.
///
/// A line that holds several windows keeps the tightest ceiling of them: one
/// window that refuses to grow caps the whole line, or the neighbour would
/// leave a gap beside it.
pub(super) fn column_ceiling(ceilings: &[u32], range: Range<usize>) -> u32 {
    range
        .map(|index| window_ceiling(ceilings, index))
        .filter(|ceiling| *ceiling > 0)
        .min()
        .unwrap_or(0)
}

/// The floors of the two lines of a main/secondary layout: the main line holds
/// the first `main` windows, the secondary line the rest up to `count`.
pub(super) fn two_column_floors(floors: &[u32], main: usize, count: usize) -> [u32; 2] {
    [
        column_floor(floors, 0..main),
        column_floor(floors, main..count),
    ]
}

/// The ceilings of the two lines of a main/secondary layout.
pub(super) fn two_column_ceilings(ceilings: &[u32], main: usize, count: usize) -> [u32; 2] {
    [
        column_ceiling(ceilings, 0..main),
        column_ceiling(ceilings, main..count),
    ]
}

/// The floor of the line that holds the windows in `range` one after the
/// other along the split: the sum of their floors.
pub(super) fn summed_floor(floors: &[u32], range: Range<usize>) -> u32 {
    range
        .map(|index| window_floor(floors, index))
        .fold(0, u32::saturating_add)
}

/// A span `start..start + length` cut into one pane per window of `range`,
/// with the floors and ceilings of those windows.
#[derive(Clone)]
pub(super) struct Strip<'a> {
    pub(super) axis: Option<SizeAxis>,
    pub(super) start: i32,
    pub(super) length: u32,
    pub(super) floors: &'a [u32],
    pub(super) ceilings: &'a [u32],
    pub(super) range: Range<usize>,
}

/// Splits the strip into `count` top-down panes that keep the floors and
/// ceilings of the windows in `strip.range`.
///
/// The panes start as [`divide`]; a pane below its floor grows and the panes
/// with slack shrink proportionally ([`apply_floors`]), then a pane above its
/// ceiling shrinks and the panes with room take the surplus
/// ([`apply_ceilings`]), so the panes still cover `start..start + length`
/// exactly when at least one pane has room, or pack from the start when every
/// pane is at its ceiling.
pub(super) fn divide_with_floors(
    strip: Strip<'_>,
    count: usize,
) -> Result<Vec<(i32, u32)>, LayoutError> {
    let mut panes = divide(strip.start, strip.length, count)?;
    restack(&mut panes, strip, false)?;
    Ok(panes)
}

/// [`divide_bottom_up`] with the floors of [`divide_with_floors`]: the first
/// pane stays at the bottom.
pub(super) fn divide_bottom_up_with_floors(
    strip: Strip<'_>,
    count: usize,
) -> Result<Vec<(i32, u32)>, LayoutError> {
    let mut panes = divide_bottom_up(strip.start, strip.length, count)?;
    restack(&mut panes, strip, true)?;
    Ok(panes)
}

/// The floors of the windows in `range`; windows past the end of `floors`
/// have none.
fn floors_in(floors: &[u32], range: Range<usize>) -> &[u32] {
    let end = range.end.min(floors.len());
    &floors[range.start.min(end)..end]
}

/// The ceilings of the windows in `range`; windows past the end of `ceilings`
/// have none.
fn ceilings_in(ceilings: &[u32], range: Range<usize>) -> &[u32] {
    let end = range.end.min(ceilings.len());
    &ceilings[range.start.min(end)..end]
}

/// Gives the panes that cover `start..start + length`, one per window of
/// `range`, the floors and ceilings of those windows: a pane below its floor
/// grows, the panes with slack shrink proportionally ([`apply_floors`]), a
/// pane above its ceiling shrinks and the panes with room take the surplus
/// ([`apply_ceilings`]), and the origins are rebuilt top-down or bottom-up.
/// Panes without a floor or ceiling keep their sizes.
pub(super) fn restack(
    panes: &mut [(i32, u32)],
    strip: Strip<'_>,
    bottom_up: bool,
) -> Result<(), LayoutError> {
    let Strip {
        axis,
        start,
        length,
        floors,
        ceilings,
        range,
    } = strip;
    let floors = floors_in(floors, range.clone());
    let ceilings = ceilings_in(ceilings, range.clone());
    if floors.iter().all(|floor| *floor == 0) && ceilings.iter().all(|ceiling| *ceiling == 0) {
        return Ok(());
    }
    let mut sizes: Vec<u32> = panes.iter().map(|(_, size)| *size).collect();
    let floor_error = |error| match axis {
        Some(axis) => LayoutError::StripFloorsExceedArea {
            axis,
            first: range.start,
            end: range.end,
            required: floors.iter().copied().map(u64::from).sum(),
            available: length,
        },
        None => error,
    };
    apply_floors(&mut sizes, floors).map_err(floor_error)?;
    // A floor can consume the last point of an unbounded slot. Preserve the
    // split responsible for that collapse so overflow can try its members.
    if sizes.contains(&0) {
        return Err(floor_error(LayoutError::FloorsExceedArea));
    }
    apply_ceilings(&mut sizes, floors, ceilings)?;
    // `apply_floors` keeps the sum; `apply_ceilings` may leave a surplus
    // unplaced when every pane is at its ceiling, so the sizes can add up to
    // less than `length` and the panes pack from the start.
    let mut used = 0_u32;
    for (pane, size) in panes.iter_mut().zip(sizes) {
        let offset = if bottom_up {
            length
                .checked_sub(used + size)
                .ok_or(LayoutError::DegenerateGeometry)?
        } else {
            used
        };
        *pane = (shifted(start, &[offset])?, size);
        used += size;
    }
    Ok(())
}

/// Splits `length` into two panes, the first taking `milli` thousandths, that
/// keep `floors` and `ceilings`: a pane below its floor grows and the other
/// gives way, a pane above its ceiling shrinks and the other takes the
/// surplus, so the bounds win over the ratio ([`apply_floors`],
/// [`apply_ceilings`]).
pub(super) fn divide_at(
    start: i32,
    length: u32,
    milli: u16,
    floors: [u32; 2],
    ceilings: [u32; 2],
) -> Result<Vec<(i32, u32)>, LayoutError> {
    let (first, second) = split_at_ratio(length, f64::from(milli) / 1000.0, f64::round)?;
    let mut sizes = [first, second];
    if floors.iter().any(|floor| *floor > 0) {
        apply_floors(&mut sizes, &floors)?;
    }
    apply_ceilings(&mut sizes, &floors, &ceilings)?;
    Ok(vec![
        (start, sizes[0]),
        (shifted(start, &[sizes[0]])?, sizes[1]),
    ])
}

/// Applies per-pane floors to the panes of one line of a layout: the columns
/// of a row of columns, or the rows of a stack.
///
/// `floors` has one entry per pane: the minimum size that pane must keep, or
/// zero when nothing is known. A pane larger than its floor keeps its size;
/// the space taken by the panes that had to grow is taken back from the
/// panes that stayed above their floor, proportionally, so the sum of the
/// sizes is preserved.
///
/// Returns [`LayoutError::FloorsExceedArea`] when the floors do not fit the
/// area at all, or when there is no slack left to reclaim.
pub fn apply_floors(columns: &mut [u32], floors: &[u32]) -> Result<(), LayoutError> {
    let total: u64 = columns.iter().map(|column| u64::from(*column)).sum();
    let required: u64 = floors
        .iter()
        .copied()
        .filter(|floor| *floor > 0)
        .map(u64::from)
        .sum();
    if required > total {
        return Err(LayoutError::FloorsExceedArea);
    }

    let mut deficit: u64 = 0;
    for (column, floor) in columns.iter_mut().zip(floors.iter().copied()) {
        if floor > *column {
            deficit += u64::from(floor - *column);
            *column = floor;
        }
    }
    if deficit == 0 {
        return Ok(());
    }

    let slack_of = |index: usize| -> u64 {
        let column = u64::from(columns[index]);
        let floor = u64::from(floors.get(index).copied().unwrap_or(0));
        column.saturating_sub(floor)
    };
    let slack_total: u64 = (0..columns.len()).map(slack_of).sum();
    if slack_total < deficit {
        return Err(LayoutError::FloorsExceedArea);
    }

    let mut taken = vec![0u32; columns.len()];
    let mut remaining = deficit;
    for (index, slot) in taken.iter_mut().enumerate() {
        let slack = slack_of(index);
        if slack == 0 {
            continue;
        }
        let share = (deficit * slack / slack_total) as u32;
        let take = share.min(slack as u32);
        *slot = take;
        remaining -= u64::from(take);
    }
    for (index, slot) in taken.iter_mut().enumerate() {
        if remaining == 0 {
            break;
        }
        let slack = (slack_of(index) as u32).saturating_sub(*slot);
        let take = slack.min(remaining as u32);
        *slot += take;
        remaining -= u64::from(take);
    }
    if remaining > 0 {
        return Err(LayoutError::FloorsExceedArea);
    }

    for (index, column) in columns.iter_mut().enumerate() {
        *column -= taken[index];
    }
    Ok(())
}

/// Applies per-pane ceilings to the panes of one line of a layout, after
/// [`apply_floors`].
///
/// `ceilings` has one entry per pane: the maximum size that pane may keep, or
/// zero when nothing is known (unlimited). A pane above its ceiling shrinks to
/// it — but never below its floor — and the surplus is handed to the panes
/// that still have room, proportionally. A pane with no ceiling has room for
/// the whole surplus. When every pane is at its ceiling the surplus stays
/// unplaced: the panes pack from the start and the leftover is a gap no
/// window can fill, which is correct rather than an overlap.
///
/// Never returns an error: a ceiling only removes space, so it cannot make
/// the line fail the way oversized floors do.
pub fn apply_ceilings(
    columns: &mut [u32],
    floors: &[u32],
    ceilings: &[u32],
) -> Result<(), LayoutError> {
    let mut surplus: u64 = 0;
    for (index, column) in columns.iter_mut().enumerate() {
        let floor = floors.get(index).copied().unwrap_or(0);
        let ceiling = ceilings.get(index).copied().unwrap_or(0);
        // A ceiling below the floor is contradictory; the floor wins so the
        // window never overlaps its neighbour.
        if ceiling > 0 && ceiling >= floor && *column > ceiling {
            surplus += u64::from(*column - ceiling);
            *column = ceiling;
        }
    }
    if surplus == 0 {
        return Ok(());
    }

    let room_of = |index: usize| -> u64 {
        let column = u64::from(columns[index]);
        let ceiling = ceilings.get(index).copied().unwrap_or(0);
        if ceiling == 0 {
            surplus
        } else {
            u64::from(ceiling).saturating_sub(column)
        }
    };
    let rooms: Vec<u64> = (0..columns.len()).map(room_of).collect();
    let room_total: u64 = rooms.iter().sum();
    if room_total == 0 {
        // Every pane is at its ceiling: the leftover stays as a gap.
        return Ok(());
    }

    let mut remaining = surplus;
    let mut given = vec![0u64; columns.len()];
    for (index, &room) in rooms.iter().enumerate() {
        if room == 0 || remaining == 0 {
            continue;
        }
        let share = surplus * room / room_total;
        let take = share.min(room).min(remaining);
        given[index] = take;
        remaining -= take;
    }
    for (index, &room) in rooms.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        let slack = room - given[index];
        if slack == 0 {
            continue;
        }
        let take = slack.min(remaining);
        given[index] += take;
        remaining -= take;
    }
    for (index, take) in given.into_iter().enumerate() {
        columns[index] += u32::try_from(take).unwrap_or(u32::MAX);
    }
    Ok(())
}

pub(super) fn validate_ratio(ratio: f64) -> Result<(), LayoutError> {
    if ratio.is_finite() && ratio > 0.0 && ratio < 1.0 {
        Ok(())
    } else {
        Err(LayoutError::InvalidMainPaneRatio)
    }
}

/// Splits `length` into `count` panes with cumulative boundary rounding.
///
/// `edge(i) = start + round(length * i / count)`; every pane is the difference
/// between consecutive edges, so panes cover `start..start + length` exactly.
pub(super) fn divide(
    start: i32,
    length: u32,
    count: usize,
) -> Result<Vec<(i32, u32)>, LayoutError> {
    if count == 0 {
        return Err(LayoutError::DegenerateGeometry);
    }

    let edge =
        |position: usize| (f64::from(length) * position as f64 / count as f64).round() as u32;
    (0..count)
        .map(|index| {
            let offset = edge(index);
            let size = edge(index + 1) - offset;
            if size == 0 {
                return Err(LayoutError::DegenerateGeometry);
            }
            let x = i64::from(start)
                .checked_add(i64::from(offset))
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(LayoutError::DegenerateGeometry)?;
            Ok((x, size))
        })
        .collect()
}

/// Splits `length` into `count` panes filled bottom-up.
///
/// Pane `j` has bottom edge `start + length - round(length * j / count)` and
/// top edge `start + length - round(length * (j + 1) / count)`, matching the
/// brief's TallRight formula.
pub(super) fn divide_bottom_up(
    start: i32,
    length: u32,
    count: usize,
) -> Result<Vec<(i32, u32)>, LayoutError> {
    let edges = edges(length, count)?;
    edges
        .windows(2)
        .map(|pair| {
            let (top, bottom) = (pair[0], pair[1]);
            let size = bottom - top;
            if size == 0 {
                return Err(LayoutError::DegenerateGeometry);
            }
            let offset = length - bottom;
            let y = i64::from(start)
                .checked_add(i64::from(offset))
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(LayoutError::DegenerateGeometry)?;
            Ok((y, size))
        })
        .collect()
}

/// Cumulative rounded offsets for `count` panes over `length` pixels.
pub(super) fn edges(length: u32, count: usize) -> Result<Vec<u32>, LayoutError> {
    if count == 0 || count > u32::MAX as usize {
        return Err(LayoutError::DegenerateGeometry);
    }

    let count = count as u32;
    let mut edges = Vec::with_capacity(count as usize + 1);
    for index in 0..=count {
        let offset = (f64::from(length) * f64::from(index) / f64::from(count)).round();
        edges.push(offset as u32);
    }
    Ok(edges)
}

/// Splits `length` into a main and a secondary span at `ratio`.
///
/// The main span is clamped to at least one pixel and at least one pixel is
/// left for the secondary span.
pub(super) fn ratio_span(length: u32, ratio: f64) -> Result<(u32, u32), LayoutError> {
    split_at_ratio(length, ratio, f64::round)
}

/// Splits `length` into a main and a secondary span at `ratio`, flooring the
/// main span instead of rounding it away from zero.
///
/// Rows floor the main span, while
/// the other layouts round. Only `row` uses this variant; the rest keep
/// [`ratio_span`]. The clamp is kept so the split never produces an empty
/// pane.
pub(super) fn ratio_span_floor(length: u32, ratio: f64) -> Result<(u32, u32), LayoutError> {
    split_at_ratio(length, ratio, f64::floor)
}

/// The split shared by [`ratio_span`] and [`ratio_span_floor`]; `snap` turns
/// the exact main span into whole pixels.
pub(super) fn split_at_ratio(
    length: u32,
    ratio: f64,
    snap: fn(f64) -> f64,
) -> Result<(u32, u32), LayoutError> {
    if length < 2 {
        return Err(LayoutError::DegenerateGeometry);
    }

    let main = snap(f64::from(length) * ratio).clamp(1.0, f64::from(length - 1)) as u32;
    Ok((main, length - main))
}

/// The main and secondary spans of `length`: split at the validated `ratio`
/// when there is a secondary pane, the whole length for the main one
/// otherwise.
pub(super) fn main_split(
    length: u32,
    ratio: f64,
    has_secondary: bool,
) -> Result<(u32, u32), LayoutError> {
    if !has_secondary {
        return Ok((length, 0));
    }
    validate_ratio(ratio)?;
    ratio_span(length, ratio)
}

/// How many of `count` windows the main pane holds, and how many are left.
pub(super) fn pane_counts(count: usize, options: &LayoutOptions) -> (usize, usize) {
    let main = count.min(options.main_pane_count);
    (main, count - main)
}

pub(super) fn make_frame(x: i64, y: i64, width: u32, height: u32) -> Result<Rect, LayoutError> {
    let x = i32::try_from(x).map_err(|_| LayoutError::DegenerateGeometry)?;
    let y = i32::try_from(y).map_err(|_| LayoutError::DegenerateGeometry)?;
    Rect::new(x, y, width, height).ok_or(LayoutError::DegenerateGeometry)
}

/// Adds unsigned pane offsets to a signed origin, rejecting overflow.
pub(super) fn shifted(start: i32, offsets: &[u32]) -> Result<i32, LayoutError> {
    let total: i64 = offsets.iter().map(|offset| i64::from(*offset)).sum();
    i64::from(start)
        .checked_add(total)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or(LayoutError::DegenerateGeometry)
}
