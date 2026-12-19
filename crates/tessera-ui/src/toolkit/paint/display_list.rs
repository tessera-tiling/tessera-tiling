// SPDX-License-Identifier: GPL-3.0-or-later
//! DrawOp and the display-list painter.

use super::*;

/// Recorded 2D vector drawing operation emitted by [`DisplayListPainter`].
#[derive(Clone, Debug, PartialEq)]
pub enum DrawOp {
    Save,
    Restore,
    Translate {
        dx: f64,
        dy: f64,
    },
    Scale {
        sx: f64,
        sy: f64,
    },
    FillRoundedRect {
        rect: RectF,
        radius: f64,
        color: Rgba,
    },
    FillRoundedRectGradient {
        rect: RectF,
        radius: f64,
        start: Rgba,
        end: Rgba,
    },
    StrokeRoundedRect {
        rect: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    },
    StrokePolyline {
        points: Vec<PointF>,
        color: Rgba,
        width: f64,
        round_caps: bool,
    },
    FillPolygon {
        points: Vec<PointF>,
        color: Rgba,
    },
    DrawCenteredText {
        rect: RectF,
        text: String,
        size: f64,
        weight: Weight,
        color: Rgba,
    },
}

/// Shared [`VectorPainter`] that records [`DrawOp`] commands into a display list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayListPainter {
    pub(super) ops: Vec<DrawOp>,
    pub(super) save_depth: usize,
}

impl DisplayListPainter {
    /// Creates an empty display list painter.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ops: Vec::new(),
            save_depth: 0,
        }
    }

    /// Recorded operations in emission order.
    #[must_use]
    pub fn ops(&self) -> &[DrawOp] {
        &self.ops
    }

    /// Consumes the painter and returns the recorded operations.
    #[must_use]
    pub fn into_ops(self) -> Vec<DrawOp> {
        self.ops
    }

    /// Current nested `save` / `restore` depth.
    #[must_use]
    pub const fn save_depth(&self) -> usize {
        self.save_depth
    }

    /// Replays all recorded operations onto `target`.
    pub fn replay(&self, target: &mut dyn VectorPainter) {
        for op in &self.ops {
            match op {
                DrawOp::Save => target.save(),
                DrawOp::Restore => target.restore(),
                DrawOp::Translate { dx, dy } => target.translate(*dx, *dy),
                DrawOp::Scale { sx, sy } => target.scale(*sx, *sy),
                DrawOp::FillRoundedRect {
                    rect,
                    radius,
                    color,
                } => target.fill_rounded_rect(*rect, *radius, *color),
                DrawOp::FillRoundedRectGradient {
                    rect,
                    radius,
                    start,
                    end,
                } => target.fill_rounded_rect_gradient(*rect, *radius, *start, *end),
                DrawOp::StrokeRoundedRect {
                    rect,
                    radius,
                    color,
                    width,
                    dash,
                } => target.stroke_rounded_rect(*rect, *radius, *color, *width, *dash),
                DrawOp::StrokePolyline {
                    points,
                    color,
                    width,
                    round_caps,
                } => target.stroke_polyline(points, *color, *width, *round_caps),
                DrawOp::FillPolygon { points, color } => target.fill_polygon(points, *color),
                DrawOp::DrawCenteredText {
                    rect,
                    text,
                    size,
                    weight,
                    color,
                } => target.draw_centered_text(*rect, text, *size, *weight, *color),
            }
        }
    }
}

impl VectorPainter for DisplayListPainter {
    fn save(&mut self) {
        self.save_depth += 1;
        self.ops.push(DrawOp::Save);
    }

    fn restore(&mut self) {
        self.save_depth = self.save_depth.saturating_sub(1);
        self.ops.push(DrawOp::Restore);
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        self.ops.push(DrawOp::Translate { dx, dy });
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.ops.push(DrawOp::Scale { sx, sy });
    }

    fn fill_rounded_rect(&mut self, rect: RectF, radius: f64, color: Rgba) {
        self.ops.push(DrawOp::FillRoundedRect {
            rect,
            radius,
            color,
        });
    }

    fn fill_rounded_rect_gradient(&mut self, rect: RectF, radius: f64, start: Rgba, end: Rgba) {
        self.ops.push(DrawOp::FillRoundedRectGradient {
            rect,
            radius,
            start,
            end,
        });
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    ) {
        self.ops.push(DrawOp::StrokeRoundedRect {
            rect,
            radius,
            color,
            width,
            dash,
        });
    }

    fn stroke_polyline(&mut self, points: &[PointF], color: Rgba, width: f64, round_caps: bool) {
        self.ops.push(DrawOp::StrokePolyline {
            points: points.to_vec(),
            color,
            width,
            round_caps,
        });
    }

    fn fill_polygon(&mut self, points: &[PointF], color: Rgba) {
        self.ops.push(DrawOp::FillPolygon {
            points: points.to_vec(),
            color,
        });
    }

    fn draw_centered_text(
        &mut self,
        rect: RectF,
        text: &str,
        size: f64,
        weight: Weight,
        color: Rgba,
    ) {
        self.ops.push(DrawOp::DrawCenteredText {
            rect,
            text: text.to_owned(),
            size,
            weight,
            color,
        });
    }
}
