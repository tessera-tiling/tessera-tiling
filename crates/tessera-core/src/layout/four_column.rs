// SPDX-License-Identifier: GPL-3.0-or-later
//! The four-column layout: a main column flanked by two others, with the
//! fourth column holding the rest.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use super::weights::{FOUR_COLUMNS, divide_weighted, divide_weighted_with_floors, weight_at};
use crate::geometry::Rect;

/// Four columns, equal unless `weights` says otherwise, with four
/// independently split pane heights.
///
/// `main_pane_ratio` is decoded but never read by
/// `FourColumnLayout`, so it is neither used nor validated here. A pointer
/// resize moves the column and pane `weights` instead (slots: the four
/// columns left to right, then one per window in window order; see
/// [`super::weights`]).
///
/// ## Column width: cumulative quarters
///
/// The upstream gives every column the fixed width `round(width / 4)` at
/// `0, q, 2q, 3q`, which leaves a gap or runs past the work area when the
/// width is not a multiple of four. Tessera splits the width cumulatively,
/// as every other layout does, so the four columns cover the area exactly.
pub(super) fn four_column(
    input: SplitInput<'_>,
    main_column: FourColumnMain,
    weights: &[u16],
) -> Result<Vec<Rect>, LayoutError> {
    let SplitInput {
        area,
        count,
        options,
        floor_columns: floors,
        floor_rows: height_floors,
        ceiling_columns: ceilings,
        ceiling_rows: height_ceilings,
        ..
    } = input;
    let (main, non_main) = pane_counts(count, options);
    let unit = (non_main / 3).max(1);
    // Four cumulative shares: the columns cover the area with no gap or overflow.
    let column_weights: Vec<u16> = (0..FOUR_COLUMNS)
        .map(|slot| weight_at(weights, slot))
        .collect();
    let mut columns = divide_weighted(area.x(), area.width(), &column_weights)?;

    // Nominal pane sizes, filled in window order and clipped to the windows
    // that actually exist (only short window lists leave empty panes).
    let quotas = [main, unit + (non_main.max(3) % 3), unit, unit];
    let mut remaining = count;
    let mut actual = [0_usize; 4];
    for (slot, quota) in actual.iter_mut().zip(quotas) {
        *slot = quota.min(remaining);
        remaining -= *slot;
    }

    let order = match main_column {
        FourColumnMain::MiddleLeft => [1, 2, 0, 3],
        FourColumnMain::MiddleRight => [2, 1, 3, 0],
    };

    // The window groups are billed in quota order and group `k` lands in
    // column `order[k]`, exactly as the frames are emitted below, so each
    // column knows which windows it holds and which floor it must respect.
    let mut column_floors = [0_u32; 4];
    let mut column_ceilings = [0_u32; 4];
    let mut next_window = 0_usize;
    for (column_index, pane_count) in order.into_iter().zip(actual) {
        column_floors[column_index] = column_floor(floors, next_window..next_window + pane_count);
        column_ceilings[column_index] =
            column_ceiling(ceilings, next_window..next_window + pane_count);
        next_window += pane_count;
    }
    let mut widths = columns.iter().map(|(_, width)| *width).collect::<Vec<_>>();
    apply_floors(&mut widths, &column_floors).map_err(|error| {
        group_error(
            error,
            super::SizeAxis::Width,
            0..count,
            &column_floors,
            area.width(),
        )
    })?;
    apply_ceilings(&mut widths, &column_floors, &column_ceilings)?;
    // The bounds changed the column widths, so the origins have to be
    // recomputed: a column that grew or shrank would otherwise overlap its
    // neighbour or leave a gap in the wrong place.
    let mut origin = area.x();
    for (column, width) in columns.iter_mut().zip(widths) {
        *column = (origin, width);
        origin = shifted(origin, &[width])?;
    }

    let mut frames = Vec::with_capacity(count);
    let mut next_window = 0_usize;
    for (column_index, pane_count) in order.into_iter().zip(actual) {
        if pane_count == 0 {
            continue;
        }
        let (x, width) = columns[column_index];
        // The upstream stacks panes of a fixed `round(height / paneCount)`
        //, which overflows the area when the height is not a
        // multiple of the pane count. Cumulative edges keep the stack inside,
        // and every row keeps the height floor of its window.
        let row_weights: Vec<u16> = (next_window..next_window + pane_count)
            .map(|window| weight_at(weights, FOUR_COLUMNS + window))
            .collect();
        let rows = divide_weighted_with_floors(
            Strip {
                axis: Some(super::SizeAxis::Height),
                start: area.y(),
                length: area.height(),
                floors: height_floors,
                ceilings: height_ceilings,
                range: next_window..next_window + pane_count,
            },
            &row_weights,
        )?;
        next_window += pane_count;
        for (y, height) in rows {
            frames.push(make_frame(i64::from(x), i64::from(y), width, height)?);
        }
    }
    Ok(frames)
}

/// Which of the four columns holds the main pane.
#[derive(Clone, Copy)]
pub(super) enum FourColumnMain {
    MiddleLeft,
    MiddleRight,
}
