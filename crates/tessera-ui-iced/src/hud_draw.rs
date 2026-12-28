// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing the HUD card: its geometry (the two-pass [`fit_card`] the core
//! defines) and its iced widget tree, thumbnail tiles included.

use std::sync::LazyLock;
use std::time::Duration;

use iced::mouse;
use iced::widget::canvas::{self, Frame, LineDash, Stroke};
use iced::widget::{button, container, image, row};
use iced::{Color, Element, Length, Point, Size, alignment};

use tessera_core::geometry::Rect;
use tessera_i18n::TextDirection;
use tessera_ui::hud::{
    BADGE, BADGE_RGBA, BADGE_RGBA_SIDE, HUD_BUTTON, HudCard, HudColor, HudTimeline, fit_card,
};
use tessera_ui::preview::{
    TileDashing, hud_card_tile_fill, hud_miniature_badge, hud_tile_letter_size,
    miniature_paint_order,
};
use tessera_ui::toolkit::component::{Level, Miniature, MiniaturePiece};
use tessera_ui::toolkit::drawn::DrawnValues;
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
    if view.comparison.is_some() {
        tessera_ui::hud::fit_swap_card(&view.card, work, Some(text.height)).card
    } else {
        fit_card(
            &view.card,
            work,
            view.thumbnail.is_some(),
            Some((text.width, text.height)),
        )
        .card
    }
}

/// How wide a line of the card may be in `work`.
fn text_room(view: &HudView, work: Rect) -> u32 {
    if view.comparison.is_some() {
        tessera_ui::hud::fit_swap_card(&view.card, work, None).text_room
    } else {
        fit_card(&view.card, work, view.thumbnail.is_some(), None).text_room
    }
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
    let width = view
        .labels
        .iter()
        .fold(width, |w, label| w.max(button_width(label, room)));
    let comparison = view
        .comparison
        .as_ref()
        .filter(|comparison| comparison.frames.is_some())
        .and_then(|comparison| {
            let width = tessera_ui::hud::swap_picture_width(room)?;
            let picture = (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
            let captions = comparison
                .captions
                .iter()
                .map(|text| {
                    measure(text, card.detail_font_size, card.detail_font_weight, width).height
                })
                .max()
                .unwrap_or(0);
            let names = comparison
                .names
                .iter()
                .map(|text| {
                    measure(text, card.title_font_size, card.title_font_weight, width).height
                })
                .max()
                .unwrap_or(0);
            Some(picture + captions + names + card.spacing)
        })
        .unwrap_or(0);
    TextMeasure {
        width,
        height: height + comparison + view.labels.len() as u32 * (card.spacing + HUD_BUTTON.height),
    }
}

/// How wide the button with `label` is in lines `room` wide.
fn button_width(label: &str, room: u32) -> u32 {
    let label = measure(label, HUD_BUTTON.font_size, HUD_BUTTON.font_weight, room);
    HUD_BUTTON.width(label.width, room)
}

/// Where the sign starts in the first line of the title.
fn sign_top(card: &HudCard) -> f64 {
    let line = measure("X", card.title_font_size, card.title_font_weight, u32::MAX);
    card.sign_top(f64::from(line.height)).max(0.0)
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
/// the card's own look. `age` drives the fade-in the card declares.
pub(crate) fn card_element<M: Clone + 'static>(
    view: &HudView,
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
                        .id(SIGN)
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
    if let Some(comparison) = &view.comparison
        && let Some(frames) = &comparison.frames
    {
        let mut clock = tessera_ui::hud::SwapContentTimeline::new(view.reduced_motion);
        clock.advance(age);
        let pair = frames.at(clock.elapsed_ms()).clone();
        let captions = comparison.captions.clone();
        let names = comparison.names.clone();
        let direction = view.direction;
        lines = lines.push(iced::widget::responsive(move |size| {
            let width = ((size.width
                - tessera_ui::hud::SWAP_ARROW_WIDTH as f32
                - 2.0 * tessera_ui::hud::SWAP_PICTURE_GAP as f32)
                / 2.0)
                .max(0.0);
            let column = |index: usize| {
                iced::widget::column![
                    image(pair[index].clone())
                        .width(width)
                        .height(width * tessera_ui::hud::SWAP_PICTURE_ASPECT as f32)
                        .opacity(alpha),
                    words(captions[index].clone())
                        .size(card.detail_font_size)
                        .color(color(card.detail, alpha))
                        .font(font(card.detail_font_weight)),
                    words(names[index].clone())
                        .size(card.title_font_size)
                        .color(color(card.text, alpha))
                        .font(font(card.title_font_weight)),
                ]
                .width(width)
            };
            let order = if direction == TextDirection::Rtl {
                [1, 0]
            } else {
                [0, 1]
            };
            row![
                column(order[0]),
                container(
                    words(tessera_ui::hud::swap_arrow(direction)).color(color(card.detail, alpha))
                )
                .width(tessera_ui::hud::SWAP_ARROW_WIDTH as f32),
                column(order[1])
            ]
            .spacing(tessera_ui::hud::SWAP_PICTURE_GAP as f32)
            .into()
        }));
    }
    // Keep primary and secondary after one text group even as detail comes and goes.
    if !view.labels.is_empty() {
        lines = iced::widget::Column::new()
            .spacing(card.spacing as f32)
            .push(lines);
    }
    for (index, label) in view.labels.iter().enumerate() {
        lines = lines.push(
            button(
                words(label.clone())
                    .size(HUD_BUTTON.font_size)
                    .font(font(HUD_BUTTON.font_weight))
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center),
            )
            .height(HUD_BUTTON.height as f32)
            .padding([0.0, HUD_BUTTON.padding as f32])
            .style(move |_theme, status| button_style(&card, status, alpha))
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
        content = row![container(tiles).id(PICTURE), content]
            .spacing(card.spacing as f32)
            .align_y(alignment::Vertical::Center)
            .into();
    }

    container(content)
        .padding(if view.comparison.is_some() {
            iced::Padding {
                top: tessera_ui::hud::SWAP_CARD_PADDING_TOP as f32,
                right: tessera_ui::hud::SWAP_CARD_PADDING_X as f32,
                bottom: tessera_ui::hud::SWAP_CARD_PADDING_BOTTOM as f32,
                left: tessera_ui::hud::SWAP_CARD_PADDING_X as f32,
            }
        } else {
            iced::Padding {
                top: card.padding_top as f32,
                right: card.padding_right as f32,
                bottom: card.padding_bottom as f32,
                left: card.padding_left as f32,
            }
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| card_style(&card, alpha))
        .into()
}

/// The clear room a window keeps around the card: what the shadow reaches and, above, the badge
/// if that is more. A window without a see-through part has none.
pub(crate) fn room(card: &HudCard) -> iced::Padding {
    let badge = card.badge_room();
    if badge == 0 {
        return iced::Padding::ZERO;
    }
    let (blur, down) = (card.shadow_blur, card.shadow_offset_y);
    iced::Padding {
        top: blur.saturating_sub(down).max(badge) as f32,
        right: blur as f32,
        bottom: (blur + down) as f32,
        left: blur as f32,
    }
}

/// The part of `room` that the card's own window keeps: none where the badge has a window.
pub(crate) fn own_room(room: iced::Padding) -> iced::Padding {
    if crate::platform::OWN_BADGE {
        iced::Padding::ZERO
    } else {
        room
    }
}

/// `card` at `place` in its window, with the badge `mark` over it.
pub(crate) fn placed<'a, M: 'static>(
    card: Element<'a, M>,
    place: Rect,
    mark: Option<Rect>,
    alpha: f32,
) -> Element<'a, M> {
    iced::widget::stack![at(card, place, CARD), mark_on(mark, alpha)]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// What the window of a badge shows around a card that stands inside `room`: the card's `shadow`,
/// which leaves the card free, and the badge.
pub(crate) fn around<M: 'static>(
    card: HudCard,
    room: iced::Padding,
    direction: TextDirection,
    shadow: bool,
    alpha: f32,
) -> Element<'static, M> {
    iced::widget::responsive(move |size| {
        let place = Rect::new(
            room.left as i32,
            room.top as i32,
            (size.width - room.x()).max(0.) as u32,
            (size.height - room.y()).max(0.) as u32,
        );
        let mark = mark_on(place.and_then(|at| card.badge(at, direction)), alpha);
        let Some(place) = place.filter(|_| shadow) else {
            return mark;
        };
        let edge = container(iced::widget::Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_theme| container::Style {
                background: None,
                border: iced::Border::default().rounded(card.radius as f32),
                ..card_style(&card, alpha)
            });
        iced::widget::stack![at(edge.into(), place, CARD), mark].into()
    })
    .into()
}

/// The icon of Tessera. One handle: the renderer keeps its pixels by the handle's identity.
static ICON: LazyLock<image::Handle> =
    LazyLock::new(|| image::Handle::from_rgba(BADGE_RGBA_SIDE, BADGE_RGBA_SIDE, BADGE_RGBA));

/// The badge at `place` in its window, over its own shadow. It takes no press.
pub(crate) fn mark_on<M: 'static>(place: Option<Rect>, alpha: f32) -> Element<'static, M> {
    let Some(place) = place else {
        return iced::widget::Space::new().into();
    };
    let shadow: container::Container<'static, M> = container(iced::widget::Space::new())
        .width(BADGE.side as f32)
        .height(BADGE.side as f32)
        .style(move |_theme| container::Style {
            border: iced::Border::default().rounded(BADGE.radius as f32),
            shadow: iced::Shadow {
                color: color_hud(BADGE.shadow, alpha),
                offset: iced::Vector::new(0.0, BADGE.shadow_offset_y as f32),
                blur_radius: BADGE.shadow_blur as f32,
            },
            ..container::Style::default()
        });
    let tile = container(shadow).center(place.width() as f32);
    let image = image(ICON.clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .opacity(alpha);
    at(iced::widget::stack![tile, image].into(), place, MARK)
}

/// `content` in the rectangle `place` of its window.
fn at<'a, M: 'a>(content: Element<'a, M>, place: Rect, id: &'static str) -> Element<'a, M> {
    let part = container(content)
        .id(id)
        .width(place.width() as f32)
        .height(place.height() as f32);
    iced::widget::pin(part)
        .x(place.x() as f32)
        .y(place.y() as f32)
        .into()
}

/// The names of the parts of a card's window.
pub(crate) const CARD: &str = "hud-card";
pub(crate) const MARK: &str = "hud-mark";
pub(crate) const SIGN: &str = "hud-sign";
pub(crate) const PICTURE: &str = "hud-picture";

/// A square of the card that `program` paints.
fn square<M: 'static>(
    side: u32,
    program: impl canvas::Program<M> + 'static,
) -> Element<'static, M> {
    canvas::Canvas::new(program)
        .width(Length::Fixed(side as f32))
        .height(Length::Fixed(side as f32))
        .into()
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

fn button_style(card: &HudCard, status: button::Status, alpha: f32) -> button::Style {
    let fill = match status {
        button::Status::Hovered | button::Status::Pressed => HUD_BUTTON.hover,
        button::Status::Active | button::Status::Disabled => HUD_BUTTON.fill,
    };
    button::Style {
        background: Some(iced::Background::Color(color(fill, alpha))),
        text_color: color(HUD_BUTTON.text, alpha),
        border: iced::Border {
            color: color(card.text, alpha),
            width: card.border_width as f32,
            radius: iced::border::Radius::new(HUD_BUTTON.radius as f32),
        },
        ..button::Style::default()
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

pub(crate) fn font(weight: Weight) -> iced::Font {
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
        for (piece, dashed) in miniature_paint_order(&self.miniature, TileDashing::Explicit) {
            self.tile(&mut frame, bounds, piece, dashed);
        }
        if let Some(badge) = hud_miniature_badge(self.miniature.hidden, bounds.width, bounds.height)
        {
            frame.fill_text(canvas::Text {
                content: badge.text,
                position: Point::new(badge.x, badge.y),
                color: color(card.text, self.alpha),
                size: badge.text_size.into(),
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
        // The core gives the pieces in the units of its preview area.
        let area = DrawnValues::DEFAULT.preview.area;
        let (across, down) = (
            f64::from(bounds.width) / f64::from(area.width()),
            f64::from(bounds.height) / f64::from(area.height()),
        );
        let origin = Point::new((rect.x * across) as f32, (rect.y * down) as f32);
        let size = Size::new((rect.width * across) as f32, (rect.height * down) as f32);
        let path = canvas::Path::rounded_rectangle(
            origin,
            size,
            iced::border::Radius::new(card.tile_radius as f32),
        );
        let fill = hud_card_tile_fill(piece.main, card.main_tile, card.tile_fill);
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
                size: hud_tile_letter_size(size.width, size.height).into(),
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
#[cfg(test)]
pub(crate) use tests::Parts;
