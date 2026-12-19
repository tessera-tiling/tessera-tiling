// SPDX-License-Identifier: GPL-3.0-or-later
//! Colors and drawing constants of a layout preview, and the rectangle it draws.

use crate::toolkit::drawn::DrawnValues;

/// Space between two adjacent windows, in logical units.
pub(crate) const WINDOW_GAP: f64 = 2.0;
/// Least distance, in logical pixels of the drawn thumbnail, between two tiles and between a
/// tile and the thumbnail edge: a gap in scene units shrinks with the picture, this one does not.
pub(crate) const TILE_GAP_FLOOR_PX: f64 = 2.0;
/// Corner radius of a window, in logical units.
pub(crate) const WINDOW_RADIUS: f64 = 2.5;
/// Stroke width of a window, in logical units.
pub(crate) const WINDOW_STROKE: f64 = 0.75;

/// An sRGB color.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviewColor(pub u8, pub u8, pub u8);

impl PreviewColor {
    /// The color as a `#rrggbb` string.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// The color as red, green, and blue components between 0 and 1.
    pub fn unit(self) -> (f64, f64, f64) {
        (
            f64::from(self.0) / 255.0,
            f64::from(self.1) / 255.0,
            f64::from(self.2) / 255.0,
        )
    }
}

/// Share of the accent in the fill of a window that is not the accent one.
const WINDOW_TINT: f64 = 0.2;

fn contrast(first: PreviewColor, second: PreviewColor) -> f64 {
    let rgb = |color: PreviewColor| {
        let (red, green, blue) = color.unit();
        [red * 255.0, green * 255.0, blue * 255.0]
    };
    crate::wcag::contrast_ratio(rgb(first), rgb(second))
}

/// How one kind of window is painted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowColors {
    /// Body of the window.
    pub fill: PreviewColor,
    /// Outline of the window.
    pub stroke: PreviewColor,
    /// Title bar dots.
    pub dots: PreviewColor,
}

/// The colors of a preview in one theme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviewPalette {
    /// Screen behind the windows.
    pub canvas: PreviewColor,
    /// The ink of the theme: the screen is this color at `picture.canvas_ink` opacity.
    pub ink: PreviewColor,
    /// Outline of the screen.
    pub canvas_stroke: PreviewColor,
    /// A window that holds no special place in the layout.
    pub window: WindowColors,
    /// The window the layout puts first: the main pane, or the focused window.
    pub accent: WindowColors,
}

impl PreviewPalette {
    /// The palette with `accent`, the accent colour of the system theme, in place of the brand
    /// teal: it outlines every window and fills the one the layout puts first, the others
    /// take a tint of it; the dots on it take the readable one of ink and canvas.
    #[must_use]
    pub fn with_accent(mut self, accent: PreviewColor) -> Self {
        let tint = |from: u8, to: u8| {
            (f64::from(from) + (f64::from(to) - f64::from(from)) * WINDOW_TINT).round() as u8
        };
        let canvas = self.canvas;
        self.window = WindowColors {
            fill: PreviewColor(
                tint(canvas.0, accent.0),
                tint(canvas.1, accent.1),
                tint(canvas.2, accent.2),
            ),
            stroke: accent,
            dots: accent,
        };
        let readable = if contrast(self.ink, accent) >= contrast(canvas, accent) {
            self.ink
        } else {
            canvas
        };
        self.accent = WindowColors {
            fill: accent,
            stroke: accent,
            dots: readable,
        };
        self
    }
}

/// A rectangle as drawn, in logical units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PreviewRect {
    /// Whether the rectangle has room for the title bar `values` draws.
    pub fn fits_title_bar(self, values: &DrawnValues) -> bool {
        self.fits_title_bar_at_scale(values, 1.0)
    }

    pub(super) fn fits_title_bar_at_scale(self, values: &DrawnValues, scale: f64) -> bool {
        self.width >= values.picture.title_min_width * scale
            && self.height
                >= (values.preview.title_bar.line_y + values.picture.title_clearance) * scale
    }

    /// The same rectangle scaled around its center.
    pub(super) fn scaled(self, factor: f64) -> Self {
        let width = self.width * factor;
        let height = self.height * factor;
        Self {
            x: self.x + (self.width - width) / 2.0,
            y: self.y + (self.height - height) / 2.0,
            width,
            height,
        }
    }

    /// The point at `progress` between this rectangle and `target`.
    pub(super) fn lerp(self, target: Self, progress: f64) -> Self {
        let mix = |from: f64, to: f64| from + (to - from) * progress;
        Self {
            x: mix(self.x, target.x),
            y: mix(self.y, target.y),
            width: mix(self.width, target.width),
            height: mix(self.height, target.height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolkit::drawn::{PALETTE_DARK, PALETTE_LIGHT};

    #[test]
    fn windows_stand_out_from_the_canvas_in_both_themes() {
        for palette in [PALETTE_DARK, PALETTE_LIGHT] {
            for colors in [palette.window, palette.accent] {
                let outline = contrast(colors.stroke, palette.canvas);
                assert!(outline >= 3.0, "outline contrast {outline:.2}");
            }
            let accent = contrast(palette.accent.fill, palette.canvas);
            assert!(accent >= 3.0, "accent contrast {accent:.2}");
        }
    }

    #[test]
    fn the_accent_is_distinct_from_the_other_windows() {
        for palette in [PALETTE_DARK, PALETTE_LIGHT] {
            let difference = contrast(palette.accent.fill, palette.window.fill);
            assert!(difference >= 2.5, "accent against window {difference:.2}");
        }
    }

    #[test]
    fn the_theme_accent_replaces_the_teal_in_both_schemes() {
        for palette in [PALETTE_DARK, PALETTE_LIGHT] {
            let teal = palette.accent.fill;
            let accent = PreviewColor(teal.2, teal.0, teal.1);
            let themed = palette.with_accent(accent);
            for colors in [themed.window, themed.accent] {
                assert_eq!(colors.stroke, accent);
            }
            assert_eq!(themed.accent.fill, accent);
            assert_ne!(themed.window.fill, palette.window.fill);
            let dots = contrast(themed.accent.dots, accent);
            assert!(dots >= 3.0, "dots on the accent {dots:.2}");
            assert_eq!((themed.canvas, themed.ink), (palette.canvas, palette.ink));
        }
    }
}
