// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral artwork rasterized for iced and the shortcuts panel painter.

use iced::widget::canvas::{self, Frame, Path, Stroke, Text};
use iced::{Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};
use tessera_ui::preview::PictureWeights;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::paint::{PointF, RectF, Rgba, VectorPainter};

#[derive(Clone, Debug)]
pub(crate) struct Picture {
    source: tessera_ui::preview::artwork::PictureSource,
    reduced_motion: bool,
    started: std::time::Instant,
    cache: std::sync::Arc<std::sync::Mutex<PictureCache>>,
}

#[derive(Debug, Default)]
struct PictureCache {
    duration_ms: Option<u32>,
    image: Option<(
        bool,
        u32,
        u32,
        tessera_ui::preview::artwork::Playback,
        iced::widget::image::Handle,
    )>,
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && self.reduced_motion == other.reduced_motion
    }
}

impl Picture {
    pub(crate) fn new(node: &tessera_ui::toolkit::factory::ResolvedNode) -> Self {
        Self {
            source: tessera_ui::preview::artwork::PictureSource::of(node),
            reduced_motion: true,
            started: std::time::Instant::now(),
            cache: Default::default(),
        }
    }

    pub(crate) fn set_reduced_motion(&mut self, reduced: bool) {
        if self.reduced_motion != reduced {
            self.reduced_motion = reduced;
            self.started = std::time::Instant::now();
            self.cache = Default::default();
        }
    }

    #[cfg(test)]
    pub(crate) fn neutral_raster(
        &self,
        dark: bool,
        width: u32,
        height: u32,
    ) -> Option<tessera_ui::thumbnail::Thumbnail> {
        self.source
            .artwork(tessera_ui::preview::artwork::PictureContext {
                dark,
                high_contrast: false,
                size: (f64::from(width), f64::from(height)),
                playback: tessera_ui::preview::artwork::Playback::Still,
            })?
            .raster(width.checked_mul(2)?, height.checked_mul(2)?)
    }

    pub(crate) fn image(
        &self,
        dark: bool,
        width: u32,
        height: u32,
    ) -> Option<iced::widget::image::Handle> {
        self.image_at(dark, width, height, self.started.elapsed())
    }

    pub(crate) fn image_at(
        &self,
        dark: bool,
        width: u32,
        height: u32,
        elapsed: std::time::Duration,
    ) -> Option<iced::widget::image::Handle> {
        use tessera_ui::preview::artwork::Playback;
        let mut cache = self.cache.lock().unwrap();
        let elapsed = u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX);
        let playback = if self.reduced_motion
            || cache
                .duration_ms
                .is_some_and(|duration| elapsed >= duration)
        {
            Playback::Still
        } else {
            Playback::At(elapsed)
        };
        if let Some((cached_dark, cached_width, cached_height, cached_playback, image)) =
            &cache.image
            && (
                *cached_dark,
                *cached_width,
                *cached_height,
                *cached_playback,
            ) == (dark, width, height, playback)
        {
            return Some(image.clone());
        }
        let frame = self
            .source
            .artwork(tessera_ui::preview::artwork::PictureContext {
                dark,
                high_contrast: false,
                size: (f64::from(width), f64::from(height)),
                playback,
            })?;
        if cache.duration_ms.is_none() && !self.reduced_motion {
            cache.duration_ms = Some(frame.duration_ms);
        }
        let pixels = frame.raster(width.checked_mul(2)?, height.checked_mul(2)?)?;
        let image = iced::widget::image::Handle::from_rgba(
            pixels.width as u32,
            pixels.height as u32,
            pixels.rgba,
        );
        cache.image = Some((dark, width, height, playback, image.clone()));
        Some(image)
    }
}

fn color(rgba: Rgba) -> iced::Color {
    iced::Color::from_rgba8(rgba.red, rgba.green, rgba.blue, rgba.alpha as f32)
}

fn point(x: f64, y: f64) -> Point {
    Point::new(x as f32, y as f32)
}

/// The core's vector painter over one canvas frame.
pub(crate) struct FramePainter<'a> {
    pub(crate) frame: &'a mut Frame<Renderer>,
}

fn rounded(rect: RectF, radius: f64) -> Path {
    let radius = radius.max(0.0) as f32;
    Path::rounded_rectangle(
        point(rect.x, rect.y),
        Size::new(rect.width as f32, rect.height as f32),
        radius.into(),
    )
}

fn polyline(points: &[PointF], close: bool) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    Some(Path::new(|path| {
        path.move_to(point(first.x, first.y));
        for next in rest {
            path.line_to(point(next.x, next.y));
        }
        if close {
            path.close();
        }
    }))
}

impl VectorPainter for FramePainter<'_> {
    fn save(&mut self) {
        self.frame.push_transform();
    }

    fn restore(&mut self) {
        self.frame.pop_transform();
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        self.frame.translate(Vector::new(dx as f32, dy as f32));
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.frame
            .scale_nonuniform(Vector::new(sx as f32, sy as f32));
    }

    fn fill_rounded_rect(&mut self, rect: RectF, radius: f64, fill: Rgba) {
        self.frame.fill(&rounded(rect, radius), color(fill));
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: RectF,
        radius: f64,
        stroke: Rgba,
        width: f64,
        dash: Option<(f64, f64)>,
    ) {
        let segments;
        let mut line = Stroke::default()
            .with_color(color(stroke))
            .with_width(width as f32);
        if let Some((dash, gap)) = dash {
            segments = [dash as f32, gap as f32];
            line.line_dash = canvas::LineDash {
                segments: &segments,
                offset: 0,
            };
        }
        self.frame.stroke(&rounded(rect, radius), line);
    }

    fn stroke_polyline(&mut self, points: &[PointF], stroke: Rgba, width: f64, round_caps: bool) {
        let Some(path) = polyline(points, false) else {
            return;
        };
        let cap = if round_caps {
            canvas::LineCap::Round
        } else {
            canvas::LineCap::Butt
        };
        self.frame.stroke(
            &path,
            Stroke::default()
                .with_color(color(stroke))
                .with_width(width as f32)
                .with_line_cap(cap),
        );
    }

    fn fill_polygon(&mut self, points: &[PointF], fill: Rgba) {
        if let Some(path) = polyline(points, true) {
            self.frame.fill(&path, color(fill));
        }
    }

    fn draw_centered_text(
        &mut self,
        rect: RectF,
        text: &str,
        size: f64,
        weight: Weight,
        ink: Rgba,
    ) {
        let font = iced::Font {
            weight: if PictureWeights::AnyEmphasis.emphasized(weight) {
                iced::font::Weight::Bold
            } else {
                iced::font::Weight::Normal
            },
            ..crate::surface_draw::FONT
        };
        self.frame.fill_text(Text {
            content: text.to_owned(),
            position: point(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0),
            color: color(ink),
            size: Pixels(size as f32),
            font,
            align_x: iced::alignment::Horizontal::Center.into(),
            align_y: iced::alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

/// The picture of a layout on its card in the shortcuts panel.
pub(crate) struct CardPicture(pub(crate) tessera_ui::panel::Picture);

impl<Message> canvas::Program<Message> for CardPicture {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.0.paint(&mut FramePainter { frame: &mut frame });
        vec![frame.into_geometry()]
    }
}
