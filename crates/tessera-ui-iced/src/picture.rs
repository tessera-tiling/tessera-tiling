// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral artwork rasterized for iced and the shortcuts panel painter.

use iced::widget::canvas::{self, Frame, Path, Stroke, Text};
use iced::{Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};
use tessera_ui::preview::PictureWeights;
use tessera_ui::preview::artwork::PictureReservation;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::paint::{PointF, RectF, Rgba, VectorPainter};

struct ReservedPixels {
    pixels: Vec<u8>,
    _reservation: PictureReservation,
}

impl AsRef<[u8]> for ReservedPixels {
    fn as_ref(&self) -> &[u8] {
        &self.pixels
    }
}

fn image_with_reservation(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    reservation: PictureReservation,
) -> iced::widget::image::Handle {
    let bytes = iced::advanced::graphics::core::Bytes::from_owner(ReservedPixels {
        pixels,
        _reservation: reservation,
    });
    iced::widget::image::Handle::from_rgba(width, height, bytes)
}

mod playback;
pub(crate) use playback::Picture;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_raster_matches_the_window_scale() {
        use std::rc::Rc;
        use tessera_ui::toolkit::component::{NodeKind, TreeNode};
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::Rect;
        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child("picture"),
            NodeKind::Diagram,
        )
        .with_diagram(tessera_ui::preferences::diagram::RowDiagram::SwapOnDrag.geometry());
        let node = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 72,
                height: 48,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            Rc::new(tessera_ui::toolkit::drawn::DrawnValues::DEFAULT),
        );
        let picture = Picture::new(&node);
        picture.prepare_for_snapshot(false, 72, 48, 1.0, std::time::Duration::ZERO);
        let iced::widget::image::Handle::Rgba { width, height, .. } =
            picture.image(false, 72, 48).unwrap()
        else {
            panic!("expected RGBA image")
        };
        assert_eq!((width, height), (72, 48));
        for (scale, expected) in [(1.5, (108, 72)), (2.0, (144, 96)), (1.0, (72, 48))] {
            picture.prepare_for_snapshot(false, 72, 48, scale, std::time::Duration::ZERO);
            let iced::widget::image::Handle::Rgba { width, height, .. } =
                picture.image(false, 72, 48).unwrap()
            else {
                panic!("expected RGBA image")
            };
            assert_eq!((width, height), expected);
        }
    }
    #[test]
    fn cloned_image_keeps_its_raster_reservation() {
        use tessera_ui::preview::artwork::PictureBudget;
        let budget = PictureBudget::new(4);
        let reservation = budget.reserve_raster(1, 1, 1).unwrap();
        let image = image_with_reservation(1, 1, vec![0; 4], reservation);
        let retained = image.clone();
        drop(image);
        assert!(budget.reserve(1).is_none());
        drop(retained);
        assert!(budget.reserve(4).is_some());
    }
}
