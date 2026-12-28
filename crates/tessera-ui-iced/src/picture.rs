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
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Debug, Default)]
struct PictureCache {
    timing: Option<(u32, u32, u32)>,
    pending: bool,
    image: Option<(
        bool,
        u32,
        u32,
        tessera_ui::preview::artwork::Playback,
        iced::widget::image::Handle,
    )>,
}

type Work = Box<dyn FnOnce() + Send>;
static WORKER: std::sync::LazyLock<std::sync::mpsc::SyncSender<Work>> =
    std::sync::LazyLock::new(|| {
        let (send, receive) = std::sync::mpsc::sync_channel::<Work>(128);
        std::thread::spawn(move || {
            while let Ok(work) = receive.recv() {
                work();
            }
        });
        send
    });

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
            cancelled: Default::default(),
        }
    }

    pub(crate) fn set_reduced_motion(&mut self, reduced: bool) {
        if self.reduced_motion != reduced {
            self.reduced_motion = reduced;
            self.started = std::time::Instant::now();
            self.cache = Default::default();
            self.cancel();
            self.cancelled = Default::default();
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::Release);
    }

    pub(crate) fn shares_work_with(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.cancelled, &other.cancelled)
    }

    pub(crate) fn prepare(&self, dark: bool, width: u32, height: u32) {
        self.prepare_at(dark, width, height, self.started.elapsed());
    }

    pub(crate) fn prepare_at(
        &self,
        dark: bool,
        width: u32,
        height: u32,
        elapsed: std::time::Duration,
    ) {
        use tessera_ui::preview::artwork::{PREPARED_BYTES_LIMIT, PictureContext, Playback};
        if self.cancelled.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let Some((pixel_width, pixel_height)) = width.checked_mul(2).zip(height.checked_mul(2))
        else {
            return;
        };
        if (pixel_width as usize)
            .checked_mul(pixel_height as usize)
            .and_then(|n| n.checked_mul(4))
            .is_none_or(|bytes| bytes > PREPARED_BYTES_LIMIT)
        {
            return;
        }
        let mut cache = self.cache.lock().unwrap();
        if cache.pending {
            return;
        }
        let playback = cache.timing.map_or_else(
            || {
                if self.reduced_motion {
                    Playback::Still
                } else {
                    Playback::At(0)
                }
            },
            |(duration, loop_ms, frame_ms)| {
                Playback::scheduled(
                    duration,
                    loop_ms,
                    frame_ms,
                    elapsed.as_millis(),
                    self.reduced_motion,
                )
            },
        );
        if cache
            .image
            .as_ref()
            .is_some_and(|(d, w, h, p, _)| (*d, *w, *h, *p) == (dark, width, height, playback))
        {
            return;
        }
        cache.pending = true;
        let weak = std::sync::Arc::downgrade(&self.cache);
        let source = self.source.clone();
        let cancelled = self.cancelled.clone();
        let work = Box::new(move || {
            if cancelled.load(std::sync::atomic::Ordering::Acquire) || weak.strong_count() == 0 {
                return;
            }
            let frame = source.artwork(PictureContext {
                dark,
                high_contrast: false,
                size: (f64::from(width), f64::from(height)),
                playback,
            });
            if cancelled.load(std::sync::atomic::Ordering::Acquire) {
                return;
            }
            let timing = frame
                .as_ref()
                .map(|frame| (frame.duration_ms, frame.loop_ms, frame.frame_ms.max(1)));
            let image = frame
                .and_then(|frame| frame.raster(pixel_width, pixel_height))
                .map(|pixels| {
                    iced::widget::image::Handle::from_rgba(
                        pixels.width as u32,
                        pixels.height as u32,
                        pixels.rgba,
                    )
                });
            if !cancelled.load(std::sync::atomic::Ordering::Acquire)
                && let Some(cache) = weak.upgrade()
            {
                let mut cache = cache.lock().unwrap();
                cache.pending = false;
                cache.timing = timing.or(cache.timing);
                cache.image = image.map(|image| (dark, width, height, playback, image));
            }
        });
        if WORKER.try_send(work).is_err() {
            cache.pending = false;
        }
    }

    #[cfg(test)]
    pub(crate) fn prepare_for_snapshot(
        &self,
        dark: bool,
        width: u32,
        height: u32,
        elapsed: std::time::Duration,
    ) {
        self.prepare_at(dark, width, height, elapsed);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while self.cache.lock().unwrap().pending {
            assert!(
                std::time::Instant::now() < deadline,
                "picture preparation timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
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
        _elapsed: std::time::Duration,
    ) -> Option<iced::widget::image::Handle> {
        self.cache
            .lock()
            .unwrap()
            .image
            .as_ref()
            .filter(|(d, w, h, _, _)| (*d, *w, *h) == (dark, width, height))
            .map(|(_, _, _, _, image)| image.clone())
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
