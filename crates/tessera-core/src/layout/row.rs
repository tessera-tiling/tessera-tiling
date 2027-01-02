// SPDX-License-Identifier: GPL-3.0-or-later
//! The `row` layout: main windows stacked on top, secondary windows stacked below.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use super::weights::{divide_weighted, weight_at};
use crate::geometry::Rect;

pub(super) fn row(input: SplitInput<'_>, weights: &[u16]) -> Result<Vec<Rect>, LayoutError> {
    let SplitInput {
        area,
        count,
        options,
        floor_rows: height_floors,
        ceiling_rows: height_ceilings,
        ..
    } = input;
    let (main, secondary) = pane_counts(count, options);

    let (main_height, secondary_height) = if secondary > 0 {
        validate_ratio(options.main_pane_ratio)?;
        //  floors the main pane height
        // instead of rounding it away from zero.
        ratio_span_floor(area.height(), options.main_pane_ratio)?
    } else {
        (area.height(), 0)
    };

    let weights: Vec<u16> = (0..count).map(|slot| weight_at(weights, slot)).collect();
    let mut rows = divide_weighted(area.y(), main_height, &weights[..main])?;
    if secondary > 0 {
        let secondary_start = shifted(area.y(), &[main_height])?;
        rows.extend(divide_weighted(
            secondary_start,
            secondary_height,
            &weights[main..],
        )?);
    }
    // Every window owns a row of the one stack, so the floors are applied to
    // all the rows and the two groups are rebuilt from the new heights, as
    // `column` does with its widths.
    restack(
        &mut rows,
        Strip {
            axis: Some(super::SizeAxis::Height),
            start: area.y(),
            length: area.height(),
            floors: height_floors,
            ceilings: height_ceilings,
            range: 0..count,
        },
        false,
    )?;

    rows.into_iter()
        .map(|(y, height)| make_frame(i64::from(area.x()), i64::from(y), area.width(), height))
        .collect()
}
