// SPDX-License-Identifier: GPL-3.0-or-later
//! The raster of a layout's thumbnail: the tile with the windows of the layout, drawn in the
//! preview's own frames and the brand colour. It is neutral rendering policy ("window 0 is
//! the main one"); a provider only encodes the pixels for its protocol.

use tessera_core::layout::{LayoutId, LayoutOptions};

use crate::application::RgbaIcon;
use crate::preview::arrangement_frames;
use crate::preview::tiles::MENU_THUMBNAIL_WINDOWS;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::layout::Weight;
use crate::toolkit::paint::{PointF, RectF, Rgba, VectorPainter};

/// Opacity of the tile behind the windows: the panel's own theme shows through.
const TILE_ALPHA: u8 = 0x33;

/// A thumbnail as straight-alpha RGBA rows, `width * height * 4` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// The thumbnail of `layout` at the size `drawn` gives it: [`MenuValues::thumbnail_width`]
/// pixels wide and as tall as the logical thumbnail area says, with the three windows of
/// [`arrangement_frames`] (the frames the Layouts page shows), the main one filled in the
/// accent colour and the others only a one-pixel outline of it, each one pixel short on its
/// right and bottom so neighbours stay apart. The tile is the preview canvas and the
/// dark scheme's accent serves both schemes, as the panel's theme is unknown. `None` when the
/// layout engine refuses the layout.
///
/// [`MenuValues::thumbnail_width`]: crate::toolkit::drawn::MenuValues::thumbnail_width
pub fn layout_thumbnail(layout: LayoutId, drawn: &DrawnValues) -> Option<Thumbnail> {
    let frames = arrangement_frames(layout, MENU_THUMBNAIL_WINDOWS, &LayoutOptions::default())?;
    let area = drawn.tray_thumbnail;
    let (area_width, area_height) = (area.width() as usize, area.height() as usize);
    let width = drawn.menu.thumbnail_width.round().max(1.0) as usize;
    let height = (width * area_height + area_width / 2) / area_width;
    let canvas = drawn.dark.preview.canvas;
    let tile = [canvas.0, canvas.1, canvas.2, TILE_ALPHA];
    let accent = drawn.dark.preview.accent.fill;
    let accent = [accent.0, accent.1, accent.2, 0xff];
    let stride = 4 * width;
    let mut rgba = tile.repeat(width * height);
    let span = |start: f64, length: f64, canvas: u32, side: usize| {
        let scale = side as f64 / f64::from(canvas);
        let first = ((start * scale).round() as usize).min(side - 1);
        let end = (((start + length) * scale).round() as usize).min(side);
        first..end.saturating_sub(1).max(first + 1)
    };
    for (index, frame) in frames.into_iter().enumerate() {
        let rows = span(frame.y, frame.height, area.height(), height);
        let columns = span(frame.x, frame.width, area.width(), width);
        for y in rows.clone() {
            for x in columns.clone() {
                let on_edge = y == rows.start
                    || y + 1 == rows.end
                    || x == columns.start
                    || x + 1 == columns.end;
                if index == 0 || on_edge {
                    let at = y * stride + 4 * x;
                    rgba[at..at + 4].copy_from_slice(&accent);
                }
            }
        }
    }
    Some(Thumbnail {
        width,
        height,
        rgba,
    })
}

/// The finished thumbnail pixels of `layout` with the `drawn` values: the straight-alpha
/// RGBA rows of [`layout_thumbnail`], empty when the layout engine refuses the layout.
/// Providers forward these bytes to their protocol; they rasterize nothing themselves.
pub fn layout_thumbnail_rgba(layout: LayoutId, drawn: &DrawnValues) -> Vec<u8> {
    layout_thumbnail(layout, drawn)
        .map(|thumbnail| thumbnail.rgba)
        .unwrap_or_default()
}

/// Encodes an RGBA8888 [`RgbaIcon`] buffer into a toolkit-specific tray bitmap or pixmap.
pub trait TrayBitmapEncoder {
    /// Toolkit-specific encoded icon type.
    type Encoded;

    /// Encodes `icon` (straight-alpha RGBA8888, `width * height * 4` bytes).
    fn encode(&self, icon: &RgbaIcon) -> Option<Self::Encoded>;
}

#[derive(Clone, Copy, Debug)]
struct Transform2D {
    tx: f64,
    ty: f64,
    sx: f64,
    sy: f64,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
        }
    }
}

impl Transform2D {
    fn map_point(self, p: PointF) -> PointF {
        PointF {
            x: self.tx + p.x * self.sx,
            y: self.ty + p.y * self.sy,
        }
    }

    fn map_rect(self, rect: RectF) -> RectF {
        let x = self.tx + rect.x * self.sx;
        let y = self.ty + rect.y * self.sy;
        let w = rect.width * self.sx;
        let h = rect.height * self.sy;
        RectF {
            x: x.min(x + w),
            y: y.min(y + h),
            width: w.abs(),
            height: h.abs(),
        }
    }
}

/// Pure in-memory 2D rasterizer implementing [`VectorPainter`] into an RGBA8888 [`RgbaIcon`].
#[derive(Clone, Debug)]
pub struct RgbaCanvasPainter {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    stack: Vec<Transform2D>,
    current: Transform2D,
}

impl RgbaCanvasPainter {
    /// Creates a transparent `width x height` RGBA8888 canvas.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        Self {
            width,
            height,
            pixels: vec![0; len],
            stack: Vec::new(),
            current: Transform2D::default(),
        }
    }

    /// Consumes the canvas and returns the rendered [`RgbaIcon`].
    #[must_use]
    pub fn into_icon(self) -> RgbaIcon {
        RgbaIcon {
            width: self.width,
            height: self.height,
            pixels: self.pixels,
        }
    }

    /// Returns a cloned [`RgbaIcon`] snapshot of the canvas.
    #[must_use]
    pub fn as_icon(&self) -> RgbaIcon {
        RgbaIcon {
            width: self.width,
            height: self.height,
            pixels: self.pixels.clone(),
        }
    }

    /// Returns the raw RGBA8888 pixel slice.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns the `[r, g, b, a]` pixel at `(x, y)`, or `None` if out of bounds.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        Some([
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        ])
    }

    fn blend_pixel(&mut self, x: u32, y: u32, color: Rgba) {
        if x >= self.width || y >= self.height || color.alpha <= 0.0 {
            return;
        }
        let sa = color.alpha.clamp(0.0, 1.0);
        let sr = (color.red as f64) / 255.0;
        let sg = (color.green as f64) / 255.0;
        let sb = (color.blue as f64) / 255.0;

        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        let dr = f64::from(self.pixels[idx]) / 255.0;
        let dg = f64::from(self.pixels[idx + 1]) / 255.0;
        let db = f64::from(self.pixels[idx + 2]) / 255.0;
        let da = f64::from(self.pixels[idx + 3]) / 255.0;

        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return;
        }
        let out_r = (sr * sa + dr * da * (1.0 - sa)) / out_a;
        let out_g = (sg * sa + dg * da * (1.0 - sa)) / out_a;
        let out_b = (sb * sa + db * da * (1.0 - sa)) / out_a;

        self.pixels[idx] = (out_r.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.pixels[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.pixels[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.pixels[idx + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    fn pixel_bounds(&self, rect: RectF, pad: f64) -> (u32, u32, u32, u32) {
        let min_x = (rect.x - pad).floor().max(0.0) as u32;
        let min_y = (rect.y - pad).floor().max(0.0) as u32;
        let max_x = ((rect.x + rect.width + pad).ceil().max(0.0) as u32).min(self.width);
        let max_y = ((rect.y + rect.height + pad).ceil().max(0.0) as u32).min(self.height);
        (min_x, min_y, max_x, max_y)
    }
}

/// Signed distance from `(px, py)` to the boundary of `rect` with corner `radius`.
/// Negative values are inside, positive values are outside.
fn rounded_rect_sdf(px: f64, py: f64, rect: RectF, radius: f64) -> f64 {
    let half_w = rect.width * 0.5;
    let half_h = rect.height * 0.5;
    let cx = rect.x + half_w;
    let cy = rect.y + half_h;
    let r = radius.max(0.0).min(half_w).min(half_h);
    let qx = (px - cx).abs() - (half_w - r);
    let qy = (py - cy).abs() - (half_h - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

fn distance_to_segment(px: f64, py: f64, a: PointF, b: PointF) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= f64::EPSILON {
        return ((px - a.x).powi(2) + (py - a.y).powi(2)).sqrt();
    }
    let t = (((px - a.x) * dx + (py - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.x + t * dx;
    let proj_y = a.y + t * dy;
    ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
}

fn point_in_polygon(px: f64, py: f64, pts: &[PointF]) -> bool {
    if pts.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let xi = pts[i].x;
        let yi = pts[i].y;
        let xj = pts[j].x;
        let yj = pts[j].y;
        let intersects = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / ((yj - yi) + f64::EPSILON) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

impl VectorPainter for RgbaCanvasPainter {
    fn save(&mut self) {
        self.stack.push(self.current);
    }

    fn restore(&mut self) {
        if let Some(prev) = self.stack.pop() {
            self.current = prev;
        }
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        self.current.tx += dx * self.current.sx;
        self.current.ty += dy * self.current.sy;
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.current.sx *= sx;
        self.current.sy *= sy;
    }

    fn fill_rounded_rect(&mut self, rect: RectF, radius: f64, color: Rgba) {
        let rect = self.current.map_rect(rect);
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let scale = (self.current.sx.abs() + self.current.sy.abs()) * 0.5;
        let radius = radius * scale;
        let (min_x, min_y, max_x, max_y) = self.pixel_bounds(rect, 0.0);
        for y in min_y..max_y {
            for x in min_x..max_x {
                if rounded_rect_sdf(f64::from(x) + 0.5, f64::from(y) + 0.5, rect, radius) <= 0.0 {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    fn fill_rounded_rect_gradient(&mut self, rect: RectF, radius: f64, start: Rgba, end: Rgba) {
        let rect = self.current.map_rect(rect);
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let scale = (self.current.sx.abs() + self.current.sy.abs()) * 0.5;
        let radius = radius * scale;
        let span = (rect.width + rect.height).max(f64::EPSILON);
        let (min_x, min_y, max_x, max_y) = self.pixel_bounds(rect, 0.0);
        for y in min_y..max_y {
            for x in min_x..max_x {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                if rounded_rect_sdf(px, py, rect, radius) <= 0.0 {
                    let t = (((px - rect.x) + (py - rect.y)) / span).clamp(0.0, 1.0);
                    let lerp = |a: u8, b: u8| -> u8 {
                        (f64::from(a) + (f64::from(b) - f64::from(a)) * t)
                            .round()
                            .clamp(0.0, 255.0) as u8
                    };
                    let color = Rgba {
                        red: lerp(start.red, end.red),
                        green: lerp(start.green, end.green),
                        blue: lerp(start.blue, end.blue),
                        alpha: (start.alpha + (end.alpha - start.alpha) * t).clamp(0.0, 1.0),
                    };
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        _dash: Option<(f64, f64)>,
    ) {
        let rect = self.current.map_rect(rect);
        if rect.width <= 0.0 || rect.height <= 0.0 || width <= 0.0 {
            return;
        }
        let scale = (self.current.sx.abs() + self.current.sy.abs()) * 0.5;
        let radius = radius * scale;
        let half_stroke = (width * scale) * 0.5;
        let (min_x, min_y, max_x, max_y) = self.pixel_bounds(rect, half_stroke + 1.0);
        for y in min_y..max_y {
            for x in min_x..max_x {
                let d = rounded_rect_sdf(f64::from(x) + 0.5, f64::from(y) + 0.5, rect, radius);
                if d.abs() <= half_stroke {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    fn stroke_polyline(&mut self, points: &[PointF], color: Rgba, width: f64, _round_caps: bool) {
        if points.len() < 2 || width <= 0.0 {
            return;
        }
        let mapped: Vec<PointF> = points.iter().map(|&p| self.current.map_point(p)).collect();
        let scale = (self.current.sx.abs() + self.current.sy.abs()) * 0.5;
        let half_stroke = (width * scale) * 0.5;

        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for p in &mapped {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        let bounds = RectF {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        };
        let (x0, y0, x1, y1) = self.pixel_bounds(bounds, half_stroke + 1.0);

        for y in y0..y1 {
            for x in x0..x1 {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let hit = mapped
                    .windows(2)
                    .any(|seg| distance_to_segment(px, py, seg[0], seg[1]) <= half_stroke);
                if hit {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    fn fill_polygon(&mut self, points: &[PointF], color: Rgba) {
        if points.len() < 3 {
            return;
        }
        let mapped: Vec<PointF> = points.iter().map(|&p| self.current.map_point(p)).collect();
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for p in &mapped {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        let bounds = RectF {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        };
        let (x0, y0, x1, y1) = self.pixel_bounds(bounds, 0.0);
        for y in y0..y1 {
            for x in x0..x1 {
                if point_in_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, &mapped) {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    fn draw_centered_text(
        &mut self,
        _rect: RectF,
        _text: &str,
        _size: f64,
        _weight: Weight,
        _color: Rgba,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::HUD_CARD;
    use crate::toolkit::names::{ColorScheme, DefaultThemePalette};
    use crate::toolkit::paint::paint_hud_card;

    struct LenEncoder;

    impl TrayBitmapEncoder for LenEncoder {
        type Encoded = usize;

        fn encode(&self, icon: &RgbaIcon) -> Option<Self::Encoded> {
            let expected = (icon.width as usize) * (icon.height as usize) * 4;
            (icon.pixels.len() == expected).then_some(icon.pixels.len())
        }
    }

    #[test]
    fn fill_and_stroke_rounded_rect_rasterizes_into_rgba_icon() {
        let mut painter = RgbaCanvasPainter::new(20, 20);
        let red = Rgba {
            red: 255,
            green: 0,
            blue: 0,
            alpha: 1.0,
        };
        painter.fill_rounded_rect(
            RectF {
                x: 4.0,
                y: 4.0,
                width: 12.0,
                height: 12.0,
            },
            0.0,
            red,
        );
        assert_eq!(painter.pixel(0, 0), Some([0, 0, 0, 0]));
        assert_eq!(painter.pixel(10, 10), Some([255, 0, 0, 255]));

        let mut stroke_painter = RgbaCanvasPainter::new(20, 20);
        let blue = Rgba {
            red: 0,
            green: 0,
            blue: 255,
            alpha: 1.0,
        };
        stroke_painter.stroke_rounded_rect(
            RectF {
                x: 4.0,
                y: 4.0,
                width: 12.0,
                height: 12.0,
            },
            0.0,
            blue,
            2.0,
            None,
        );
        assert_eq!(stroke_painter.pixel(4, 10), Some([0, 0, 255, 255]));
        assert_eq!(stroke_painter.pixel(10, 10), Some([0, 0, 0, 0]));
    }

    #[test]
    fn transform_stack_and_polygon_polyline_rasterize_cleanly() {
        let mut painter = RgbaCanvasPainter::new(16, 16);
        painter.save();
        painter.translate(2.0, 2.0);
        painter.scale(2.0, 2.0);
        painter.fill_polygon(
            &[
                PointF { x: 0.0, y: 0.0 },
                PointF { x: 4.0, y: 0.0 },
                PointF { x: 4.0, y: 4.0 },
                PointF { x: 0.0, y: 4.0 },
            ],
            Rgba {
                red: 0,
                green: 255,
                blue: 0,
                alpha: 1.0,
            },
        );
        painter.restore();

        assert_eq!(painter.pixel(5, 5), Some([0, 255, 0, 255]));
        assert_eq!(painter.pixel(1, 1), Some([0, 0, 0, 0]));

        painter.stroke_polyline(
            &[PointF { x: 0.0, y: 14.0 }, PointF { x: 15.0, y: 14.0 }],
            Rgba {
                red: 255,
                green: 255,
                blue: 255,
                alpha: 1.0,
            },
            2.0,
            true,
        );
        assert_eq!(painter.pixel(8, 14), Some([255, 255, 255, 255]));
    }

    #[test]
    fn hud_card_renders_and_encodes_with_tray_bitmap_encoder() {
        let mut painter = RgbaCanvasPainter::new(32, 20);
        paint_hud_card(
            &mut painter,
            &HUD_CARD,
            RectF {
                x: 0.0,
                y: 0.0,
                width: 32.0,
                height: 20.0,
            },
            &DefaultThemePalette,
            ColorScheme::Dark,
        );
        let icon = painter.into_icon();
        assert_eq!(LenEncoder.encode(&icon), Some(32 * 20 * 4));
        assert!(icon.pixels.iter().any(|&b| b != 0));
    }

    #[test]
    fn layout_thumbnail_rgba_returns_the_finished_raster() {
        let drawn = DrawnValues::DEFAULT;
        let thumbnail = layout_thumbnail(LayoutId::Tall, &drawn).expect("tall has a thumbnail");
        assert_eq!(
            thumbnail.rgba.len(),
            thumbnail.width * thumbnail.height * 4,
            "the buffer holds one RGBA row per pixel"
        );
        assert_eq!(
            layout_thumbnail_rgba(LayoutId::Tall, &drawn),
            thumbnail.rgba,
            "the finished raster is the layout thumbnail's pixels"
        );
        // The tile shows through behind the windows and the main window carries the
        // dark accent: the buffer is the established raster, not a blank fill.
        assert!(thumbnail.rgba.iter().any(|&byte| byte != 0));
        let accent = drawn.dark.preview.accent.fill;
        let main = [accent.0, accent.1, accent.2, 0xff];
        assert!(
            thumbnail.rgba.as_chunks::<4>().0.contains(&main),
            "the main window carries the accent"
        );
    }
}
