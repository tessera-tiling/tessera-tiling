// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure SVG [`VectorPainter`] and area-miniature serialization shared by the HUD window
//! and Windows preference previews.

#[cfg(windows)]
pub mod gdi;
#[cfg(windows)]
pub mod text;

use std::fmt::Write as _;

use tessera_ui::hud::{HudCard, HudColor};
use tessera_ui::preview::{PreviewPalette, miniature_cells, thumbnail_plan};
use tessera_ui::toolkit::component::{Level, Miniature};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::{ColorScheme, ColorSpec};
use tessera_ui::toolkit::paint::{
    PointF, RectF, Rgba, VectorPainter, paint_area_miniature, paint_level_sign,
};

/// A [`VectorPainter`] that writes SVG elements.
#[derive(Default)]
pub struct SvgPainter {
    body: String,
    /// Groups opened by `translate`/`scale` since each `save`.
    open: Vec<usize>,
}

/// Formats `c` as SVG `fill` + `fill-opacity` attributes.
pub fn fill(c: Rgba) -> String {
    format!(
        "fill=\"rgb({},{},{})\" fill-opacity=\"{:.3}\"",
        c.red, c.green, c.blue, c.alpha
    )
}

/// Formats `c` and `width` as SVG `stroke` attributes.
pub fn stroke(c: Rgba, width: f64) -> String {
    format!(
        "fill=\"none\" stroke=\"rgb({},{},{})\" stroke-opacity=\"{:.3}\" stroke-width=\"{width:.3}\"",
        c.red, c.green, c.blue, c.alpha
    )
}

fn points(points: &[PointF]) -> String {
    points
        .iter()
        .map(|p| format!("{:.3},{:.3}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

impl SvgPainter {
    fn group(&mut self, transform: &str) {
        let _ = write!(self.body, "<g transform=\"{transform}\">");
        if let Some(n) = self.open.last_mut() {
            *n += 1;
        }
    }

    /// Returns the accumulated SVG element body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}

impl VectorPainter for SvgPainter {
    fn save(&mut self) {
        self.open.push(0);
    }
    fn restore(&mut self) {
        for _ in 0..self.open.pop().unwrap_or(0) {
            self.body.push_str("</g>");
        }
    }
    fn translate(&mut self, dx: f64, dy: f64) {
        self.group(&format!("translate({dx:.3} {dy:.3})"));
    }
    fn scale(&mut self, sx: f64, sy: f64) {
        self.group(&format!("scale({sx:.6} {sy:.6})"));
    }
    fn fill_rounded_rect(&mut self, r: RectF, radius: f64, color: Rgba) {
        let _ = write!(
            self.body,
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" rx=\"{radius:.3}\" {}/>",
            r.x,
            r.y,
            r.width,
            r.height,
            fill(color)
        );
    }
    fn stroke_rounded_rect(
        &mut self,
        r: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    ) {
        let dash = dash.map_or(String::new(), |(d, g)| {
            format!(" stroke-dasharray=\"{d:.3} {g:.3}\"")
        });
        let _ = write!(
            self.body,
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" rx=\"{radius:.3}\" {}{dash}/>",
            r.x,
            r.y,
            r.width,
            r.height,
            stroke(color, width)
        );
    }
    fn stroke_polyline(&mut self, pts: &[PointF], color: Rgba, width: f64, round_caps: bool) {
        let caps = if round_caps {
            " stroke-linecap=\"round\" stroke-linejoin=\"round\""
        } else {
            ""
        };
        let _ = write!(
            self.body,
            "<polyline points=\"{}\" {}{caps}/>",
            points(pts),
            stroke(color, width)
        );
    }
    fn fill_polygon(&mut self, pts: &[PointF], color: Rgba) {
        let _ = write!(
            self.body,
            "<polygon points=\"{}\" {}/>",
            points(pts),
            fill(color)
        );
    }
    fn draw_centered_text(&mut self, r: RectF, text: &str, size: f64, weight: Weight, color: Rgba) {
        let bold = if matches!(weight, Weight::Regular) {
            400
        } else {
            600
        };
        let text = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let _ = write!(
            self.body,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"{size:.3}\" font-weight=\"{bold}\" text-anchor=\"middle\" dominant-baseline=\"central\" {}>{text}</text>",
            r.x + r.width / 2.0,
            r.y + r.height / 2.0,
            fill(color)
        );
    }
}

/// Wraps `body` in an `<svg>` root element sized to `width` × `height`.
pub fn document(width: f64, height: f64, body: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">{body}</svg>"
    )
}

/// The sign of `level` as the core paints it on `card`, `card.sign` wide and high.
pub fn sign_svg(card: &HudCard, level: Level, resolve: &dyn Fn(ColorSpec) -> HudColor) -> String {
    let side = f64::from(card.sign);
    let place = RectF {
        x: 0.0,
        y: 0.0,
        width: side,
        height: side,
    };
    let mut painter = SvgPainter::default();
    paint_level_sign(&mut painter, card, level, place, resolve);
    document(side, side, painter.body())
}

/// Picks the light or dark [`PreviewPalette`] from `drawn`.
pub fn palette_of(drawn: &DrawnValues, scheme: ColorScheme) -> PreviewPalette {
    match scheme {
        ColorScheme::Dark => drawn.dark.preview,
        _ => drawn.light.preview,
    }
}

/// The thumbnail of an area card: the cells of `miniature` with their letters and the badge of the
/// windows left out, as the core plans it. `None` when the rectangle is empty.
pub fn miniature_svg(
    miniature: &Miniature,
    drawn: &DrawnValues,
    scheme: ColorScheme,
    width: f64,
    height: f64,
) -> Option<String> {
    let plan = thumbnail_plan(
        &miniature_cells(miniature),
        miniature.hidden,
        drawn,
        width,
        height,
        miniature.picture_aspect,
    )?;
    let mut painter = SvgPainter::default();
    paint_area_miniature(&mut painter, &plan, &palette_of(drawn, scheme));
    Some(document(width, height, painter.body()))
}
