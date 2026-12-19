// SPDX-License-Identifier: GPL-3.0-or-later
//! CoreGraphics / AppKit implementation of [`VectorPainter`] for `drawRect:` contexts.

use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::paint::{PointF, RectF, Rgba, VectorPainter};

/// CoreGraphics / AppKit implementation of [`VectorPainter`] for `drawRect:` contexts.
#[derive(Debug, Default)]
pub struct AppKitVectorPainter {
    save_depth: usize,
}

impl AppKitVectorPainter {
    /// Creates a painter targeting the current AppKit `NSGraphicsContext`.
    #[must_use]
    pub const fn new() -> Self {
        Self { save_depth: 0 }
    }

    /// Current nested graphics-state save depth.
    #[cfg(test)]
    #[must_use]
    pub const fn save_depth(&self) -> usize {
        self.save_depth
    }
}

#[cfg(target_os = "macos")]
fn ns_color(color: Rgba) -> objc2::rc::Retained<objc2_app_kit::NSColor> {
    objc2_app_kit::NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from(color.red) / 255.0,
        f64::from(color.green) / 255.0,
        f64::from(color.blue) / 255.0,
        color.alpha.clamp(0.0, 1.0),
    )
}

#[cfg(target_os = "macos")]
fn ns_rect_from(rect: RectF) -> objc2_core_foundation::CGRect {
    objc2_core_foundation::CGRect::new(
        objc2_core_foundation::CGPoint::new(rect.x, rect.y),
        objc2_core_foundation::CGSize::new(rect.width.max(0.0), rect.height.max(0.0)),
    )
}

impl VectorPainter for AppKitVectorPainter {
    fn save(&mut self) {
        self.save_depth += 1;
        #[cfg(target_os = "macos")]
        {
            if let Some(ctx) = objc2_app_kit::NSGraphicsContext::currentContext() {
                ctx.saveGraphicsState();
            }
        }
    }

    fn restore(&mut self) {
        self.save_depth = self.save_depth.saturating_sub(1);
        #[cfg(target_os = "macos")]
        {
            if let Some(ctx) = objc2_app_kit::NSGraphicsContext::currentContext() {
                ctx.restoreGraphicsState();
            }
        }
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        #[cfg(target_os = "macos")]
        {
            if objc2_app_kit::NSGraphicsContext::currentContext().is_some() {
                let transform = objc2_foundation::NSAffineTransform::transform();
                transform.translateXBy_yBy(dx, dy);
                // SAFETY: `concat` is an NSAffineTransform method taking no arguments and returning void.
                let _: () = unsafe { objc2::msg_send![&*transform, concat] };
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (dx, dy);
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        #[cfg(target_os = "macos")]
        {
            if objc2_app_kit::NSGraphicsContext::currentContext().is_some() {
                let transform = objc2_foundation::NSAffineTransform::transform();
                transform.scaleXBy_yBy(sx, sy);
                // SAFETY: `concat` is an NSAffineTransform method taking no arguments and returning void.
                let _: () = unsafe { objc2::msg_send![&*transform, concat] };
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (sx, sy);
    }

    fn fill_rounded_rect(&mut self, rect: RectF, radius: f64, color: Rgba) {
        #[cfg(target_os = "macos")]
        {
            if objc2_app_kit::NSGraphicsContext::currentContext().is_some() {
                let r = ns_rect_from(rect);
                let rad = radius
                    .min(r.size.width / 2.0)
                    .min(r.size.height / 2.0)
                    .max(0.0);
                ns_color(color).setFill();
                objc2_app_kit::NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, rad, rad)
                    .fill();
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (rect, radius, color);
    }

    fn fill_rounded_rect_gradient(&mut self, rect: RectF, radius: f64, start: Rgba, end: Rgba) {
        #[cfg(target_os = "macos")]
        {
            if objc2_app_kit::NSGraphicsContext::currentContext().is_some() {
                let r = ns_rect_from(rect);
                let rad = radius
                    .min(r.size.width / 2.0)
                    .min(r.size.height / 2.0)
                    .max(0.0);
                let path = objc2_app_kit::NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                    r, rad, rad,
                );
                let c0 = ns_color(start);
                let c1 = ns_color(end);
                use objc2::AnyThread;
                if let Some(gradient) = objc2_app_kit::NSGradient::initWithStartingColor_endingColor(
                    objc2_app_kit::NSGradient::alloc(),
                    &c0,
                    &c1,
                ) {
                    gradient.drawInBezierPath_angle(&path, 315.0);
                } else {
                    c1.setFill();
                    path.fill();
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (rect, radius, start, end);
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    ) {
        if width <= 0.0 {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            if objc2_app_kit::NSGraphicsContext::currentContext().is_some() {
                let r = ns_rect_from(rect);
                let rad = radius
                    .min(r.size.width / 2.0)
                    .min(r.size.height / 2.0)
                    .max(0.0);
                let path = objc2_app_kit::NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                    r, rad, rad,
                );
                path.setLineWidth(width.max(0.0));
                if let Some((on, off)) = dash {
                    let pattern = [on, off];
                    // SAFETY: pattern outlives the call and holds the 2 elements the count states.
                    unsafe {
                        path.setLineDash_count_phase(pattern.as_ptr(), 2, 0.0);
                    }
                }
                ns_color(color).setStroke();
                path.stroke();
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (rect, radius, color, width, dash);
    }

    fn stroke_polyline(&mut self, points: &[PointF], color: Rgba, width: f64, round_caps: bool) {
        #[cfg(target_os = "macos")]
        {
            if points.len() >= 2 && objc2_app_kit::NSGraphicsContext::currentContext().is_some() {
                let path = objc2_app_kit::NSBezierPath::bezierPath();
                path.setLineWidth(width.max(0.0));
                if round_caps {
                    path.setLineCapStyle(objc2_app_kit::NSLineCapStyle::Round);
                    path.setLineJoinStyle(objc2_app_kit::NSLineJoinStyle::Round);
                }
                path.moveToPoint(objc2_core_foundation::CGPoint::new(
                    points[0].x,
                    points[0].y,
                ));
                for p in &points[1..] {
                    path.lineToPoint(objc2_core_foundation::CGPoint::new(p.x, p.y));
                }
                ns_color(color).setStroke();
                path.stroke();
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (points, color, width, round_caps);
    }

    fn fill_polygon(&mut self, points: &[PointF], color: Rgba) {
        #[cfg(target_os = "macos")]
        {
            if points.len() >= 3 && objc2_app_kit::NSGraphicsContext::currentContext().is_some() {
                let path = objc2_app_kit::NSBezierPath::bezierPath();
                path.moveToPoint(objc2_core_foundation::CGPoint::new(
                    points[0].x,
                    points[0].y,
                ));
                for p in &points[1..] {
                    path.lineToPoint(objc2_core_foundation::CGPoint::new(p.x, p.y));
                }
                path.closePath();
                ns_color(color).setFill();
                path.fill();
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (points, color);
    }

    fn draw_centered_text(
        &mut self,
        rect: RectF,
        text: &str,
        size: f64,
        weight: Weight,
        color: Rgba,
    ) {
        #[cfg(target_os = "macos")]
        {
            use objc2::runtime::AnyObject;
            use objc2_app_kit::{
                NSFontAttributeName, NSForegroundColorAttributeName, NSStringDrawing,
            };
            use objc2_foundation::{NSDictionary, NSString};

            if text.is_empty() || objc2_app_kit::NSGraphicsContext::currentContext().is_none() {
                return;
            }
            let font = crate::preferences::widgets::weighted_font(size, weight.css().into());
            let ink = ns_color(color);
            // SAFETY: attribute keys are AppKit constants and values are live objects of the types AppKit expects.
            let attrs = unsafe {
                NSDictionary::<NSString, AnyObject>::from_slices(
                    &[NSFontAttributeName, NSForegroundColorAttributeName],
                    &[
                        AsRef::<AnyObject>::as_ref(&*font),
                        AsRef::<AnyObject>::as_ref(&*ink),
                    ],
                )
            };
            let s = NSString::from_str(text);
            // SAFETY: live NSString and attribute dictionary; AppKit drawing on the main thread inside a draw pass.
            unsafe {
                let extent = s.sizeWithAttributes(Some(&attrs));
                let cx = rect.x + rect.width / 2.0 - extent.width / 2.0;
                let cy = rect.y + rect.height / 2.0 - extent.height / 2.0;
                s.drawAtPoint_withAttributes(
                    objc2_core_foundation::CGPoint::new(cx, cy),
                    Some(&attrs),
                );
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (rect, text, size, weight, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_painter_tracks_save_restore_depth() {
        let mut painter = AppKitVectorPainter::new();
        assert_eq!(painter.save_depth(), 0);
        painter.save();
        painter.translate(10.0, 20.0);
        painter.scale(2.0, 2.0);
        assert_eq!(painter.save_depth(), 1);
        painter.restore();
        assert_eq!(painter.save_depth(), 0);
    }
}
