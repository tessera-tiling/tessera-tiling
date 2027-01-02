// SPDX-License-Identifier: GPL-3.0-or-later
//! The `widescreen-tall` and `widescreen-tall-right` layouts: main columns over the full height, secondary windows stacked on the other side.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use super::two_pane::PaneSide;
use crate::geometry::Rect;

/// Main windows become side-by-side columns over the full height; secondary
/// windows stack top-down on the opposite side.
///
/// Behavior parity with the tall-right layout:
/// - Main pane width is `round(width * ratio)`, secondary pane width is `width - main_width`.
/// - Each main window is a full-height column of width `round(main_width / main_pane_count)`.
/// - Secondary windows stack top-down with height `round(height / secondary_count)`.
/// - When `main_side` is `Left` (`widescreen-tall`), main columns are on the left and secondary column on the right.
/// - When `main_side` is `Right` (`widescreen-tall-right`), secondary column is on the left and main columns on the right.
/// - calculates each column width and row height independently with `round(...)`, which can
///   overflow or leave a gap on non-divisible dimensions (e.g. main columns overlapping secondary). Tessera uses
///   cumulative partitioning (`divide`) so columns and rows cover the area exactly with zero overlap and zero gaps.
pub(super) fn widescreen_tall(
    input: SplitInput<'_>,
    main_side: PaneSide,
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
    let (main, secondary) = pane_counts(count, options);

    let (main_width, secondary_width) =
        main_split(area.width(), options.main_pane_ratio, secondary > 0)?;

    // The main windows are columns of their own; the secondary windows share
    // one column. Each of them keeps the bounds it learned, and every column
    // with slack gives room to the ones that need it, across both groups.
    let mut columns = divide(area.x(), main_width, main)?;
    let mut column_floors = (0..main)
        .map(|index| window_floor(floors, index))
        .collect::<Vec<_>>();
    let mut column_ceilings = (0..main)
        .map(|index| window_ceiling(ceilings, index))
        .collect::<Vec<_>>();
    if secondary > 0 {
        columns.push((shifted(area.x(), &[main_width])?, secondary_width));
        column_floors.push(column_floor(floors, main..count));
        column_ceilings.push(column_ceiling(ceilings, main..count));
    }
    let span = columns.len();
    restack(
        &mut columns,
        Strip {
            axis: None,
            start: area.x(),
            length: area.width(),
            floors: &column_floors,
            ceilings: &column_ceilings,
            range: 0..span,
        },
        false,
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
    let secondary_width = if secondary > 0 {
        columns.pop().map_or(secondary_width, |(_, width)| width)
    } else {
        secondary_width
    };
    let main_widths = columns.iter().map(|(_, width)| *width).collect::<Vec<_>>();

    let main_start = match main_side {
        PaneSide::Right => shifted(area.x(), &[secondary_width])?,
        PaneSide::Left => area.x(),
    };

    // The secondary column starts where the main columns end, and the main
    // columns may have grown past their share, so the origin is rebuilt from
    // the widths that were actually assigned.
    let main_span: u32 = main_widths.iter().copied().sum();

    let mut frames = Vec::with_capacity(count);
    let mut main_origin = main_start;
    for width in main_widths {
        frames.push(make_frame(
            i64::from(main_origin),
            i64::from(area.y()),
            width,
            area.height(),
        )?);
        main_origin = shifted(main_origin, &[width])?;
    }
    if secondary > 0 {
        // Both variants stack the secondary windows top-down, each one
        // keeping its height floor.
        let secondary_x = match main_side {
            PaneSide::Right => area.x(),
            PaneSide::Left => shifted(area.x(), &[main_span])?,
        };
        for (y, height) in divide_with_floors(
            Strip {
                axis: Some(super::SizeAxis::Height),
                start: area.y(),
                length: area.height(),
                floors: height_floors,
                ceilings: height_ceilings,
                range: main..count,
            },
            secondary,
        )? {
            frames.push(make_frame(
                i64::from(secondary_x),
                i64::from(y),
                secondary_width,
                height,
            )?);
        }
    }
    Ok(frames)
}
