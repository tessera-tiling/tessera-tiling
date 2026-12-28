// SPDX-License-Identifier: GPL-3.0-or-later
//! The grid layout: every window gets an even share of the area.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use super::weights::{divide_weighted_with_floors, weight_at};
use crate::geometry::Rect;

/// Every window gets an even share of the area; no window is the main one.
///
/// A landscape or square area gets `ceil(sqrt(count))` columns, filled top to
/// bottom one after the other; a portrait area swaps the axes and fills rows
/// left to right. The first lines hold fewer windows and the extra cells go to
/// the last ones: three windows are one full-height column and two stacked on
/// the right, four are two by two. LeftWM and komorebi use the same rule.
///
/// The main pane count and ratio do not apply. The learned width floors reach
/// the columns of a landscape grid and the windows of each row of a portrait
/// one; the height floors reach the windows of each column of a landscape
/// grid and the rows of a portrait one.
pub(super) fn grid(input: SplitInput<'_>, weights: &[u16]) -> Result<Vec<Rect>, LayoutError> {
    let SplitInput {
        area,
        count,
        floor_columns: floors,
        floor_rows: height_floors,
        ceiling_columns: ceilings,
        ceiling_rows: height_ceilings,
        ..
    } = input;
    let sizes = grid_line_sizes(count);
    let lines = sizes.len();
    let line_weights: Vec<u16> = (0..lines).map(|line| weight_at(weights, line)).collect();
    let cell_weights = |first: usize, size: usize| -> Vec<u16> {
        (first..first + size)
            .map(|cell| weight_at(weights, lines + cell))
            .collect()
    };
    let mut frames = Vec::with_capacity(count);
    let mut first = 0;

    if area.width() >= area.height() {
        return columns_of_rows(input, &sizes, weights);
    }
    // A row that holds several windows keeps the tallest floor and the
    // tightest ceiling of them.
    let mut row_floors = Vec::with_capacity(lines);
    let mut row_ceilings = Vec::with_capacity(lines);
    for &size in &sizes {
        row_floors.push(column_floor(height_floors, first..first + size));
        row_ceilings.push(column_ceiling(height_ceilings, first..first + size));
        first += size;
    }
    let rows = divide_weighted_with_floors(
        Strip {
            axis: None,
            start: area.y(),
            length: area.height(),
            floors: &row_floors,
            ceilings: &row_ceilings,
            range: 0..lines,
        },
        &line_weights,
    )
    .map_err(|error| {
        group_error(
            error,
            super::SizeAxis::Height,
            0..count,
            &row_floors,
            area.height(),
        )
    })?;
    first = 0;
    for ((y, height), &size) in rows.into_iter().zip(&sizes) {
        // Each window of a row is a column of its own within that row.
        let columns = divide_weighted_with_floors(
            Strip {
                axis: Some(super::SizeAxis::Width),
                start: area.x(),
                length: area.width(),
                floors,
                ceilings,
                range: first..first + size,
            },
            &cell_weights(first, size),
        )?;
        first += size;
        for (x, width) in columns {
            frames.push(make_frame(i64::from(x), i64::from(y), width, height)?);
        }
    }
    Ok(frames)
}

/// One column per entry of `sizes`, left to right, each holding that many
/// windows as rows of its own, in window order.
///
/// `weights` lists one weight per column and then one per window; a missing
/// weight is the default. A column that holds several windows keeps the
/// widest floor and the tightest ceiling of them.
pub(super) fn columns_of_rows(
    input: SplitInput<'_>,
    sizes: &[usize],
    weights: &[u16],
) -> Result<Vec<Rect>, LayoutError> {
    let SplitInput {
        area,
        count,
        floor_columns: floors,
        floor_rows: height_floors,
        ceiling_columns: ceilings,
        ceiling_rows: height_ceilings,
        ..
    } = input;
    let lines = sizes.len();
    let line_weights: Vec<u16> = (0..lines).map(|line| weight_at(weights, line)).collect();
    let cell_weights = |first: usize, size: usize| -> Vec<u16> {
        (first..first + size)
            .map(|cell| weight_at(weights, lines + cell))
            .collect()
    };
    let mut frames = Vec::with_capacity(count);
    let mut first = 0;
    let mut column_floors = Vec::with_capacity(lines);
    let mut column_ceilings = Vec::with_capacity(lines);
    for &size in sizes {
        column_floors.push(column_floor(floors, first..first + size));
        column_ceilings.push(column_ceiling(ceilings, first..first + size));
        first += size;
    }
    let columns = divide_weighted_with_floors(
        Strip {
            axis: None,
            start: area.x(),
            length: area.width(),
            floors: &column_floors,
            ceilings: &column_ceilings,
            range: 0..lines,
        },
        &line_weights,
    )
    .map_err(|error| {
        group_error(
            error,
            super::SizeAxis::Width,
            0..count,
            &column_floors,
            area.width(),
        )
    })?;

    first = 0;
    for ((x, width), &size) in columns.into_iter().zip(sizes) {
        // Each window of a column is a row of its own within that column.
        let rows = divide_weighted_with_floors(
            Strip {
                axis: Some(super::SizeAxis::Height),
                start: area.y(),
                length: area.height(),
                floors: height_floors,
                ceilings: height_ceilings,
                range: first..first + size,
            },
            &cell_weights(first, size),
        )?;
        first += size;
        for (y, height) in rows {
            frames.push(make_frame(i64::from(x), i64::from(y), width, height)?);
        }
    }
    Ok(frames)
}

/// How many windows each line of a grid of `count` windows holds.
///
/// The grid has `ceil(sqrt(count))` lines and each one takes `remaining
/// windows / remaining lines`, so the extra windows go to the last lines.
pub(super) fn grid_line_sizes(count: usize) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    let lines = (count - 1).isqrt() + 1;
    let mut remaining = count;
    (0..lines)
        .map(|line| {
            let size = remaining / (lines - line);
            remaining -= size;
            size
        })
        .collect()
}
