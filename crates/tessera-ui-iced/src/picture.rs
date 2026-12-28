// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn pictures of the preferences surface: the mouse diagram, the layout and spacing
//! previews and the area miniatures. The core plans every shape (`diagram_plan`,
//! `picture_plan_settled`, `thumbnail_plan`) and paints it through `VectorPainter`; this module
//! is that painter over an iced canvas frame, so the picture is the core's, not this crate's.

use iced::widget::canvas::{self, Frame, Path, Stroke, Text};
use iced::{Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preferences::pages::previews::{diagram_plan, picture_plan_settled};
use tessera_ui::preview::{PicturePlan, PictureWeights, miniature_cells, thumbnail_plan};
use tessera_ui::toolkit::component::{Miniature, PreviewFrame};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::{ColorScheme, DefaultThemePalette};
use tessera_ui::toolkit::paint::{
    PointF, RectF, Rgba, VectorPainter, paint_area_miniature, paint_layout_preview,
    paint_mouse_diagram, paint_spacing_preview,
};

/// What a picture node shows, with the values it draws from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Picture {
    Diagram(DiagramGeometry),
    Preview(PreviewFrame),
    Miniature(Miniature),
}

/// A picture and what it needs to paint: the drawn values and the scheme.
pub(crate) struct PictureProgram {
    pub(crate) picture: Picture,
    pub(crate) drawn: std::sync::Arc<DrawnValues>,
    pub(crate) dark: bool,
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

/// Paints a plan of the core: the spacing screen, the area cells or the layout windows.
fn paint_plan(painter: &mut FramePainter<'_>, plan: &PicturePlan, drawn: &DrawnValues, dark: bool) {
    let palette = if dark {
        drawn.dark.preview
    } else {
        drawn.light.preview
    };
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    if plan.screen.is_some() {
        paint_spacing_preview(painter, plan, &palette, &DefaultThemePalette, scheme);
    } else if !plan.cells.is_empty() {
        paint_area_miniature(painter, plan, &palette);
    } else {
        paint_layout_preview(painter, plan, &palette);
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

impl<Message> canvas::Program<Message> for PictureProgram {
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
        let (width, height) = (f64::from(bounds.width), f64::from(bounds.height));
        let mut painter = FramePainter { frame: &mut frame };
        match &self.picture {
            Picture::Diagram(geometry) => {
                let plan = diagram_plan(geometry, &self.drawn, width, height, self.dark);
                paint_mouse_diagram(&mut painter, &plan.geometry, width, height, plan.stroke);
            }
            Picture::Preview(spec) => {
                if let Some(plan) = picture_plan_settled(spec, &self.drawn, width, height) {
                    paint_plan(&mut painter, &plan, &self.drawn, self.dark);
                }
            }
            Picture::Miniature(miniature) => {
                let plan = thumbnail_plan(
                    &miniature_cells(miniature),
                    miniature.hidden,
                    &self.drawn,
                    width,
                    height,
                    miniature.picture_aspect,
                );
                if let Some(plan) = plan {
                    paint_plan(&mut painter, &plan, &self.drawn, self.dark);
                }
            }
        }
        vec![frame.into_geometry()]
    }
}
