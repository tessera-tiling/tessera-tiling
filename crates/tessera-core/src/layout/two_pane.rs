// SPDX-License-Identifier: GPL-3.0-or-later
//! The `two_pane` layout: one main pane on one side and every other window sharing the opposite side.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use crate::geometry::Rect;

/// Which side the main pane occupies in a landscape two-pane split.
#[derive(Clone, Copy)]
pub(super) enum PaneSide {
    Left,
    Right,
}

/// Two-pane layouts, where every window after the main pane reuses one frame.
pub(super) fn two_pane(input: SplitInput<'_>, side: PaneSide) -> Result<Vec<Rect>, LayoutError> {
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
    let main = count.min(options.main_pane_count);
    let has_secondary = count > 1;

    let frames = if area.width() >= area.height() {
        let (mut main_width, mut secondary_width) =
            main_split(area.width(), options.main_pane_ratio, has_secondary)?;
        if has_secondary {
            let mut widths = [main_width, secondary_width];
            let column_floors = [
                column_floor(floors, 0..main),
                column_floor(floors, main..count),
            ];
            let column_ceilings = [
                column_ceiling(ceilings, 0..main),
                column_ceiling(ceilings, main..count),
            ];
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
            main_width = widths[0];
            secondary_width = widths[1];
        } else {
            main_width = bounded_shared_span(
                main_width,
                column_floor(floors, 0..main),
                column_ceiling(ceilings, 0..main),
            )?;
        }
        let main_height = bounded_shared_span(
            area.height(),
            column_floor(height_floors, 0..main),
            column_ceiling(height_ceilings, 0..main),
        )?;
        let secondary_height = if has_secondary {
            bounded_shared_span(
                area.height(),
                column_floor(height_floors, main..count),
                column_ceiling(height_ceilings, main..count),
            )?
        } else {
            0
        };
        let main_x = match side {
            PaneSide::Left => i64::from(area.x()),
            PaneSide::Right => i64::from(area.x()) + i64::from(area.width() - main_width),
        };
        let secondary_x = match side {
            PaneSide::Left => i64::from(area.x()) + i64::from(area.width() - secondary_width),
            PaneSide::Right => i64::from(area.x()),
        };
        let main_frame = make_frame(main_x, i64::from(area.y()), main_width, main_height)?;
        let secondary_frame = if has_secondary {
            Some(make_frame(
                secondary_x,
                i64::from(area.y()),
                secondary_width,
                secondary_height,
            )?)
        } else {
            None
        };
        (main_frame, secondary_frame)
    } else {
        let (mut main_height, mut secondary_height) =
            main_split(area.height(), options.main_pane_ratio, has_secondary)?;
        if has_secondary {
            let mut heights = [main_height, secondary_height];
            let row_floors = [
                column_floor(height_floors, 0..main),
                column_floor(height_floors, main..count),
            ];
            let row_ceilings = [
                column_ceiling(height_ceilings, 0..main),
                column_ceiling(height_ceilings, main..count),
            ];
            apply_floors(&mut heights, &row_floors).map_err(|error| {
                group_error(
                    error,
                    super::SizeAxis::Height,
                    0..count,
                    &row_floors,
                    area.height(),
                )
            })?;
            apply_ceilings(&mut heights, &row_floors, &row_ceilings)?;
            main_height = heights[0];
            secondary_height = heights[1];
        } else {
            main_height = bounded_shared_span(
                main_height,
                column_floor(height_floors, 0..main),
                column_ceiling(height_ceilings, 0..main),
            )?;
        }
        let main_width = bounded_shared_span(
            area.width(),
            column_floor(floors, 0..main),
            column_ceiling(ceilings, 0..main),
        )?;
        let secondary_width = if has_secondary {
            bounded_shared_span(
                area.width(),
                column_floor(floors, main..count),
                column_ceiling(ceilings, main..count),
            )?
        } else {
            0
        };
        let main_frame = make_frame(
            i64::from(area.x()),
            i64::from(area.y()),
            main_width,
            main_height,
        )?;
        let secondary_frame = if has_secondary {
            let y = i64::from(area.y()) + i64::from(area.height() - secondary_height);
            Some(make_frame(
                i64::from(area.x()),
                y,
                secondary_width,
                secondary_height,
            )?)
        } else {
            None
        };
        (main_frame, secondary_frame)
    };

    let (main_frame, secondary_frame) = frames;
    (0..count)
        .map(|index| {
            if index < main {
                Ok(main_frame)
            } else {
                secondary_frame.ok_or(LayoutError::DegenerateGeometry)
            }
        })
        .collect()
}

fn bounded_shared_span(length: u32, floor: u32, ceiling: u32) -> Result<u32, LayoutError> {
    if floor > length {
        return Err(LayoutError::FloorsExceedArea);
    }
    Ok(if ceiling > 0 && ceiling >= floor {
        length.min(ceiling).max(floor)
    } else {
        length
    })
}
