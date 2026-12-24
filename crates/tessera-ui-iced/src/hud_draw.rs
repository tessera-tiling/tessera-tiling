// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing the HUD card: its geometry (the two-pass [`fit_card`] the core
//! defines) and its iced widget tree, thumbnail tiles included.

use std::time::Duration;

use iced::mouse;
use iced::widget::canvas::{self, Frame, LineDash, Stroke};
use iced::widget::{container, row};
use iced::{Color, Element, Length, Point, Size, alignment};

use tessera_core::geometry::Rect;
use tessera_ui::hud::{HudCard, HudColor, HudTimeline, fit_card};
use tessera_ui::toolkit::component::{Level, Miniature, MiniaturePiece};
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::ColorSpec;
use tessera_ui::toolkit::paint::{RectF, paint_level_sign};

use crate::picture::FramePainter;
use crate::shell::HudView;
use crate::surface_draw::words;

/// The measured text block: the widest wrapped line and the stacked height.
#[derive(Clone, Copy)]
struct TextMeasure {
    width: u32,
    height: u32,
}

/// `content` as the card draws it in a room `room` wide.
fn measure(content: &str, size: u32, weight: Weight, room: u32) -> TextMeasure {
    let shaped = crate::preferences::shaped_in(font(weight), content, room as f32, size as f32);
    TextMeasure {
        width: shaped.width.ceil() as u32,
        height: shaped.height.ceil() as u32,
    }
}

/// The card's rectangle in `work`, or `None` when the core says it does not fit.
pub(crate) fn card_geometry(view: &HudView, work: Rect) -> Option<Rect> {
    let text = text_size(view, text_room(view, work));
    let thumbnail = view.thumbnail.is_some();
    fit_card(&view.card, work, thumbnail, Some((text.width, text.height))).card
}

/// How wide a line of the card may be in `work`.
fn text_room(view: &HudView, work: Rect) -> u32 {
    fit_card(&view.card, work, view.thumbnail.is_some(), None).text_room
}

/// The lines and the buttons of the card in lines `room` wide.
fn text_size(view: &HudView, room: u32) -> TextMeasure {
    let card = &view.card;
    let sign = view.sign.map_or(0, |_| card.sign + card.sign_gap);
    let mut title = measure(
        &view.title,
        card.title_font_size,
        card.title_font_weight,
        room.saturating_sub(sign),
    );
    title.width += sign;
    let detail = view
        .detail
        .as_deref()
        .map(|detail| measure(detail, card.detail_font_size, card.detail_font_weight, room));
    let width = title.width.max(detail.map_or(0, |detail| detail.width));
    let height = match detail {
        Some(detail) => title.height + card.spacing + detail.height,
        None => title.height,
    };
    let width = view.labels.iter().fold(width, |w, label| {
        w.max(measure(label, card.title_font_size, Weight::Regular, room).width + 32)
    });
    TextMeasure {
        width,
        height: height + view.labels.len() as u32 * (card.spacing + button_height(card)),
    }
}

/// Where the sign starts in the first line of the title.
fn sign_top(card: &HudCard) -> f64 {
    let line = measure("X", card.title_font_size, card.title_font_weight, u32::MAX);
    card.sign_top(f64::from(line.height)).max(0.0)
}

/// How tall each button of the card is.
fn button_height(card: &HudCard) -> u32 {
    card.title_font_size * 2 + 12
}

/// The card's opacity `age` after it was shown: the core timeline's, held until the shell's
/// own deadline hides the card.
pub(crate) fn card_alpha(view: &HudView, age: Duration) -> f32 {
    let mut timeline = HudTimeline::new(view.card, Duration::MAX);
    timeline.set_reduced_motion(view.reduced_motion);
    timeline.trigger();
    timeline.advance(age);
    timeline.opacity() as f32
}

/// The card as widgets: title and detail stacked beside the thumbnail, all on
/// the card's own look, for a card that stands in `work`. `age` drives the fade-in the card declares.
pub(crate) fn card_element<M: Clone + 'static>(
    view: &HudView,
    work: Rect,
    age: Duration,
    press: impl Fn(usize) -> M,
) -> Element<'static, M> {
    let card = view.card;
    let alpha = card_alpha(view, age);

    let mut lines = iced::widget::Column::new().spacing(card.spacing as f32);
    if !view.title.is_empty() {
        let title = words(view.title.clone())
            .size(card.title_font_size)
            .color(color(card.text, alpha))
            .font(font(card.title_font_weight));
        lines = match view.sign {
            // shortcut: iced has no indent for one line, so a second line of the title starts
            // under the first word; upgrade when its paragraphs take one.
            Some(level) => lines.push(
                row![
                    container(square(card.sign, Sign { level, card, alpha }))
                        .padding(iced::Padding::ZERO.top(sign_top(&card) as f32)),
                    title
                ]
                .spacing(card.sign_gap as f32),
            ),
            None => lines.push(title),
        };
    }
    if let Some(detail) = &view.detail {
        lines = lines.push(
            words(detail.clone())
                .size(card.detail_font_size)
                .color(color(card.detail, alpha))
                .font(font(card.detail_font_weight)),
        );
    }
    // Keep primary and secondary after one text group even as detail comes and goes.
    if !view.labels.is_empty() {
        lines = iced::widget::Column::new()
            .spacing(card.spacing as f32)
            .push(lines);
    }
    for (index, label) in view.labels.iter().enumerate() {
        lines = lines.push(
            iced::widget::button(words(label.clone()).size(card.title_font_size))
                .width(Length::Fill)
                .height(button_height(&card) as f32)
                .style(iced::widget::button::secondary)
                .on_press(press(index)),
        );
    }
    let mut content: Element<'static, M> = lines.width(Length::Fill).into();
    if let Some(miniature) = &view.thumbnail {
        let tiles: Element<'static, M> = canvas::Canvas::new(Tiles {
            miniature: miniature.clone(),
            card,
            alpha,
        })
        .width(Length::Fixed(card.thumbnail_width as f32))
        .height(Length::Fixed(card.thumbnail_height() as f32))
        .into();
        content = row![tiles, content]
            .spacing(card.spacing as f32)
            .align_y(alignment::Vertical::Center)
            .into();
    } else {
        let text = text_size(view, text_room(view, work));
        content = row![square(card.mark, Mark { alpha }), content]
            .spacing(card.spacing as f32)
            .align_y(if card.mark_at_top(text.height) {
                alignment::Vertical::Top
            } else {
                alignment::Vertical::Center
            })
            .into();
    }

    let body = container(content)
        .padding(iced::Padding {
            top: card.padding_top as f32,
            right: card.padding_right as f32,
            bottom: card.padding_bottom as f32,
            left: card.padding_left as f32,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| card_style(&card, alpha));
    if view.thumbnail.is_none() {
        return body.into();
    }
    // The mark stands out of the top left corner of the thumbnail, which is in the middle of the
    // card's height.
    let out = card.thumbnail_mark_offset;
    let corner = container(square(card.thumbnail_mark, Mark { alpha }))
        .height(Length::Fixed((card.thumbnail_height() + 2 * out) as f32));
    iced::widget::stack![
        body,
        container(corner)
            .padding(iced::Padding::ZERO.left(card.padding_left.saturating_sub(out) as f32))
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center),
    ]
    .into()
}

/// A square of the card that `program` paints.
pub(crate) fn square<M: 'static>(
    side: u32,
    program: impl canvas::Program<M> + 'static,
) -> Element<'static, M> {
    canvas::Canvas::new(program)
        .width(Length::Fixed(side as f32))
        .height(Length::Fixed(side as f32))
        .into()
}

/// The icon of Tessera, as the tray shows it.
/// shortcut: one rectangle for each pixel of the raster, upgrade when iced draws images here.
pub(crate) struct Mark {
    pub(crate) alpha: f32,
}

impl<Message> canvas::Program<Message> for Mark {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let rasters = tessera_ui::tray::icon_rgba(tessera_ui::tray::TrayIcon::Enabled);
        let mut sizes = tessera_ui::tray::ICON_SIZES.into_iter().zip(rasters);
        let raster = sizes.clone().find(|(size, _)| *size as f32 >= bounds.width);
        let Some((size, pixels)) = raster.or_else(|| sizes.next_back()) else {
            return Vec::new();
        };
        let step = bounds.width / size as f32;
        // Each square reaches under its neighbour: on a scale like 1.25 their soft edges would let
        // the card through as thin lines.
        let side = step + 0.5;
        for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let index = index as u32;
            if pixel[3] > 0 {
                frame.fill_rectangle(
                    Point::new((index % size) as f32 * step, (index / size) as f32 * step),
                    Size::new(side, side),
                    Color::from_rgba8(
                        pixel[0],
                        pixel[1],
                        pixel[2],
                        f32::from(pixel[3]) / 255.0 * self.alpha,
                    ),
                );
            }
        }
        vec![frame.into_geometry()]
    }
}

/// The sign of a warning or of a failure, as the core paints it.
struct Sign {
    level: Level,
    card: HudCard,
    alpha: f32,
}

impl<Message> canvas::Program<Message> for Sign {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let place = RectF {
            x: 0.0,
            y: 0.0,
            width: f64::from(bounds.width),
            height: f64::from(bounds.height),
        };
        let mut painter = FramePainter { frame: &mut frame };
        paint_level_sign(&mut painter, &self.card, self.level, place, &|spec| {
            let mut color = spec.resolve(true);
            color.alpha_percent = (f32::from(color.alpha_percent) * self.alpha) as u8;
            color
        });
        vec![frame.into_geometry()]
    }
}

fn card_style(card: &HudCard, alpha: f32) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(color(card.background, alpha))),
        text_color: Some(color(card.text, alpha)),
        border: iced::border::Border {
            color: color(card.text, alpha),
            width: card.border_width as f32,
            radius: iced::border::Radius::new(card.radius as f32),
        },
        shadow: iced::Shadow {
            color: color_hud(card.shadow, alpha),
            offset: iced::Vector::new(0.0, card.shadow_offset_y as f32),
            blur_radius: card.shadow_blur as f32,
        },
        snap: false,
    }
}

fn font(weight: Weight) -> iced::Font {
    iced::Font {
        weight: match weight {
            Weight::Regular => iced::font::Weight::Normal,
            Weight::Medium => iced::font::Weight::Medium,
            Weight::Semibold => iced::font::Weight::Semibold,
            Weight::Heading | Weight::Bold => iced::font::Weight::Bold,
        },
        ..crate::surface_draw::FONT
    }
}

/// The role as the HUD draws it: dark, as the Qt provider resolves it.
fn color(spec: ColorSpec, alpha: f32) -> Color {
    color_hud(spec.resolve(true), alpha)
}

fn color_hud(hud: HudColor, alpha: f32) -> Color {
    Color::from_rgba8(
        hud.red,
        hud.green,
        hud.blue,
        f32::from(hud.alpha_percent) / 100.0 * alpha,
    )
}

/// The thumbnail: the miniature's tiles, dashed when floating, plus the
/// hidden count.
struct Tiles {
    miniature: Miniature,
    card: HudCard,
    alpha: f32,
}

impl<Message> canvas::Program<Message> for Tiles {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let card = &self.card;
        frame.fill_rectangle(
            Point::ORIGIN,
            bounds.size(),
            color(card.thumbnail_background, self.alpha),
        );
        for piece in &self.miniature.tiled {
            self.tile(&mut frame, bounds, piece, false);
        }
        for piece in &self.miniature.floating {
            self.tile(&mut frame, bounds, piece, true);
        }
        if self.miniature.hidden > 0 {
            let badge = format!("+{}", self.miniature.hidden);
            frame.fill_text(canvas::Text {
                content: badge,
                position: Point::new(bounds.width - 4.0, bounds.height - 4.0),
                color: color(card.text, self.alpha),
                size: 10.0.into(),
                align_x: alignment::Horizontal::Right.into(),
                align_y: alignment::Vertical::Bottom,
                ..canvas::Text::default()
            });
        }
        vec![frame.into_geometry()]
    }
}

impl Tiles {
    fn tile(
        &self,
        frame: &mut Frame,
        bounds: iced::Rectangle,
        piece: &MiniaturePiece,
        floating: bool,
    ) {
        let card = &self.card;
        let rect = &piece.rect;
        let origin = Point::new(
            bounds.x + (rect.x * f64::from(bounds.width)) as f32,
            bounds.y + (rect.y * f64::from(bounds.height)) as f32,
        );
        let size = Size::new(
            (rect.width * f64::from(bounds.width)) as f32,
            (rect.height * f64::from(bounds.height)) as f32,
        );
        let path = canvas::Path::rounded_rectangle(
            origin,
            size,
            iced::border::Radius::new(card.tile_radius as f32),
        );
        let fill = if piece.main {
            card.main_tile
        } else {
            card.tile_fill
        };
        frame.fill(&path, color(fill, self.alpha));
        let dash = [card.floating_tile_dash.0, card.floating_tile_dash.1];
        let stroke = Stroke {
            width: card.tile_border_width,
            style: canvas::Style::Solid(color(card.tile_border, self.alpha)),
            line_dash: if floating {
                LineDash {
                    segments: &dash,
                    offset: 0,
                }
            } else {
                LineDash::default()
            },
            ..Stroke::default()
        };
        frame.stroke(&path, stroke);
        if !piece.letter.is_empty() {
            frame.fill_text(canvas::Text {
                content: piece.letter.clone(),
                position: Point::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0),
                color: color(card.text, self.alpha),
                size: (size.width.min(size.height) * 0.5).clamp(8.0, 18.0).into(),
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }
    }
}

mod accessibility;

#[cfg(test)]
mod tests;
