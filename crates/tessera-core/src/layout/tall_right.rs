// SPDX-License-Identifier: GPL-3.0-or-later
use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use crate::geometry::Rect;

/// Tall-right layout: main pane(s) on the right, secondary panes stacked bottom-up on the left.
///
/// Behavior parity with the tall-right layout:
/// - Secondary column width is `round(width * (1.0 - ratio))` and main column width is `width - secondary_width`.
/// - Secondary column is placed on the left (`area.x`), main column on the right (`area.x + secondary_width`).
/// - Main panes stack top-down; secondary panes stack bottom-up.
/// - calculates pane heights independently with `round(height / count)`, which can overflow
///   or leave a gap on odd heights. Tessera uses cumulative partitioning (`divide_bottom_up`), placing the
///   extra pixel on the bottom window to guarantee exact coverage without gaps or overlap.
pub(super) fn tall_right(input: SplitInput<'_>) -> Result<Vec<Rect>, LayoutError> {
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

    let (main_width, secondary_width) = if secondary > 0 {
        validate_ratio(options.main_pane_ratio)?;
        let (secondary_width, main_width) =
            ratio_span(area.width(), 1.0 - options.main_pane_ratio)?;
        (main_width, secondary_width)
    } else {
        (area.width(), 0)
    };

    // Same two columns as `tall`, mirrored.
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
    // The secondary column is filled bottom-up. The brief pins the exact
    // Tessera adaptation: window j has bottom edge `start + L - round(L*j/s)`
    // and top edge `start + L - round(L*(j+1)/s)`, so the extra pixel on a
    // half-boundary lands on the *bottom* window. A height floor grows its
    // row in place and the rows with slack shrink.
    let secondary_rows = if secondary > 0 {
        divide_bottom_up_with_floors(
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

    let main_x = i64::from(area.x()) + i64::from(secondary_width);
    let mut frames = Vec::with_capacity(count);
    for (y, height) in main_rows {
        frames.push(make_frame(main_x, i64::from(y), main_width, height)?);
    }
    for (y, height) in secondary_rows {
        frames.push(make_frame(
            i64::from(area.x()),
            i64::from(y),
            secondary_width,
            height,
        )?);
    }
    Ok(frames)
}
