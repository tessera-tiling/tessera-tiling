// SPDX-License-Identifier: GPL-3.0-or-later
//! The `tall` layout: main pane on the left, secondary panes stacked on the right.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use crate::geometry::Rect;

pub(super) fn tall(input: SplitInput<'_>) -> Result<Vec<Rect>, LayoutError> {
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

    let (main_width, secondary_width) =
        main_split(area.width(), options.main_pane_ratio, secondary > 0)?;

    // The layout has two columns: the main one and the secondary one. Each
    // column keeps the widest minimum and the tightest maximum of the windows
    // it holds.
    let mut widths = [main_width, secondary_width];
    let column_floors = two_column_floors(floors, main, count);
    let column_ceilings = two_column_ceilings(ceilings, main, count);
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
    let (main_width, secondary_width) = (widths[0], widths[1]);

    // Each column stacks its windows, and every row keeps the height floor of
    // the window it holds.
    let main_rows = divide_with_floors(
        Strip {
            axis: Some(super::SizeAxis::Height),
            start: area.y(),
            length: area.height(),
            floors: height_floors,
            ceilings: height_ceilings,
            range: 0..main,
        },
        main,
    )?;
    let secondary_rows = if secondary > 0 {
        divide_with_floors(
            Strip {
                axis: Some(super::SizeAxis::Height),
                start: area.y(),
                length: area.height(),
                floors: height_floors,
                ceilings: height_ceilings,
                range: main..count,
            },
            secondary,
        )?
    } else {
        Vec::new()
    };

    let mut frames = Vec::with_capacity(count);
    for (y, height) in main_rows {
        frames.push(make_frame(
            i64::from(area.x()),
            i64::from(y),
            main_width,
            height,
        )?);
    }
    for (y, height) in secondary_rows {
        frames.push(make_frame(
            i64::from(area.x()) + i64::from(main_width),
            i64::from(y),
            secondary_width,
            height,
        )?);
    }
    Ok(frames)
}
