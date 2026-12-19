// SPDX-License-Identifier: GPL-3.0-or-later
//! The `adaptive-columns` layout: as many columns as the output width holds
//! at the configured minimum column width in millimetres.

use super::compute::SplitInput;
use super::grid::columns_of_rows;
use super::{ADAPTIVE_MAX_COLUMNS, LayoutError};
use crate::geometry::Rect;

/// `width / adaptive_min_column_mm` columns, between one and
/// [`ADAPTIVE_MAX_COLUMNS`] and never more than the windows. Windows fill the
/// columns left to right; when the count does not divide, the earlier
/// columns take one extra row. The width may be measured or estimated.
pub(super) fn adaptive_columns(input: SplitInput<'_>) -> Result<Vec<Rect>, LayoutError> {
    let SplitInput {
        count,
        width,
        width_limits,
        ..
    } = input;
    let fit = width.mm() / width_limits.adaptive_min_column_mm.max(1);
    let columns = usize::try_from(fit)
        .unwrap_or(usize::MAX)
        .clamp(1, ADAPTIVE_MAX_COLUMNS)
        .min(count);
    let sizes: Vec<usize> = (0..columns)
        .map(|column| count / columns + usize::from(column < count % columns))
        .collect();
    columns_of_rows(input, &sizes, &[])
}
