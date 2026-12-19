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
            // The two panes are the only columns of this layout, so the floors
            // and ceilings of the windows in each pane become the bounds of
            // that column.
            let mut widths = [main_width, secondary_width];
            let column_floors = [
                column_floor(floors, 0..main),
                column_floor(floors, main..count),
            ];
            let column_ceilings = [
                column_ceiling(ceilings, 0..main),
                column_ceiling(ceilings, main..count),
            ];
            apply_floors(&mut widths, &column_floors)?;
            apply_ceilings(&mut widths, &column_floors, &column_ceilings)?;
            main_width = widths[0];
            secondary_width = widths[1];
        }
        let main_x = match side {
            PaneSide::Left => i64::from(area.x()),
            PaneSide::Right => i64::from(area.x()) + i64::from(secondary_width),
        };
        let secondary_x = match side {
            PaneSide::Left => i64::from(area.x()) + i64::from(main_width),
            PaneSide::Right => i64::from(area.x()),
        };
        let main_frame = make_frame(main_x, i64::from(area.y()), main_width, area.height())?;
        let secondary_frame = if has_secondary {
            Some(make_frame(
                secondary_x,
                i64::from(area.y()),
                secondary_width,
                area.height(),
            )?)
        } else {
            None
        };
        (main_frame, secondary_frame)
    } else {
        let (mut main_height, mut secondary_height) =
            main_split(area.height(), options.main_pane_ratio, has_secondary)?;
        if has_secondary {
            // The two panes are the only rows of this layout, mirrored.
            let mut heights = [main_height, secondary_height];
            let row_floors = [
                column_floor(height_floors, 0..main),
                column_floor(height_floors, main..count),
            ];
            let row_ceilings = [
                column_ceiling(height_ceilings, 0..main),
                column_ceiling(height_ceilings, main..count),
            ];
            apply_floors(&mut heights, &row_floors)?;
            apply_ceilings(&mut heights, &row_floors, &row_ceilings)?;
            main_height = heights[0];
            secondary_height = heights[1];
        }
        let main_frame = make_frame(
            i64::from(area.x()),
            i64::from(area.y()),
            area.width(),
            main_height,
        )?;
        let secondary_frame = if has_secondary {
            Some(make_frame(
                i64::from(area.x()),
                i64::from(area.y()) + i64::from(main_height),
                area.width(),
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
