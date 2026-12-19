// SPDX-License-Identifier: GPL-3.0-or-later
//! The `centered` layout: a lone window centered within a share of the area
//! width, two or more windows as `middle-wide`.

use super::LayoutError;
use super::compute::SplitInput;
use super::split::{make_frame, window_floor};
use super::three_column::{MainColumn, three_column};
use crate::geometry::Rect;

/// A lone window gets `centered_max_percent` of the area width, centered at
/// full height; its width floor wins over that maximum, within the area. Two
/// or more windows get exactly the `middle-wide` frames.
pub(super) fn centered(input: SplitInput<'_>) -> Result<Vec<Rect>, LayoutError> {
    let SplitInput {
        area,
        count,
        floor_columns: floors,
        width_limits,
        ..
    } = input;
    if count != 1 {
        return three_column(input, MainColumn::Middle);
    }
    let maximum = u64::from(area.width()) * u64::from(width_limits.centered_max_percent) / 100;
    let width = u32::try_from(maximum)
        .unwrap_or(u32::MAX)
        .max(window_floor(floors, 0))
        .min(area.width());
    let x = i64::from(area.x()) + i64::from((area.width() - width) / 2);
    Ok(vec![make_frame(
        x,
        i64::from(area.y()),
        width,
        area.height(),
    )?])
}
