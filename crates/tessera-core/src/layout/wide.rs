// SPDX-License-Identifier: GPL-3.0-or-later
//! The `wide` layout: a row of main panes on top and a row of secondary panes beneath.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use crate::geometry::Rect;

pub(super) fn wide(input: SplitInput<'_>) -> Result<Vec<Rect>, LayoutError> {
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
    let (main, secondary) = pane_counts(count, options);

    let (main_height, secondary_height) =
        main_split(area.height(), options.main_pane_ratio, secondary > 0)?;

    // The layout has two rows: the main one and the secondary one. Each row
    // keeps the tallest minimum of the windows it holds and the tightest
    // maximum of the ones that refuse to grow.
    let mut heights = [main_height, secondary_height];
    let row_floors = two_column_floors(height_floors, main, count);
    let row_ceilings = two_column_ceilings(height_ceilings, main, count);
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
    let (main_height, secondary_height) = (heights[0], heights[1]);

    // Every window of this layout owns a sub-column, so each row divides its
    // width with the floors and ceilings of its own windows.
    let main_columns = divide_with_floors(
        Strip {
            axis: Some(super::SizeAxis::Width),
            start: area.x(),
            length: area.width(),
            floors,
            ceilings,
            range: 0..main,
        },
        main,
    )?;
    let secondary_columns = if secondary > 0 {
        divide_with_floors(
            Strip {
                axis: Some(super::SizeAxis::Width),
                start: area.x(),
                length: area.width(),
                floors,
                ceilings,
                range: main..count,
            },
            secondary,
        )?
    } else {
        Vec::new()
    };

    let mut frames = Vec::with_capacity(count);
    for (x, width) in main_columns {
        frames.push(make_frame(
            i64::from(x),
            i64::from(area.y()),
            width,
            main_height,
        )?);
    }
    for (x, width) in secondary_columns {
        frames.push(make_frame(
            i64::from(x),
            i64::from(area.y()) + i64::from(main_height),
            width,
            secondary_height,
        )?);
    }
    Ok(frames)
}
