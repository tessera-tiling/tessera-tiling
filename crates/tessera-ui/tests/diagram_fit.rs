// SPDX-License-Identifier: GPL-3.0-or-later
//! How a row diagram sits in the rectangle a provider gives it: scaled to fit, centred.

use tessera_ui::preferences::diagram::DiagramFit;
use tessera_ui::toolkit::drawn::DrawnValues;

const DIAGRAM_WIDTH: i16 = DrawnValues::DEFAULT.diagram.width;
const DIAGRAM_HEIGHT: i16 = DrawnValues::DEFAULT.diagram.height;

#[test]
fn the_grid_fits_and_is_centred_in_a_wider_rectangle() {
    let fit = DiagramFit::of(288.0, 96.0);
    assert_eq!(fit.scale, 2.0);
    assert_eq!(fit.left, (288.0 - 2.0 * f64::from(DIAGRAM_WIDTH)) / 2.0);
    assert_eq!(fit.top, 0.0);
    assert_eq!(fit.point(0, 0), (fit.left, 0.0));
    assert_eq!(
        fit.point(DIAGRAM_WIDTH, DIAGRAM_HEIGHT),
        (fit.left + 2.0 * f64::from(DIAGRAM_WIDTH), 96.0)
    );
    assert_eq!(fit.length(DrawnValues::DEFAULT.diagram.stroke), 3.2);
}

#[test]
fn the_grid_fits_and_is_centred_in_a_taller_rectangle() {
    let fit = DiagramFit::of(72.0, 96.0);
    assert_eq!(fit.scale, 1.0);
    assert_eq!((fit.left, fit.top), (0.0, 24.0));
}
