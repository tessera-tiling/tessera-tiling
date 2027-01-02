// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus ring of a list row is whole and belongs to the keyboard: after a key its four sides
//! are drawn inside the row in the accent of the person, after a click none is. The provider
//! gives the input and the painted pixels ([`RowRing`]); when, where and in which colour the ring
//! stands is the core's.

use crate::toolkit::focus_ring::{Ringed, WIDTH, color};

/// The accent the person chose: not the colour of any system, so a ring in the system's own
/// colour fails.
pub const RING_ACCENT: [u8; 3] = [0xc2, 0x41, 0x0c];

/// How far a painted channel may stand from the colour of the core.
const TOLERANCE: u8 = 6;

/// A window with one list of at least two rows, painted with [`RING_ACCENT`].
pub trait RowRing {
    /// Paints the window in the dark or the light scheme.
    fn show(&mut self, dark: bool);
    /// How many rows the list has.
    fn rows(&self) -> usize;
    /// Clicks row `row`, so that it has the keyboard.
    fn click(&mut self, row: usize);
    /// Gives row `row` the keyboard with a key.
    fn key(&mut self, row: usize);
    /// The width and height of row `row` in points.
    fn size(&self, row: usize) -> (f64, f64);
    /// The painted colour `x` and `y` points from the upper left corner of row `row`.
    fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3];
}

/// Whether the top, right, bottom and left side of the ring are drawn, each read at a quarter,
/// the middle and three quarters of its length.
fn sides(host: &impl RowRing, row: usize, dark: bool) -> [bool; 4] {
    let wanted = color(dark);
    let (width, height) = host.size(row);
    let inside = WIDTH / 2.0 - Ringed::ListRow.outset();
    let drawn = |x: f64, y: f64| {
        host.pixel(row, x, y)
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| found.abs_diff(wanted) <= TOLERANCE)
    };
    let along = [0.25, 0.5, 0.75];
    [
        along.iter().all(|at| drawn(at * width, inside)),
        along.iter().all(|at| drawn(width - inside, at * height)),
        along.iter().all(|at| drawn(at * width, height - inside)),
        along.iter().all(|at| drawn(inside, at * height)),
    ]
}

/// Checks the first and the last row in both schemes, after a click and after a key.
pub fn assert_row_ring_conforms(host: &mut impl RowRing) {
    crate::plugin::notify_accent(Some(RING_ACCENT));
    for dark in [false, true] {
        host.show(dark);
        let last = host.rows().checked_sub(1).expect("the list has rows");
        assert!(last > 0, "the list has a first and a last row");
        for row in [0, last] {
            for by_key in [false, true] {
                if by_key {
                    host.key(row);
                } else {
                    host.click(row);
                }
                crate::assert_eq!(
                    sides(host, row, dark),
                    [Ringed::ListRow.shows(by_key); 4],
                    "row {row}, dark {dark}, by key {by_key}: top, right, bottom, left"
                );
            }
        }
    }
}
