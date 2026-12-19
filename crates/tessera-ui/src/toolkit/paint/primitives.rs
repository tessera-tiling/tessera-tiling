// SPDX-License-Identifier: GPL-3.0-or-later
//! The painting primitives: rects, points, colors and the vector painter contract.

use super::*;

/// Axis-aligned rectangle in logical drawing coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl From<PreviewRect> for RectF {
    fn from(rect: PreviewRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

/// Two-dimensional point in logical drawing coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

/// sRGB color with opacity in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: f64,
}

impl Rgba {
    /// Converts a [`HudColor`] to [`Rgba`].
    #[must_use]
    pub fn from_hud(color: HudColor) -> Self {
        Self {
            red: color.red,
            green: color.green,
            blue: color.blue,
            alpha: f64::from(color.alpha_percent.min(100)) / 100.0,
        }
    }

    /// Converts a [`PreviewColor`] with explicit opacity in `0.0..=1.0`.
    #[must_use]
    pub fn from_preview(color: PreviewColor, alpha: f64) -> Self {
        Self {
            red: color.0,
            green: color.1,
            blue: color.2,
            alpha: alpha.clamp(0.0, 1.0),
        }
    }

    /// Returns a copy with `alpha` multiplied by `factor`.
    #[must_use]
    pub fn with_alpha_factor(self, factor: f64) -> Self {
        Self {
            alpha: (self.alpha * factor).clamp(0.0, 1.0),
            ..self
        }
    }
}

/// Toolkit-neutral 2D vector drawing backend implemented by UI providers.
pub trait VectorPainter {
    /// Saves the current transform and clipping state.
    fn save(&mut self);
    /// Restores the previously saved transform and clipping state.
    fn restore(&mut self);
    /// Translates the coordinate origin by `(dx, dy)`.
    fn translate(&mut self, dx: f64, dy: f64);
    /// Scales the coordinate system by `(sx, sy)`.
    fn scale(&mut self, sx: f64, sy: f64);
    /// Fills a rounded rectangle.
    fn fill_rounded_rect(&mut self, rect: RectF, radius: f64, color: Rgba);
    /// Fills a rounded rectangle with a linear gradient from `start` (top-left)
    /// to `end` (bottom-right).
    fn fill_rounded_rect_gradient(&mut self, rect: RectF, radius: f64, start: Rgba, end: Rgba) {
        let _ = start;
        self.fill_rounded_rect(rect, radius, end);
    }
    /// Strokes a rounded rectangle with optional `(dash, gap)` pattern.
    fn stroke_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    );
    /// Strokes an open polyline.
    fn stroke_polyline(&mut self, points: &[PointF], color: Rgba, width: f64, round_caps: bool);
    /// Fills a closed polygon.
    fn fill_polygon(&mut self, points: &[PointF], color: Rgba);
    /// Draws centered text inside `rect`.
    fn draw_centered_text(
        &mut self,
        rect: RectF,
        text: &str,
        size: f64,
        weight: Weight,
        color: Rgba,
    );
}
