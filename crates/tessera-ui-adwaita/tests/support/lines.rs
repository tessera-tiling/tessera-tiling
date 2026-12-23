// SPDX-License-Identifier: GPL-3.0-or-later
//! The lines a list draws across its rows.

use gtk4::prelude::*;

use super::painted_pixels;

/// The rows of `rows` that draw a line across them: per row, the offsets from its top of each
/// pixel line that is one colour across the middle half of the row and not its fill: the
/// middle half stays clear of the rounded corners of a frame.
pub fn lines_across(rows: &[gtk4::Widget]) -> Vec<Vec<usize>> {
    let list = rows[0].parent().expect("the rows stand in a list");
    let bytes = painted_pixels(&list);
    // The texture is the list's border box, so it starts before the list's origin by a frame.
    let frame = list.compute_bounds(&list).expect("the list has bounds");
    let stride = frame.width() as usize * 4;
    let (inset_x, inset_y) = (-frame.x() as usize, -frame.y() as usize);
    let painted = bytes.len() / stride - inset_y;
    let pixel = |x: usize, y: usize| &bytes[(y + inset_y) * stride + (x + inset_x) * 4..][..4];
    rows.iter()
        .map(|row| {
            let bounds = row.compute_bounds(&list).expect("the row is in the list");
            let top = bounds.y() as usize;
            let height = (bounds.height() as usize).min(painted - top);
            let (left, width) = (bounds.x() as usize, bounds.width() as usize);
            let span = left + width / 4..left + width * 3 / 4;
            let mut counts = std::collections::HashMap::<&[u8], usize>::new();
            for y in top..top + height {
                for x in span.clone() {
                    *counts.entry(pixel(x, y)).or_default() += 1;
                }
            }
            let fill = counts
                .into_iter()
                .max_by_key(|(_, count)| *count)
                .map(|(colour, _)| colour)
                .expect("the row paints");
            (top..top + height)
                .filter(|&y| {
                    let first = pixel(span.start, y);
                    first != fill && span.clone().all(|x| pixel(x, y) == first)
                })
                .map(|y| y - top)
                .collect()
        })
        .collect()
}
