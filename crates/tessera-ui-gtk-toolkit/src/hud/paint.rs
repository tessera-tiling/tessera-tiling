// SPDX-License-Identifier: GPL-3.0-or-later
//! Cairo implementation of [`VectorPainter`] for GTK 4 drawing areas and HUD cards.

use gtk4::cairo;
#[cfg(test)]
use tessera_ui::preview::PreviewRect;
use tessera_ui::preview::artwork::SymbolPicture;
#[cfg(test)]
use tessera_ui::toolkit::drawn::DrawnValues;
#[cfg(test)]
use tessera_ui::toolkit::names::ColorSpec;

#[cfg(test)]
use super::style::hud_color;
#[cfg(test)]
use crate::preferences::pictures::draw_rounded_rect;
#[cfg(test)]
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::paint::{PointF, RectF, Rgba, VectorPainter};

/// Cairo implementation of [`VectorPainter`] wrapping a borrowed [`cairo::Context`].
pub struct CairoVectorPainter<'a> {
    cr: &'a cairo::Context,
    save_depth: usize,
}

impl<'a> CairoVectorPainter<'a> {
    /// Wraps `cr` as a [`VectorPainter`].
    #[must_use]
    pub const fn new(cr: &'a cairo::Context) -> Self {
        Self { cr, save_depth: 0 }
    }

    /// Current nested `save` / `restore` depth.
    #[must_use]
    pub const fn save_depth(&self) -> usize {
        self.save_depth
    }

    fn set_color(&self, color: Rgba) {
        self.cr.set_source_rgba(
            f64::from(color.red) / 255.0,
            f64::from(color.green) / 255.0,
            f64::from(color.blue) / 255.0,
            color.alpha.clamp(0.0, 1.0),
        );
    }

    fn trace_rounded_rect(&self, rect: RectF, radius: f64) {
        let w = rect.width.max(0.0);
        let h = rect.height.max(0.0);
        let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
        let x = rect.x;
        let y = rect.y;
        self.cr.new_sub_path();
        self.cr
            .arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
        self.cr
            .arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
        self.cr.arc(
            x + r,
            y + h - r,
            r,
            std::f64::consts::FRAC_PI_2,
            std::f64::consts::PI,
        );
        self.cr.arc(
            x + r,
            y + r,
            r,
            std::f64::consts::PI,
            3.0 * std::f64::consts::FRAC_PI_2,
        );
        self.cr.close_path();
    }
}

impl VectorPainter for CairoVectorPainter<'_> {
    fn save(&mut self) {
        if self.cr.save().is_ok() {
            self.save_depth += 1;
        }
    }

    fn restore(&mut self) {
        if self.cr.restore().is_ok() {
            self.save_depth = self.save_depth.saturating_sub(1);
        }
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        self.cr.translate(dx, dy);
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.cr.scale(sx, sy);
    }

    fn fill_rounded_rect(&mut self, rect: RectF, radius: f64, color: Rgba) {
        self.trace_rounded_rect(rect, radius);
        self.set_color(color);
        let _ = self.cr.fill();
    }

    fn fill_rounded_rect_gradient(&mut self, rect: RectF, radius: f64, start: Rgba, end: Rgba) {
        self.trace_rounded_rect(rect, radius);
        let gradient =
            cairo::LinearGradient::new(rect.x, rect.y, rect.x + rect.width, rect.y + rect.height);
        gradient.add_color_stop_rgba(
            0.0,
            f64::from(start.red) / 255.0,
            f64::from(start.green) / 255.0,
            f64::from(start.blue) / 255.0,
            start.alpha.clamp(0.0, 1.0),
        );
        gradient.add_color_stop_rgba(
            1.0,
            f64::from(end.red) / 255.0,
            f64::from(end.green) / 255.0,
            f64::from(end.blue) / 255.0,
            end.alpha.clamp(0.0, 1.0),
        );
        let _ = self.cr.set_source(&gradient);
        let _ = self.cr.fill();
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f64,
        color: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    ) {
        self.trace_rounded_rect(rect, radius);
        self.set_color(color);
        self.cr.set_line_width(width.max(0.0));
        if let Some((on, off)) = dash {
            self.cr.set_dash(&[on, off], 0.0);
        } else {
            self.cr.set_dash(&[], 0.0);
        }
        let _ = self.cr.stroke();
    }

    fn stroke_polyline(&mut self, points: &[PointF], color: Rgba, width: f64, round_caps: bool) {
        let Some(first) = points.first() else {
            return;
        };
        self.cr.new_path();
        self.cr.move_to(first.x, first.y);
        for point in &points[1..] {
            self.cr.line_to(point.x, point.y);
        }
        self.set_color(color);
        self.cr.set_line_width(width.max(0.0));
        if round_caps {
            self.cr.set_line_cap(cairo::LineCap::Round);
            self.cr.set_line_join(cairo::LineJoin::Round);
        }
        let _ = self.cr.stroke();
    }

    fn fill_polygon(&mut self, points: &[PointF], color: Rgba) {
        let Some(first) = points.first() else {
            return;
        };
        self.cr.new_path();
        self.cr.move_to(first.x, first.y);
        for point in &points[1..] {
            self.cr.line_to(point.x, point.y);
        }
        self.cr.close_path();
        self.set_color(color);
        let _ = self.cr.fill();
    }

    fn draw_centered_text(
        &mut self,
        rect: RectF,
        text: &str,
        size: f64,
        weight: Weight,
        color: Rgba,
    ) {
        if text.is_empty() {
            return;
        }
        let cairo_weight = tessera_ui::preview::PictureWeights::SemiboldAndAbove.emphasized(weight);
        let cairo_weight = if cairo_weight {
            cairo::FontWeight::Bold
        } else {
            cairo::FontWeight::Normal
        };
        self.cr
            .select_font_face("Sans", cairo::FontSlant::Normal, cairo_weight);
        self.cr
            .set_font_size(tessera_ui::preview::picture_text_size(size));
        if let Ok(extents) = self.cr.text_extents(text) {
            let x = rect.x + (rect.width - extents.width()) / 2.0 - extents.x_bearing();
            let y = rect.y + (rect.height - extents.height()) / 2.0 - extents.y_bearing();
            self.cr.move_to(x, y);
            self.set_color(color);
            let _ = self.cr.show_text(text);
        }
    }
}

/// Paints the layout thumbnail of the card: `tiles` on a rounded,
/// faint canvas, the main windows filled with the accent and the others outlined in it; a
/// floating window is outlined with the card's dash. Every value is `drawn`'s; the tiles are
/// in the coordinates of its preview area. A tile is its rectangle, whether it is a main
/// window and whether it floats.
#[cfg(test)]
pub(crate) fn paint_thumbnail(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    drawn: &DrawnValues,
    tiles: impl IntoIterator<Item = (PreviewRect, bool, bool)>,
) {
    let card = drawn.hud;
    let canvas = drawn.preview.area;
    let (sx, sy) = (
        width / f64::from(canvas.width()),
        height / f64::from(canvas.height()),
    );
    draw_rounded_rect(
        cr,
        0.0,
        0.0,
        width,
        height,
        f64::from(card.thumbnail_radius),
    );
    set_source(cr, card.thumbnail_background);
    let _ = cr.fill();
    let radius = f64::from(card.tile_radius);
    let border = f64::from(card.tile_border_width);
    for (tile, main, floating) in tiles {
        let (x, y, w, h) = (tile.x * sx, tile.y * sy, tile.width * sx, tile.height * sy);
        draw_rounded_rect(cr, x, y, w, h, radius);
        set_source(
            cr,
            tessera_ui::preview::hud_card_tile_fill(main, card.main_tile, card.tile_fill),
        );
        let _ = cr.fill();
        if border > 0.0 {
            // A CSS border lies inside the box: stroke half a width in.
            let inset = border / 2.0;
            draw_rounded_rect(
                cr,
                x + inset,
                y + inset,
                w - border,
                h - border,
                radius - inset,
            );
            set_source(cr, card.tile_border);
            cr.set_line_width(border);
            let (on, off) = card.floating_tile_dash;
            let dash = [f64::from(on), f64::from(off)];
            cr.set_dash(if floating { &dash } else { &[] }, 0.0);
            let _ = cr.stroke();
        }
    }
}

/// Paints the neutral sign in its allocated place.
pub(crate) fn paint_sign(cr: &gtk4::cairo::Context, picture: &SymbolPicture, place: RectF) {
    if let Some(image) = picture.raster()
        && let Some(surface) =
            crate::preferences::pictures::artwork_surface(image.width, image.height, image.rgba)
    {
        let _ = cr.save();
        cr.translate(place.x, place.y);
        crate::preferences::pictures::draw_artwork_surface(cr, &surface, place.width, place.height);
        let _ = cr.restore();
    }
}

#[cfg(test)]
fn set_source(cr: &gtk4::cairo::Context, spec: ColorSpec) {
    let color = hud_color(spec);
    cr.set_source_rgba(
        f64::from(color.red) / 255.0,
        f64::from(color.green) / 255.0,
        f64::from(color.blue) / 255.0,
        f64::from(color.alpha_percent) / 100.0,
    );
}

/// Application pixels to device pixels, the unit `NativeWindow` promises.
pub(super) fn device_px(logical: i32, scale: i32) -> u32 {
    (logical.max(0) as u32).saturating_mul(scale.max(1) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_gtk_hud_signs_match_neutral_status_pixels() {
        use tessera_ui::preview::artwork::{Artwork, Playback, SymbolPictureContext};
        use tessera_ui::toolkit::{
            component::{NodeKind, Symbol, TreeNode},
            factory::{Position, ResolvedNode},
            id::{NodeId, Surface},
            layout::Rect,
            names::{ColorScheme, DefaultThemePalette, DrawnText},
        };
        for (level, name) in [
            (Level::Warning, "hud-warning"),
            (Level::Failure, "hud-error"),
        ] {
            let mut drawn = DrawnValues::DEFAULT;
            drawn.hud.sign = 32;
            let tree = TreeNode::new(NodeId::root(Surface::Hud), NodeKind::Info)
                .with_drawn_text(DrawnText::HudTitle)
                .with_symbol(Symbol::Level(level));
            let node = ResolvedNode::of(
                &tree,
                None,
                0,
                Position::Frame(Rect {
                    x: 0,
                    y: 0,
                    width: 32,
                    height: 32,
                }),
                &tessera_i18n::Localizer::with_locale("en"),
                drawn.into(),
            );
            let picture = node
                .symbol_picture(SymbolPictureContext::of(
                    &node,
                    &DefaultThemePalette,
                    ColorScheme::Light,
                    false,
                    tessera_ui::Design::Gnome,
                    false,
                    1.,
                    &tessera_ui_tables::gtk::GnomeHig,
                ))
                .unwrap();
            let mut actual = cairo::ImageSurface::create(cairo::Format::ARgb32, 32, 32).unwrap();
            let cr = cairo::Context::new(&actual).unwrap();
            paint_sign(
                &cr,
                &picture,
                RectF {
                    x: 0.,
                    y: 0.,
                    width: 32.,
                    height: 32.,
                },
            );
            drop(cr);
            let mut expected = cairo::ImageSurface::create(cairo::Format::ARgb32, 32, 32).unwrap();
            let cr = cairo::Context::new(&expected).unwrap();
            let frame = Artwork::Status(name)
                .frame(false, None, None, Playback::Still)
                .unwrap()
                .paint(32, 32)
                .unwrap();
            crate::preferences::pictures::draw_artwork(&cr, &frame, 32., 32.);
            drop(cr);
            assert_eq!(
                &*actual.data().unwrap(),
                &*expected.data().unwrap(),
                "{level:?}"
            );
        }
    }

    #[test]
    fn cairo_vector_painter_paints_on_image_surface() {
        let surface =
            cairo::ImageSurface::create(cairo::Format::ARgb32, 64, 64).expect("image surface");
        let cr = cairo::Context::new(&surface).expect("cairo context");
        let mut painter = CairoVectorPainter::new(&cr);
        painter.save();
        assert_eq!(painter.save_depth(), 1);
        painter.fill_rounded_rect(
            RectF {
                x: 4.0,
                y: 4.0,
                width: 24.0,
                height: 16.0,
            },
            4.0,
            Rgba {
                red: 10,
                green: 120,
                blue: 200,
                alpha: 1.0,
            },
        );
        painter.restore();
        assert_eq!(painter.save_depth(), 0);
    }

    /// One pixel of a Cairo image surface, which stores ARGB32 in BGRA byte order here.
    fn painted_pixel(data: &[u8], stride: usize, x: usize, y: usize) -> [u8; 4] {
        let at = y * stride + x * 4;
        [data[at], data[at + 1], data[at + 2], data[at + 3]]
    }

    #[test]
    fn gradient_runs_from_the_top_left_to_the_bottom_right_and_clips_the_corners() {
        use tessera_ui::toolkit::paint::RectF as RoundedRect;

        let mut surface =
            cairo::ImageSurface::create(cairo::Format::ARgb32, 64, 64).expect("image surface");
        let cr = cairo::Context::new(&surface).expect("cairo context");
        let mut painter = CairoVectorPainter::new(&cr);
        painter.fill_rounded_rect_gradient(
            RoundedRect {
                x: 8.0,
                y: 8.0,
                width: 48.0,
                height: 48.0,
            },
            12.0,
            Rgba {
                red: 255,
                green: 0,
                blue: 0,
                alpha: 1.0,
            },
            Rgba {
                red: 0,
                green: 0,
                blue: 255,
                alpha: 1.0,
            },
        );
        drop(cr);
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().expect("the pixels");

        let near_start = painted_pixel(&data, stride, 14, 14);
        let near_end = painted_pixel(&data, stride, 50, 50);
        assert!(
            near_start[2] > near_end[2],
            "the gradient starts red at the top-left: {near_start:?} vs {near_end:?}"
        );
        assert!(
            near_end[0] > near_start[0],
            "and ends blue at the bottom-right: {near_start:?} vs {near_end:?}"
        );
        let corner = painted_pixel(&data, stride, 8, 8);
        assert_eq!(
            corner[3], 0,
            "the rounded corner stays outside the fill: {corner:?}"
        );
    }
}
