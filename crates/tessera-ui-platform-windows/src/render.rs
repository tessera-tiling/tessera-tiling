// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure SVG [`VectorPainter`] and area-miniature serialization shared by the HUD window
//! and Windows preference previews.

#[cfg(windows)]
pub mod gdi;
#[cfg(windows)]
pub mod text;

use std::fmt::Write as _;

use tessera_ui::hud::{BADGE, HudCard, HudColor};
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

/// The soft shadow of a `width` by `height` shape with corners of `radius`, in a picture that is
/// `blur` larger on each side. The SVG of WinUI has no blur: shapes of one pixel less each time add
/// up to it.
fn shadow(
    painter: &mut SvgPainter,
    (width, height): (u32, u32),
    radius: u32,
    blur: u32,
    color: HudColor,
) {
    let (width, height, blur_px) = (f64::from(width), f64::from(height), f64::from(blur));
    let steps = 2 * blur;
    let mut under = 0.0;
    for step in 1..=steps {
        let inset = f64::from(step - 1);
        let part = f64::from(step) / f64::from(steps);
        let reached = f64::from(color.alpha_percent) / 100.0 * part * part * (3.0 - 2.0 * part);
        let place = RectF {
            x: inset,
            y: inset,
            width: width + 2.0 * (blur_px - inset),
            height: height + 2.0 * (blur_px - inset),
        };
        // A shape lower than the blur ends before the shadow is whole.
        if place.width <= 0.0 || place.height <= 0.0 {
            break;
        }
        let radius = (f64::from(radius) + blur_px - inset).max(0.0);
        let layer = Rgba {
            red: color.red,
            green: color.green,
            blue: color.blue,
            alpha: 1.0 - (1.0 - reached) / (1.0 - under),
        };
        painter.fill_rounded_rect(place, radius, layer);
        under = reached;
    }
}

/// The shadow of the badge's tile, in a square that is `BADGE.shadow_blur` larger on each side.
pub fn badge_shadow_svg() -> String {
    let mut painter = SvgPainter::default();
    let tile = (BADGE.side, BADGE.side);
    shadow(
        &mut painter,
        tile,
        BADGE.radius,
        BADGE.shadow_blur,
        BADGE.shadow,
    );
    let side = f64::from(BADGE.side + 2 * BADGE.shadow_blur);
    document(side, side, painter.body())
}

/// The shadow of `card`, `width` by `height`, in the room of the core around it. The place of the
/// card stays clear: it is see-through itself.
pub fn card_shadow_svg(card: &HudCard, (width, height): (u32, u32)) -> String {
    let (top, side, bottom) = card.shadow_room();
    let mut painter = SvgPainter::default();
    let down = f64::from(top + card.shadow_offset_y) - f64::from(card.shadow_blur);
    painter.save();
    painter.translate(0.0, down);
    shadow(
        &mut painter,
        (width, height),
        card.radius,
        card.shadow_blur,
        card.shadow,
    );
    painter.restore();
    let (whole, high) = (width + 2 * side, height + top + bottom);
    let r = card.radius;
    let (across, along) = (width.saturating_sub(2 * r), height.saturating_sub(2 * r));
    let around = format!(
        "<defs><clipPath id=\"around\"><path clip-rule=\"evenodd\" d=\"M0 0H{whole}V{high}H0Z\
         M{} {top}h{across}a{r} {r} 0 0 1 {r} {r}v{along}a{r} {r} 0 0 1 -{r} {r}h-{across}\
         a{r} {r} 0 0 1 -{r} -{r}v-{along}a{r} {r} 0 0 1 {r} -{r}Z\"/></clipPath></defs>\
         <g clip-path=\"url(#around)\">{}</g>",
        side + r,
        painter.body()
    );
    document(whole.into(), high.into(), &around)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_of_a_card_fills_the_room_of_the_core_and_leaves_the_card_clear() {
        let card = tessera_ui::hud::HUD_CARD;
        let svg = card_shadow_svg(&card, (300, 60));
        assert!(svg.contains("viewBox=\"0 0 380 140\""), "{svg}");
        assert!(svg.contains("M58 26h264a18 18 0 0 1 18 18v24"), "{svg}");
        // The card is lower than the blur: no layer is turned inside out.
        assert!(!svg.contains("height=\"-"), "{svg}");
    }

    #[test]
    fn the_shadow_of_the_badge_adds_up_to_the_colour_of_the_core() {
        let svg = badge_shadow_svg();
        let clear: f64 = svg
            .split("fill-opacity=\"")
            .skip(1)
            .map(|part| {
                let alpha = part.split('"').next().expect("an opacity");
                1.0 - alpha.parse::<f64>().expect("a number")
            })
            .product();
        let wanted = f64::from(BADGE.shadow.alpha_percent) / 100.0;
        assert!((1.0 - clear - wanted).abs() < 0.01, "{clear}");
        let side = BADGE.side + 2 * BADGE.shadow_blur;
        assert!(svg.contains(&format!("viewBox=\"0 0 {side} {side}\"")));
    }
}
