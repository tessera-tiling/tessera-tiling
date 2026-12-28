// SPDX-License-Identifier: GPL-3.0-or-later
//! The three-column layout: a main column with two columns sharing the rest.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use crate::geometry::Rect;

/// Three-column layout: main pane, a two-way split of the leftover span, and
/// three independently split pane heights.
///
/// The two non-main columns partition the leftover span instead of sharing one
/// rounded quotient.  gives both
/// non-main columns the same width, `round((screenWidth - mainWindowWidth) / 2)`,
/// and positions them with cumulative origins. With an odd
/// leftover that geometry adds up to one pixel more than the area, so the
/// rightmost column ends outside the work area. Tessera keeps the leftover
/// split with cumulative boundaries (`divide`), so an odd leftover pixel lands
/// on the first non-main column and the three columns cover the area exactly.
pub(super) fn three_column(
    input: SplitInput<'_>,
    main_column: MainColumn,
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
    // The tertiary pane is computed first (non_main >> 1), so one spare window
    // fills the secondary pane and leaves the tertiary column empty.
    let tertiary = non_main >> 1;
    let secondary = non_main - tertiary;

    let main_width = main_split(area.width(), options.main_pane_ratio, secondary > 0)?.0;

    // The two non-main columns partition the leftover span left to right.
    let (first_width, second_width) = if secondary > 0 {
        let split = divide(0, area.width() - main_width, 2)?;
        (split[0].1, split[1].1)
    } else {
        (0, 0)
    };

    // Widths are assigned per column position; origins accumulate left to
    // right so the main column can sit in any of the three columns.
    let mut widths = match main_column {
        MainColumn::Left => [main_width, first_width, second_width],
        MainColumn::Middle => [first_width, main_width, second_width],
        MainColumn::Right => [first_width, second_width, main_width],
    };

    // The window groups are billed main, secondary and tertiary, and each one
    // owns a column position. A window that refuses to shrink keeps its whole
    // column, and the columns with slack give the space up.
    let (main_index, secondary_index, tertiary_index) = match main_column {
        MainColumn::Left => (0, 1, 2),
        MainColumn::Middle => (1, 0, 2),
        MainColumn::Right => (2, 0, 1),
    };
    let mut column_floors = [0_u32; 3];
    column_floors[main_index] = column_floor(floors, 0..main);
    column_floors[secondary_index] = column_floor(floors, main..main + secondary);
    column_floors[tertiary_index] = column_floor(floors, main + secondary..count);
    let mut column_ceilings = [0_u32; 3];
    column_ceilings[main_index] = column_ceiling(ceilings, 0..main);
    column_ceilings[secondary_index] = column_ceiling(ceilings, main..main + secondary);
    column_ceilings[tertiary_index] = column_ceiling(ceilings, main + secondary..count);
    apply_floors(&mut widths, &column_floors).map_err(|error| {
        group_error(
            error,
            super::SizeAxis::Width,
            0..count,
            &column_floors,
            area.width(),
        )
    })?;
    // A column that holds no window is not a neighbour: it must not take the
    // surplus a ceiling frees, or a fixed-width window leaves a strip.
    if tertiary == 0 && widths[tertiary_index] > 0 {
        column_ceilings[tertiary_index] = widths[tertiary_index];
    }
    apply_ceilings(&mut widths, &column_floors, &column_ceilings)?;

    let mut columns = [(area.x(), 0_u32); 3];
    let mut origin = area.x();
    for (column, width) in columns.iter_mut().zip(widths) {
        *column = (origin, width);
        origin = shifted(origin, &[width])?;
    }

    let mut frames = Vec::with_capacity(count);
    let mut first = 0;
    for (pane_count, column_index) in [
        (main, main_index),
        (secondary, secondary_index),
        (tertiary, tertiary_index),
    ] {
        if pane_count == 0 {
            continue;
        }
        let (x, width) = columns[column_index];
        // The column stacks its windows; every row keeps its height floor.
        let rows = divide_with_floors(
            Strip {
                axis: Some(super::SizeAxis::Height),
                start: area.y(),
                length: area.height(),
                floors: height_floors,
                ceilings: height_ceilings,
                range: first..first + pane_count,
            },
            pane_count,
        )?;
        first += pane_count;
        for (y, height) in rows {
            frames.push(make_frame(i64::from(x), i64::from(y), width, height)?);
        }
    }
    Ok(frames)
}

/// Which of the three columns holds the main pane.
#[derive(Clone, Copy)]
pub(super) enum MainColumn {
    Left,
    Middle,
    Right,
}
