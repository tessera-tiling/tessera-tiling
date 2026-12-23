// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing the HUD card: its geometry (the two-pass [`fit_card`] the core
//! defines) and its iced widget tree, thumbnail tiles included.
//! shortcut: the Qt provider wraps and measures the text exactly; here the
//! measure is `0.55 × size` per character and `1.25 × size` per line, upgrade
//! when a card wraps visibly wrong.

use std::time::Duration;

use iced::mouse;
use iced::widget::canvas::{self, Frame, LineDash, Stroke};
use iced::widget::{container, row, text};
use iced::{Color, Element, Length, Point, Size, alignment};

use tessera_core::geometry::Rect;
use tessera_ui::hud::{HudCard, HudColor, HudTimeline, fit_card};
use tessera_ui::toolkit::component::{Miniature, MiniaturePiece};
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::ColorSpec;

use crate::shell::HudView;

/// How wide one character of body text is, as a share of its size.
const CHAR_ADVANCE: f64 = 0.55;
/// How tall one line of text is, as a share of its size.
const LINE_HEIGHT: f64 = 1.25;

/// The measured text block: the widest wrapped line and the stacked height.
#[derive(Clone, Copy)]
struct TextMeasure {
    width: u32,
    height: u32,
}

fn measure(content: &str, size: u32, room: u32) -> TextMeasure {
    let size = f64::from(size);
    let advance = CHAR_ADVANCE * size;
    let per_line = ((f64::from(room) / advance).floor() as usize).max(1);
    let mut lines = 0u32;
    let mut widest = 0f64;
    for paragraph in content.split('\n') {
        let chars = paragraph.chars().count().max(1);
        let paragraph_lines = chars.div_ceil(per_line) as u32;
        lines += paragraph_lines;
        widest = widest
            .min(f64::from(room))
            .max((chars.min(per_line) as f64 * advance).min(f64::from(room)));
    }
    TextMeasure {
        width: widest.ceil() as u32,
        height: (f64::from(lines.max(1)) * LINE_HEIGHT * size).ceil() as u32,
    }
}

/// The card's rectangle in `work`, or `None` when the core says it does not fit.
pub(crate) fn card_geometry(view: &HudView, work: Rect) -> Option<Rect> {
    let card = &view.card;
    let thumbnail = view.thumbnail.is_some();
    let first = fit_card(card, work, thumbnail, None);
    let title = measure(&view.title, card.title_font_size, first.text_room);
    let detail = view
        .detail
        .as_deref()
        .map(|detail| measure(detail, card.detail_font_size, first.text_room));
    let width = title.width.max(detail.map_or(0, |detail| detail.width));
    let height = match detail {
        Some(detail) => title.height + card.spacing + detail.height,
        None => title.height,
    };
    let width = view.labels.iter().fold(width, |w, label| {
        w.max(measure(label, card.title_font_size, first.text_room).width + 32)
    });
    let height = height + view.labels.len() as u32 * (card.spacing + card.title_font_size * 2 + 12);
    fit_card(card, work, thumbnail, Some((width, height))).card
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
        lines = lines.push(
            text(view.title.clone())
                .size(card.title_font_size)
                .color(color(card.text, alpha))
                .font(font(card.title_font_weight)),
        );
    }
    if let Some(detail) = &view.detail {
        lines = lines.push(
            text(detail.clone())
                .size(card.detail_font_size)
                .color(color(card.detail, alpha))
                .font(font(card.detail_font_weight)),
        );
    }
    for (index, label) in view.labels.iter().enumerate() {
        let style = if view.focus == Some(index) {
            iced::widget::button::primary
        } else {
            iced::widget::button::secondary
        };
        lines = lines.push(
            iced::widget::button(text(label.clone()).size(card.title_font_size))
                .width(Length::Fill)
                .height((card.title_font_size * 2 + 12) as f32)
                .style(style)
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
    }

    container(content)
        .padding(iced::Padding {
            top: card.padding_top as f32,
            right: card.padding_right as f32,
            bottom: card.padding_bottom as f32,
            left: card.padding_left as f32,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| card_style(&card, alpha))
        .into()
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

#[derive(Clone, Copy, Debug)]
pub(crate) enum CardInput {
    Next(bool),
    Press,
    Focus(usize),
    Click(usize),
}

pub(crate) fn key(event: iced::Event) -> Option<CardInput> {
    use iced::keyboard::{Event, Key, key::Named};
    let iced::Event::Keyboard(Event::KeyPressed {
        key: Key::Named(key),
        modifiers,
        ..
    }) = event
    else {
        return None;
    };
    match key {
        Named::Tab => Some(CardInput::Next(modifiers.shift())),
        Named::Space | Named::Enter => Some(CardInput::Press),
        _ => None,
    }
}

impl HudView {
    pub(crate) fn accessibility(&self) -> accesskit::TreeUpdate {
        use crate::a11y::ROOT;
        use accesskit::{Action, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
        let mut root = Node::new(Role::Window);
        root.set_label(self.title.clone());
        if self.speak {
            root.set_live(accesskit::Live::Polite);
        }
        let mut nodes = Vec::new();
        for (index, label) in self.labels.iter().enumerate() {
            let mut button = Node::new(Role::Button);
            button.set_label(label.clone());
            button.add_action(Action::Click);
            button.add_action(Action::Focus);
            nodes.push((NodeId(index as u64 + 1), button));
        }
        root.set_children(nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        nodes.insert(0, (ROOT, root));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: self.focus.map_or(ROOT, |i| NodeId(i as u64 + 1)),
        }
    }

    pub(crate) fn input(&mut self, window: iced::window::Id, input: CardInput) {
        let count = self.labels.len();
        if count == 0 {
            return;
        }
        match input {
            CardInput::Next(back) => {
                self.focus = Some(match self.focus {
                    Some(i) if back => (i + count - 1) % count,
                    Some(i) => (i + 1) % count,
                    None if back => count - 1,
                    None => 0,
                })
            }
            CardInput::Focus(i) if i < count => self.focus = Some(i),
            CardInput::Click(i) => {
                self.press.activate_button(i);
                return;
            }
            CardInput::Press => {
                if let Some(i) = self.focus {
                    self.press.activate_button(i);
                }
                return;
            }
            _ => return,
        }
        crate::a11y::adapter::update_focused(window, self.accessibility());
    }
    pub(crate) fn request(&mut self, window: iced::window::Id, request: accesskit::ActionRequest) {
        let Some(index) = request.target_node.0.checked_sub(1) else {
            return;
        };
        let input = match request.action {
            accesskit::Action::Focus => CardInput::Focus(index as usize),
            accesskit::Action::Click => CardInput::Click(index as usize),
            _ => return,
        };
        self.input(window, input);
    }
}

#[cfg(test)]
mod tests {
    use tessera_ui::hud::HUD_CARD;

    use super::*;

    fn view(title: &str, detail: Option<&str>) -> HudView {
        HudView {
            labels: vec![],
            speak: true,
            focus: None,
            reduced_motion: false,
            press: Default::default(),
            title: title.to_string(),
            detail: detail.map(str::to_string),
            thumbnail: None,
            card: HUD_CARD,
        }
    }

    /// The thumbnail leads the card and the lines follow it, in the order of the core's HUD tree.
    #[test]
    fn the_thumbnail_stands_before_the_lines() {
        use iced::advanced::layout::{self, Layout};
        use iced::advanced::renderer::Headless as _;
        use iced::advanced::widget::Tree;
        use tessera_core::layout::LayoutId;

        let renderer = iced::futures::executor::block_on(iced::Renderer::new(
            crate::surface_draw::FONT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("tiny-skia lays out without a display");
        let view = HudView {
            thumbnail: Some(Miniature {
                layout: LayoutId::Tall,
                tiled: Vec::new(),
                floating: Vec::new(),
                hidden: 0,
                picture_aspect: None,
            }),
            ..view("Main on left", Some("Work"))
        };
        let mut card: Element<'_, ()> = card_element(&view, Duration::from_secs(1), |_| ());
        let mut tree = Tree::new(&card);
        let node = card.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(400.0, 120.0)),
        );
        let content = Layout::new(&node)
            .children()
            .next()
            .expect("the card holds its row");
        let [first, second]: [_; 2] = content
            .children()
            .map(|part| part.bounds())
            .collect::<Vec<_>>()
            .try_into()
            .expect("the thumbnail and the lines");
        assert_eq!(first.width, HUD_CARD.thumbnail_width as f32, "{first:?}");
        assert!(first.x < second.x, "{first:?} before {second:?}");
    }

    /// The card fades in frame by frame on the core timeline and then holds fully opaque.
    #[test]
    fn the_card_fades_in_on_the_core_timeline() {
        let frame = Duration::from_millis(16);
        let mut reference = HudTimeline::new(HUD_CARD, Duration::from_secs(60));
        reference.trigger();
        for step in 0..=HUD_CARD.fade_in_ms / 16 + 4 {
            let shown = f64::from(card_alpha(&view("Layout", None), frame * step));
            assert!(
                (shown - reference.opacity()).abs() <= 1.0 / 255.0,
                "frame {step}: the card shows {shown}, the core timeline {}",
                reference.opacity()
            );
            reference.advance(frame);
        }
        assert_eq!(
            card_alpha(&view("Layout", None), Duration::from_secs(30)),
            1.0
        );
    }

    /// The card sits inside the work area the session hands it, and the core's
    /// refusal to fit is carried through as `None`.
    #[test]
    fn card_geometry_stays_inside_the_work_area() {
        let work = Rect::new(0, 0, 800, 600).expect("rect");
        let rect = card_geometry(&view("Layout one", Some("Desk · 2 windows")), work)
            .expect("the card fits an 800×600 work area");
        assert!(
            rect.x() >= 0 && rect.y() >= 0,
            "the card starts inside the work area"
        );
        assert!(
            i64::from(rect.x()) + i64::from(rect.width()) <= 800
                && i64::from(rect.y()) + i64::from(rect.height()) <= 600,
            "the card ends inside the work area"
        );
        assert!(
            card_geometry(
                &view("Layout one", None),
                Rect::new(0, 0, 2, 2).expect("rect")
            )
            .is_none(),
            "a 2×2 corner fits no card"
        );
    }

    /// The second line makes the card taller than the title alone.
    #[test]
    fn card_geometry_grows_for_the_detail_line() {
        let work = Rect::new(0, 0, 800, 600).expect("rect");
        let title_only = card_geometry(&view("Layout one", None), work).expect("fits");
        let with_detail =
            card_geometry(&view("Layout one", Some("Desk · 2 windows")), work).expect("fits");
        assert!(
            with_detail.height() > title_only.height(),
            "the detail line stacks below the title"
        );
    }
}
