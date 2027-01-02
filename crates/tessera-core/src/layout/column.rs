// SPDX-License-Identifier: GPL-3.0-or-later
//! The `column` layout: every window owns a vertical strip of the screen, with main windows on the left.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::*;
use super::weights::{divide_weighted, weight_at};
use crate::geometry::Rect;

pub(super) fn column(input: SplitInput<'_>, weights: &[u16]) -> Result<Vec<Rect>, LayoutError> {
    let SplitInput {
        area,
        count,
        options,
        floor_columns: floors,
        ceiling_columns: ceilings,
        ..
    } = input;
    let (main, secondary) = pane_counts(count, options);

    let (main_width, secondary_width) =
        main_split(area.width(), options.main_pane_ratio, secondary > 0)?;

    // Every window of this layout owns a sub-column: the main windows share
    // the main span, the secondary ones the rest, each by its weight, and the
    // floors reach all of them, across both groups.
    let weights: Vec<u16> = (0..count).map(|slot| weight_at(weights, slot)).collect();
    let mut columns = divide_weighted(area.x(), main_width, &weights[..main])?;
    if secondary > 0 {
        let secondary_start = shifted(area.x(), &[main_width])?;
        columns.extend(divide_weighted(
            secondary_start,
            secondary_width,
            &weights[main..],
        )?);
    }
    restack(
        &mut columns,
        Strip {
            axis: Some(super::SizeAxis::Width),
            start: area.x(),
            length: area.width(),
            floors,
            ceilings,
            range: 0..count,
        },
        false,
    )?;

    columns
        .into_iter()
        .map(|(x, width)| make_frame(i64::from(x), i64::from(area.y()), width, area.height()))
        .collect()
}
