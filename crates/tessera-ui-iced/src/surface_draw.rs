// SPDX-License-Identifier: GPL-3.0-or-later
//! The generic painter of every non-HUD surface (preferences, dialogs, toasts).
//!
//! [`plan`] turns the mirror's resolved nodes of one surface into [`Item`]s at the frames
//! `layout::solve` gave them; [`element`] draws those items as iced widgets. Controls report
//! through [`Msg`], which [`crate::input::to_neutral`] already maps to the neutral event.
//! The accent is the active theme's (`Color::Accent`), never a value of this crate.
//! shortcut: nodes are drawn flat at their frames with stock iced widgets; native-grade
//! styling (cards, sidebar fills) comes when a session shows it is needed.

use iced::widget::{
    button, canvas, column, container, mouse_area, pick_list, pin, row, slider, stack, text,
    text_input, toggler,
};
use iced::{Color as Rgb, Element, Length, Theme};

use tessera_ui::preferences::pages::dialogs::FOOTER_KEY;
use tessera_ui::toolkit::drawn::IconTileValues;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::names::Color;

use crate::input::IcedInput;
use crate::picture::{Picture, PictureProgram};

mod icon;
pub(crate) use icon::TabIcon;
mod look;
pub(crate) use look::{
    BODY, CHECK_GAP, CHECK_SIDE, FONT, HEADING_ONE, HEADING_TWO, RADIO_GAP, RADIO_SIDE, pill,
    pill_text, role, theme,
};
mod notice;
use notice::notice_ink;
mod parts;
use parts::{keycap, title_bar, words};
mod plan;
pub(crate) use plan::{glyph, plan};
mod row_drag;
pub(crate) use row_drag::{Drag, Report, RowDrag, drop_line};

/// What one node draws as.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Widget {
    IconTile(TabIcon, IconTileValues),
    Label(String),
    /// A layout-cycle row the reader drags to reorder; it names itself with its own text.
    CycleRow(String),
    Switch(bool),
    /// A check box: a switch the core gives the check-box look. `caption` is the text beside the
    /// box, when the node itself carries it.
    Check {
        checked: bool,
        caption: Option<String>,
    },
    Slider {
        value: u32,
        low: u32,
        high: u32,
    },
    Choice {
        options: Vec<String>,
        selected: Option<usize>,
    },
    /// A field the reader types in, with the glyph the core gives it at its start and the room
    /// between the glyph and the text.
    Entry {
        value: String,
        icon: Option<(&'static str, u32)>,
    },
    Button(String),
    /// A navigation row: its section's icon before the label, `open` when it is the open
    /// section, in the sidebar row's drawn values.
    Tab {
        label: String,
        icon: Option<TabIcon>,
        open: bool,
        row: tessera_ui::toolkit::drawn::SidebarItemValues,
    },
    /// The bar across the top of the window: the window's title, `inset` from the start, over the
    /// sidebar fill, with a separator under it.
    TitleBar {
        title: String,
        inset: u32,
    },
    /// The heading of a group of rows, or a row's title; `at` is where the title stands in the
    /// frame and how wide it may run, when the core's frames place it.
    Group {
        title: String,
        at: Option<(u32, u32, u32)>,
    },
    /// A container (page, list, window): its children draw, it draws nothing.
    Container,
    /// A decorative line across its frame between rows.
    Rule,
    /// A container drawn as a filled, rounded surface in a theme role (card, sidebar): its
    /// children draw over it.
    Surface(Color),
    /// One option of a choice that shows its options as radio buttons.
    Radio {
        label: String,
        selected: bool,
    },
    /// A picture the core plans and this crate paints on a canvas.
    Picture(
        Picture,
        std::sync::Arc<tessera_ui::toolkit::drawn::DrawnValues>,
    ),
    /// A node kind the painter has no widget for: shown, never dropped.
    Placeholder(String),
}

/// One node at its frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub(crate) id: NodeId,
    pub(crate) frame: (u32, u32, u32, u32),
    pub(crate) widget: Widget,
    pub(crate) enabled: bool,
    pub(crate) style: Style,
    /// What an assistive technology reads of the node, as the core declares it.
    pub(crate) semantics: Semantics,
}

/// The core's accessibility semantics of a painted node: `role` is `None` for a backdrop or a
/// fill, which an assistive technology never sees.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Semantics {
    pub(crate) order: Option<usize>,
    pub(crate) role: Option<tessera_ui::toolkit::component::Role>,
    /// The core's accessible name, else the node's text.
    pub(crate) name: String,
    /// What a reader hears after the name: the unit, the notes and why the control is off.
    pub(crate) description: Option<String>,
    pub(crate) expanded: Option<bool>,
    pub(crate) selected: Option<bool>,
    pub(crate) live: Option<tessera_ui::toolkit::component::Live>,
}

/// Preserve paint stacking while keeping the core's traversal order.
pub(crate) fn set_order(items: &mut [Item], tree: &tessera_ui::toolkit::component::Tree) {
    let order: std::collections::HashMap<_, _> = tree
        .nodes()
        .enumerate()
        .map(|(index, node)| (&node.id, index))
        .collect();
    for item in items {
        item.semantics.order = order.get(&item.id).copied();
    }
}

impl Semantics {
    /// The semantics the core resolved for `node`.
    pub(crate) fn of(node: &ResolvedNode) -> Self {
        use tessera_ui::toolkit::component::{NodeKind, NodeState};
        let checked = match &node.state {
            NodeState::Checked(value) => Some(*value),
            _ => None,
        };
        Self {
            order: None,
            expanded: checked.filter(|_| node.kind == NodeKind::Fold),
            selected: checked.filter(|_| node.kind == NodeKind::Chip),
            // A separator is decorative: no assistive technology lists it.
            role: (node.kind != tessera_ui::toolkit::component::NodeKind::Separator)
                .then_some(node.role),
            name: node
                .accessible_name
                .clone()
                .or_else(|| node.text.clone())
                .unwrap_or_default(),
            description: node.description.clone(),
            live: node.live,
        }
    }
}

/// How an item's text is set beyond its widget: the ink role, the size and weight of a heading,
/// and what an empty choice says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Style {
    pub(crate) scrolls: bool,
    pub(crate) ink: Option<Color>,
    pub(crate) badge: Option<(
        tessera_ui::toolkit::drawn::NavBadgeValues,
        tessera_ui::toolkit::component::Level,
    )>,
    pub(crate) levels: Option<((Color, Color, Color), bool)>,
    /// Surface against which a notice glyph must retain graphical contrast.
    contrast_ground: Option<Color>,
    pub(crate) size: Option<f32>,
    pub(crate) bold: bool,
    pub(crate) monospace: bool,
    pub(crate) placeholder: Option<String>,
    /// A button with no frame of its own: a bare glyph or text.
    pub(crate) flat: bool,
    /// What fills a prominent button: the accent, or the colour of a failure when it destroys.
    pub(crate) fill: Option<Color>,
    pub(crate) wrap_answer: bool,
    /// The key cap a key hint draws in.
    pub(crate) keycap: Option<tessera_ui::toolkit::drawn::KeycapValues>,
}

/// A control's output for a node.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Msg(pub(crate) NodeId, pub(crate) IcedInput);

/// The surface a group, card or sidebar draws behind its rows: a card is iced's bordered box.
fn surface_style(theme: &Theme, fill: Color, dark: bool) -> container::Style {
    if fill == Color::Card {
        return container::bordered_box(theme);
    }
    container::Style {
        background: Some(role(fill, dark).into()),
        ..container::Style::default()
    }
}

pub(crate) fn button_style(
    style: &Style,
    theme: &Theme,
    status: button::Status,
    dark: bool,
) -> button::Style {
    if let Some(((track, fill, ink), on)) = style.levels {
        let mut level = button::secondary(theme, status);
        level.background = Some(role(if on { fill } else { track }, dark).into());
        level.text_color = role(if on { ink } else { Color::Text }, dark);
        return level;
    }
    // A destructive answer also carries the prominent button's OnAccent ink.
    if style.fill == Some(Color::Danger) {
        button::danger(theme, status)
    } else if style.fill == Some(Color::Accent) || style.ink == Some(Color::OnAccent) {
        accent_button(theme, status)
    } else if style.ink == Some(Color::OnSelection) {
        let mut pill = button::text(theme, status);
        pill.text_color = role(Color::OnSelection, dark);
        pill
    } else if style.flat {
        button::text(theme, status)
    } else {
        button::secondary(theme, status)
    }
}

pub(crate) fn accent_button(theme: &Theme, status: button::Status) -> button::Style {
    let [r, g, b, _] = theme.extended_palette().primary.base.color.into_rgba8();
    let ([r, g, b], [red, green, blue]) = tessera_ui::accent::accent_fill([r, g, b]);
    let mut style = button::primary(theme, status);
    if status != button::Status::Disabled {
        style.background = Some(Rgb::from_rgb8(r, g, b).into());
        style.text_color = Rgb::from_rgb8(red, green, blue);
    }
    style
}

/// A navigation row: plain text, tinted while its section is open.
fn tab_style(theme: &Theme, status: button::Status, open: bool, dark: bool) -> button::Style {
    let mut style = button::text(theme, status);
    if open {
        style.background = Some(role(Color::Selection, dark).into());
        style.text_color = role(Color::Text, dark);
        style.border = container::bordered_box(theme).border.width(0);
    }
    style
}

fn tile_style(tile: IconTileValues, dark: bool) -> container::Style {
    let color = |spec: tessera_ui::toolkit::names::ColorSpec| {
        let base = role(spec.role, dark);
        let Some(mix) = spec.mix else {
            return base;
        };
        let other = role(mix.with, dark);
        let blend = |a: f32, b: f32| a + (b - a) * f32::from(mix.percent) / 100.0;
        Rgb::from_rgb(
            blend(base.r, other.r),
            blend(base.g, other.g),
            blend(base.b, other.b),
        )
    };
    container::Style {
        background: Some(color(tile.fill).into()),
        text_color: Some(color(tile.ink)),
        // The fallback renderer keeps the same outline as other grounds in both themes.
        border: iced::Border {
            color: role(Color::Outline, dark),
            width: tile.edge as f32,
            radius: (tile.radius as f32).into(),
        },
        ..Default::default()
    }
}

fn control(item: &Item, dark: bool) -> Element<'_, Msg> {
    let id = item.id.clone();
    let on = item.enabled;
    match &item.widget {
        Widget::Label(content)
        | Widget::Group { title: content, .. }
        | Widget::CycleRow(content)
        | Widget::TitleBar { title: content, .. } => {
            let label = words(content.as_str()).size(item.style.size.unwrap_or(BODY));
            let mut label = label;
            if item.style.scrolls {
                return iced::widget::scrollable(label.width(Length::Fill))
                    .height(Length::Fill)
                    .into();
            }
            if item.style.monospace {
                label = label.font(iced::Font::MONOSPACE);
            } else if item.style.bold {
                label = label.font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..FONT
                });
            }
            if let Some((badge, level)) = item.style.badge {
                let ([r, g, b], [ir, ig, ib]) = badge.colors(level, dark);
                return container(label.color(Rgb::from_rgb8(ir, ig, ib)))
                    .center(Length::Fill)
                    .style(move |_| {
                        container::Style::default()
                            .background(Rgb::from_rgb8(r, g, b))
                            .border(
                                iced::Border::default()
                                    .rounded(f32::from(badge.pill.radius as u16)),
                            )
                    })
                    .into();
            }
            if let Some(ink) = item.style.ink {
                label = label.color(match item.style.contrast_ground {
                    Some(ground) => notice_ink(ink, ground, dark),
                    None => role(ink, dark),
                });
            }
            // A pill's text sits in the middle of its tint, inside the padding it was measured with.
            if item.style.ink == Some(Color::OnSelection) {
                return container(label).center(Length::Fill).into();
            }
            if let Some(cap) = item.style.keycap {
                return keycap(content, cap, dark);
            }
            match &item.widget {
                Widget::TitleBar { inset, .. } => title_bar(label, *inset, dark),
                Widget::Group {
                    at: Some((x, y, room)),
                    ..
                } => container(label.width(*room as f32))
                    .padding(iced::Padding::ZERO.left(*x as f32).top(*y as f32))
                    .into(),
                _ => label.into(),
            }
        }
        Widget::Container => iced::widget::space().into(),
        Widget::Rule => container(iced::widget::rule::horizontal(1))
            .center_y(Length::Fill)
            .into(),
        Widget::Surface(fill) => container(iced::widget::space())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |theme: &Theme| surface_style(theme, *fill, dark))
            .into(),
        Widget::Radio { label, selected } => {
            iced::widget::radio(label.as_str(), true, selected.then_some(true), move |on| {
                Msg(id.clone(), IcedInput::Toggle(on))
            })
            .size(RADIO_SIDE)
            .spacing(RADIO_GAP)
            .text_size(BODY)
            .text_shaping(text::Shaping::Advanced)
            .into()
        }
        Widget::Check { checked, caption } => {
            let mut check = iced::widget::checkbox(*checked)
                .size(CHECK_SIDE)
                .spacing(CHECK_GAP)
                .text_size(BODY)
                .text_shaping(text::Shaping::Advanced)
                .text_wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                .on_toggle_maybe(
                    on.then_some(move |value| Msg(id.clone(), IcedInput::Toggle(value))),
                );
            if let Some(caption) = caption {
                check = check.label(caption.as_str());
            }
            check.into()
        }
        Widget::Switch(checked) => toggler(*checked)
            .on_toggle_maybe(on.then_some(move |value| Msg(id.clone(), IcedInput::Toggle(value))))
            .into(),
        Widget::Slider { value, low, high } => {
            let (low, high) = (*low as f32, (*high).max(*low) as f32);
            row![
                slider(low..=high, *value as f32, move |value| {
                    Msg(id.clone(), IcedInput::Number(value.round() as u32))
                }),
                words(value.to_string()).size(BODY),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()
        }
        Widget::Choice { options, selected } => {
            let at = options.clone();
            let mut list = pick_list(
                options.clone(),
                selected.and_then(|at| options.get(at).cloned()),
                move |chosen: String| {
                    let index = at.iter().position(|option| *option == chosen).unwrap_or(0);
                    Msg(id.clone(), IcedInput::Choice(index))
                },
            );
            if let Some(hint) = &item.style.placeholder {
                list = list.placeholder(hint.as_str());
            }
            list.text_size(BODY).into()
        }
        Widget::Entry { value, icon } => {
            let mut field =
                text_input(item.style.placeholder.as_deref().unwrap_or_default(), value)
                    .id(id.to_string())
                    .size(BODY)
                    .on_input_maybe(
                        on.then_some(move |typed| Msg(id.clone(), IcedInput::Text(typed))),
                    );
            if let Some((glyph, gap)) = icon {
                field = field.icon(text_input::Icon {
                    font: FONT,
                    code_point: glyph.chars().next().unwrap_or(' '),
                    size: None,
                    spacing: *gap as f32,
                    side: text_input::Side::Left,
                });
            }
            field.into()
        }
        Widget::Button(label) => button(
            words(label.as_str())
                .size(BODY)
                .wrapping(if item.style.wrap_answer {
                    iced::widget::text::Wrapping::WordOrGlyph
                } else {
                    iced::widget::text::Wrapping::None
                })
                .align_y(iced::alignment::Vertical::Center)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |theme, status| button_style(&item.style, theme, status, dark))
        .on_press_maybe(on.then_some(Msg(id, IcedInput::Press)))
        .into(),
        // A navigation row reads as a row, not as a chip.
        Widget::Tab {
            label,
            icon,
            open,
            row: values,
        } => button(
            row(icon
                .map(|icon| match icon {
                    TabIcon::Glyph(text) => words(text).size(BODY).into(),
                    TabIcon::Svg(svg) => icon::drawn(svg, *open, dark, None),
                })
                .into_iter()
                .chain([words(label.as_str())
                    .size(BODY)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .into()]))
            .spacing(values.gap as f32)
            .align_y(iced::Alignment::Center),
        )
        .padding([values.padding.block as f32, values.padding.inline as f32])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |theme: &Theme, status| tab_style(theme, status, *open, dark))
        .on_press_maybe(on.then_some(Msg(id, IcedInput::Press)))
        .into(),
        Widget::IconTile(icon, tile) => {
            let style = tile_style(*tile, dark);
            let content: Element<'_, Msg> = match *icon {
                TabIcon::Glyph(text) => words(text).size(BODY).into(),
                TabIcon::Svg(svg) => icon::drawn(svg, false, dark, style.text_color),
            };
            container(content)
                .center(tile.side as f32)
                .style(move |_| style)
                .into()
        }
        Widget::Picture(picture, drawn) => canvas(PictureProgram {
            picture: picture.clone(),
            drawn: std::sync::Arc::clone(drawn),
            dark,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        Widget::Placeholder(label) => text(label.as_str()).color(role(Color::Danger, true)).into(),
    }
}

/// The height the items need: the lowest bottom edge.
pub(crate) fn content_height<'a>(items: impl IntoIterator<Item = &'a Item>) -> u32 {
    items
        .into_iter()
        .map(|item| item.frame.1 + item.frame.3)
        .max()
        .unwrap_or(0)
}

pub(crate) const WELCOME_SCROLL: &str = "welcome-scroll";

fn footer_id(items: &[Item]) -> Option<&NodeId> {
    items
        .iter()
        .find(|item| item.id.name() == Some(FOOTER_KEY))
        .map(|item| &item.id)
}

pub(crate) fn focus_offset(items: &[Item], focus: &NodeId) -> Option<u32> {
    if footer_id(items).is_some_and(|footer| focus.is_under(footer)) {
        return None;
    }
    items
        .iter()
        .find(|item| item.id == *focus)
        .map(|item| item.frame.1)
}

/// The surface as one stack, each item pinned at its frame, scrolling when the page is taller
/// than the window. A cycle row reports the pointer's drag steps, and `drag` draws its line.
pub(crate) fn element<'a>(
    items: &'a [Item],
    dark: bool,
    drag: Option<&RowDrag>,
    focus: Option<&NodeId>,
) -> Element<'a, Report> {
    // The footer of a dialog keeps its place at the bottom of the window while the form scrolls.
    let footer = footer_id(items);
    let (pinned, scrolled): (Vec<&Item>, Vec<&Item>) = items
        .iter()
        .partition(|item| footer.is_some_and(|id| item.id == *id || item.id.is_under(id)));
    let foot_top = pinned.iter().map(|item| item.frame.1).min().unwrap_or(0);
    // The nodes around the footer are as tall as the window: they are no content to scroll.
    let height = content_height(
        scrolled
            .iter()
            .copied()
            .filter(|item| !footer.is_some_and(|id| id.is_under(&item.id))),
    ) as f32;
    let foot_height = (content_height(pinned.iter().copied()) - foot_top) as f32;
    // The margin under the footer is the one at its side.
    let margin = pinned.iter().map(|item| item.frame.0).min().unwrap_or(0) as f32;
    let place = move |item: &'a Item, top: u32| {
        let (x, y, width, height) = item.frame;
        let y = y - top;
        let drawn = control(item, dark).map(Report::Control);
        let drawn = if matches!(item.widget, Widget::Button(_)) {
            mouse_area(drawn)
                .on_enter(Report::Hover(item.id.clone(), true))
                .on_exit(Report::Hover(item.id.clone(), false))
                .into()
        } else if matches!(item.widget, Widget::CycleRow(_)) {
            mouse_area(drawn)
                .on_press(Report::Drag(Drag::Grab(item.id.clone())))
                .on_enter(Report::Drag(Drag::Over(item.id.clone())))
                .on_exit(Report::Drag(Drag::Out(item.id.clone())))
                .interaction(iced::mouse::Interaction::Grab)
                .into()
        } else {
            drawn
        };
        let cell = container(drawn).width(width as f32).height(height as f32);
        let mut layers = stack![cell];
        if Some(&item.id) == focus {
            let ring = container(iced::widget::space())
                .width(width as f32)
                .height(height as f32)
                .style(move |_| container::Style {
                    border: iced::Border {
                        width: 2.,
                        color: role(Color::Focus, dark),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            layers = layers.push(ring);
        }
        pin(layers).x(x as f32).y(y as f32).into()
    };
    let placed = scrolled.into_iter().map(|item| place(item, 0));
    let accent = role(Color::Accent, dark);
    let line = drag
        .and_then(|drag| drop_line(items, drag))
        .map(|(x, y, width, height)| {
            pin(container(iced::widget::space())
                .width(width as f32)
                .height(height as f32)
                .style(move |_| container::Style {
                    background: Some(accent.into()),
                    ..container::Style::default()
                }))
            .x(x as f32)
            .y(y as f32)
            .into()
        });
    let mut form =
        iced::widget::scrollable(stack(placed.chain(line)).width(Length::Fill).height(height));
    if focus.is_some() {
        form = form.id(WELCOME_SCROLL);
    }
    if pinned.is_empty() {
        return form.into();
    }
    let foot_height = foot_height + margin;
    // The footer has a layer and a ground of its own: the text of a field at the edge of the
    // scroller is not clipped with it.
    let foot = container(stack(pinned.into_iter().map(|item| place(item, foot_top))))
        .width(Length::Fill)
        .height(foot_height)
        .style(|theme: &Theme| container::background(theme.palette().background));
    stack![
        column![
            form.height(Length::Fill),
            iced::widget::space().height(foot_height),
        ],
        column![iced::widget::space().height(Length::Fill), foot],
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::Position;
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui::toolkit::peers::Peer;

    use super::*;
    use crate::mirror::{IcedPeer, MirrorStore};

    fn put(
        store: &MirrorStore,
        surface: Surface,
        name: &'static str,
        kind: NodeKind,
        frame: Rect,
    ) -> NodeId {
        let id = NodeId::root(surface).child(name);
        let node = TreeNode::new(id.clone(), kind);
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(frame),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let mut peer = IcedPeer::new(&resolved, store);
        peer.update(&resolved);
        id
    }

    fn put_node(store: &MirrorStore, node: &TreeNode) {
        let resolved = ResolvedNode::of(
            node,
            None,
            0,
            Position::Frame(FRAME),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let mut peer = IcedPeer::new(&resolved, store);
        peer.update(&resolved);
    }

    /// The sidebar's conflict badge draws at the pill size the core declares, its text in the
    /// colour of its level.
    #[test]
    fn a_nav_badge_draws_in_the_colour_of_its_level() {
        use tessera_ui::toolkit::component::{Level, Look};
        let store = MirrorStore::new();
        let root = NodeId::root(Surface::Preferences);
        put_node(
            &store,
            &TreeNode::new(root.child("badge"), NodeKind::Info)
                .with_look(Look::NavBadge(Level::Warning))
                .with_text(tessera_ui::toolkit::component::TextRef::verbatim(
                    "1".to_owned(),
                )),
        );
        let items = plan(&store, Surface::Preferences);
        let badge = items
            .iter()
            .find(|item| item.id == root.child("badge"))
            .expect("the badge item");
        assert_eq!(badge.style.ink, Some(Color::Warning));
        assert_eq!(
            badge.style.size,
            Some(pill_text(DrawnValues::DEFAULT.nav_badge.pill))
        );
    }

    /// A switch the core gives the check-box look draws as a check box, and a borderless
    /// button draws with no frame of its own.
    #[test]
    fn a_check_box_and_a_borderless_button_draw_as_the_core_names_them() {
        use tessera_ui::toolkit::component::Look;
        let store = MirrorStore::new();
        let root = NodeId::root(Surface::Preferences);
        put_node(
            &store,
            &TreeNode::new(root.child("select"), NodeKind::Switch).with_look(Look::Checkbox),
        );
        put_node(
            &store,
            &TreeNode::new(root.child("rule"), NodeKind::Button).with_look(Look::Borderless),
        );
        let items = plan(&store, Surface::Preferences);
        let item = |name: &'static str| {
            items
                .iter()
                .find(|item| item.id == root.child(name))
                .expect("an item")
        };
        assert_eq!(
            item("select").widget,
            Widget::Check {
                checked: false,
                caption: None
            }
        );
        assert!(item("rule").style.flat);
    }

    /// A check box that carries its own caption draws it: a bare control names no option.
    #[test]
    fn a_captioned_checkbox_holds_its_caption() {
        use tessera_ui::toolkit::component::{Look, NodeState, TextRef};
        let store = MirrorStore::new();
        let id = NodeId::root(Surface::Secondary).child("title");
        put_node(
            &store,
            &TreeNode::new(id, NodeKind::Switch)
                .with_look(Look::CaptionedCheckbox)
                .with_text(TextRef::verbatim("Match the title"))
                .with_state(NodeState::Checked(true)),
        );
        assert_eq!(
            plan(&store, Surface::Secondary)[0].widget,
            Widget::Check {
                checked: true,
                caption: Some("Match the title".to_owned())
            }
        );
    }

    #[test]
    fn a_navigation_row_without_a_glyph_draws_the_registered_svg() {
        use tessera_ui::toolkit::component::Symbol;
        use tessera_ui_test_support::test_support::extension::{FAKE_ICONS, FAKE_SECTION};
        tessera_ui::extension::register_icons(FAKE_ICONS).expect("first registration");
        let store = MirrorStore::new();
        let id = NodeId::root(Surface::Preferences).child("section");
        put_node(
            &store,
            &TreeNode::new(id.clone(), NodeKind::NavItem)
                .with_symbol(Symbol::Section(FAKE_SECTION)),
        );
        let items = plan(&store, Surface::Preferences);
        let row = items
            .iter()
            .find(|item| item.id == id)
            .expect("navigation row");
        assert!(
            matches!(row.widget, Widget::Tab { icon: Some(TabIcon::Svg(bytes)), .. }
            if bytes == FAKE_ICONS.icons[0].svg)
        );
    }

    /// An icon button the core gives no text draws its symbol's glyph, and the icon of an
    /// application with no picture of its own draws the initial of its name, not a blank square.
    #[test]
    fn a_symbol_without_text_draws_a_glyph() {
        use tessera_ui::SectionId;
        use tessera_ui::toolkit::app_glyph::AppGlyph;
        use tessera_ui::toolkit::component::{Look, Symbol, TextRef};
        let store = MirrorStore::new();
        let root = NodeId::root(Surface::Preferences);
        put_node(
            &store,
            &TreeNode::new(root.child("rule"), NodeKind::Button)
                .with_symbol(Symbol::Section(SectionId::Rules))
                .with_look(Look::Borderless),
        );
        put_node(
            &store,
            &TreeNode::new(root.child("edit"), NodeKind::Button).with_symbol(Symbol::Edit),
        );
        put_node(
            &store,
            &TreeNode::new(root.child("icon"), NodeKind::Diagram)
                .with_text(TextRef::verbatim("firefox"))
                .with_symbol(Symbol::Application(AppGlyph::Browser)),
        );
        let items = plan(&store, Surface::Preferences);
        let widget = |name: &'static str| {
            items
                .iter()
                .find(|item| item.id == root.child(name))
                .expect("an item")
                .widget
                .clone()
        };
        assert_eq!(
            widget("rule"),
            Widget::Button(SectionId::Rules.glyph().expect("core glyph").to_owned())
        );
        assert_eq!(widget("edit"), Widget::Button("✎".to_owned()));
        assert_eq!(widget("icon"), Widget::Label("F".to_owned()));
    }

    #[test]
    fn icon_tile_draws_the_edit_glyph() {
        use tessera_ui::toolkit::component::{Look, Symbol};
        let store = MirrorStore::new();
        let id = NodeId::root(Surface::Preferences).child("tile");
        put_node(
            &store,
            &TreeNode::new(id, NodeKind::Diagram)
                .with_symbol(Symbol::Edit)
                .with_look(Look::IconTile)
                .with_decorative(true),
        );
        let items = plan(&store, Surface::Preferences);
        let Widget::IconTile(TabIcon::Glyph("✎"), tile) = &items[0].widget else {
            panic!("missing tile")
        };
        assert_eq!(tile.side, 32);
        let style = tile_style(*tile, false);
        assert!(style.background.is_some());
        assert_eq!(style.border.radius.top_left, tile.radius as f32);
    }

    const FRAME: Rect = Rect {
        x: 4,
        y: 8,
        width: 120,
        height: 32,
    };

    /// Every kind the preferences tree uses draws as its own control; none is dropped.
    #[test]
    fn preferences_kinds_each_get_a_widget() {
        let store = MirrorStore::new();
        for (name, kind) in [
            ("switch", NodeKind::Switch),
            ("choice", NodeKind::Choice),
            ("entry", NodeKind::Entry),
            ("button", NodeKind::Button),
            ("nav", NodeKind::NavItem),
            ("group", NodeKind::Fold),
            ("note", NodeKind::Note),
            ("separator", NodeKind::Separator),
        ] {
            put(&store, Surface::Preferences, name, kind, FRAME);
        }
        let items = plan(&store, Surface::Preferences);
        assert_eq!(items.len(), 8);
        assert!(
            items
                .iter()
                .all(|item| !matches!(item.widget, Widget::Placeholder(_)))
        );
        assert!(matches!(
            items
                .iter()
                .find(|i| i.id == NodeId::root(Surface::Preferences).child("switch"))
                .map(|i| &i.widget),
            Some(Widget::Switch(false))
        ));
        // The line between navigation groups draws as a rule.
        assert!(matches!(
            items
                .iter()
                .find(|i| i.id.to_string().ends_with("separator"))
                .map(|i| &i.widget),
            Some(Widget::Rule)
        ));
    }

    /// A cycle row draws as a row the reader drags. Its insertion line lies on the edge of the
    /// row under the pointer where the dragged row lands, and nowhere while the pointer is over
    /// the dragged row itself or over no row.
    #[test]
    fn a_cycle_row_drags_and_its_line_marks_where_it_lands() {
        use tessera_ui::toolkit::component::Look;
        let store = MirrorStore::new();
        let root = NodeId::root(Surface::Preferences);
        for (name, y) in [("a", 0), ("b", 50), ("c", 100)] {
            let node = TreeNode::new(root.child(name), NodeKind::ListRow)
                .with_look(Look::CycleRow)
                .with_text(tessera_ui::toolkit::component::TextRef::verbatim(
                    name.to_owned(),
                ));
            let resolved = ResolvedNode::of(
                &node,
                None,
                0,
                Position::Frame(Rect {
                    x: 10,
                    y,
                    width: 200,
                    height: 40,
                }),
                &Localizer::with_locale("en"),
                Rc::new(DrawnValues::DEFAULT),
            );
            IcedPeer::new(&resolved, &store).update(&resolved);
        }
        let items = plan(&store, Surface::Preferences);
        let row = items
            .iter()
            .find(|item| item.id == root.child("a"))
            .expect("a row");
        assert_eq!(row.widget, Widget::CycleRow("a".to_owned()));
        let drag = |over: Option<&'static str>| RowDrag {
            node: root.child("b"),
            over: over.map(|name| root.child(name)),
        };
        assert_eq!(
            drop_line(&items, &drag(Some("c"))),
            Some((10, 138, 200, 2)),
            "dragged down, the row lands under the row it is dropped on"
        );
        assert_eq!(
            drop_line(&items, &drag(Some("a"))),
            Some((10, 0, 200, 2)),
            "dragged up, the row lands above the row it is dropped on"
        );
        assert_eq!(drop_line(&items, &drag(Some("b"))), None);
        assert_eq!(drop_line(&items, &drag(None)), None);
        let _ = element(&items, false, Some(&drag(Some("c"))), None);
    }

    /// A kind with no widget draws a visible placeholder naming it, not nothing.
    #[test]
    fn unknown_kind_draws_a_placeholder() {
        let store = MirrorStore::new();
        put(
            &store,
            Surface::Preferences,
            "odd",
            NodeKind::TrayMenu,
            FRAME,
        );
        let items = plan(&store, Surface::Preferences);
        assert!(
            matches!(&items[0].widget, Widget::Placeholder(label) if label.contains("TrayMenu"))
        );
        let _ = element(&items, false, None, None);
    }

    #[test]
    fn painted_notice_icons_in_both_schemes() {
        use tessera_ui::toolkit::component::{Level, Look, Symbol};
        for (key, level) in [
            ("layout-suggestion", Level::Info),
            ("warning", Level::Warning),
            ("information", Level::Info),
            ("save-failed", Level::Failure),
        ] {
            let store = MirrorStore::new();
            let id = NodeId::root(Surface::Preferences).keyed("banner", key);
            put_node(
                &store,
                &TreeNode::new(id.clone(), NodeKind::Banner)
                    .with_level(level)
                    .with_symbol(Symbol::Level(level))
                    .with_look(Look::StatusBanner),
            );
            let items = plan(&store, Surface::Preferences);
            let mut icons = items.iter().filter(|item| item.id == id.child("icon"));
            let (x, y, w, h) = icons.next().expect("banner paints its symbol").frame;
            assert!(icons.next().is_none(), "duplicate icon for {key}");
            for dark in [false, true] {
                let pixels = crate::preferences::snapshot::render(&items, (144, 56), dark);
                let rgb = |x: u32, y: u32| {
                    let at = ((144 * y + x) * 4) as usize;
                    [pixels[at], pixels[at + 1], pixels[at + 2]].map(f64::from)
                };
                let ground = rgb(x + w + 2, y + h / 2);
                let mut peak = 0.0_f64;
                for row in y..y + h {
                    for col in x..x + w {
                        peak = peak.max(tessera_ui::wcag::contrast_ratio(rgb(col, row), ground));
                    }
                }
                assert!(peak >= 3.0, "{key} dark={dark}: {peak}");
            }
        }
    }

    #[test]
    fn plan_filters_by_surface_and_keeps_frames() {
        let store = MirrorStore::new();
        put(&store, Surface::Preferences, "a", NodeKind::Button, FRAME);
        put(&store, Surface::Secondary, "t", NodeKind::Note, FRAME);
        let items = plan(&store, Surface::Secondary);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].frame, (4, 8, 120, 32));
    }

    #[test]
    fn accent_fill_is_for_prominent_buttons_and_chosen_segments() {
        use tessera_ui::toolkit::component::{Look, NodeState};
        let store = MirrorStore::new();
        let root = NodeId::root(Surface::Preferences);
        put_node(
            &store,
            &TreeNode::new(root.clone(), NodeKind::Group).with_look(Look::Segmented),
        );
        put_node(
            &store,
            &TreeNode::new(root.child("action"), NodeKind::Button).with_prominent(),
        );
        put_node(
            &store,
            &TreeNode::new(root.child("plain"), NodeKind::Button),
        );
        for (name, chosen) in [("on", true), ("off", false)] {
            let chip = TreeNode::new(root.child(name), NodeKind::Chip)
                .with_state(NodeState::Checked(chosen));
            let resolved = ResolvedNode::of(
                &chip,
                Some(root.clone()),
                0,
                Position::Frame(FRAME),
                &Localizer::with_locale("en"),
                Rc::new(DrawnValues::DEFAULT),
            );
            IcedPeer::new(&resolved, &store).update(&resolved);
        }
        let items = plan(&store, Surface::Preferences);
        for (name, filled) in [
            ("action", true),
            ("plain", false),
            ("on", true),
            ("off", false),
        ] {
            let item = items
                .iter()
                .find(|item| item.id == root.child(name))
                .expect("button");
            assert_eq!(item.style.ink == Some(Color::OnAccent), filled, "{name}");
        }
    }

    #[test]
    fn accent_fill_contrast_in_both_themes() {
        for dark in [false, true] {
            let native = theme(dark);
            let base = native.extended_palette().primary.base;
            let original = base.color.relative_contrast(base.text);
            for status in [
                button::Status::Active,
                button::Status::Pressed,
                button::Status::Hovered,
            ] {
                let style = accent_button(&native, status);
                let Some(iced::Background::Color(fill)) = style.background else {
                    panic!("missing accent fill");
                };
                let ratio = fill.relative_contrast(style.text_color);
                println!("dark={dark} {status:?} primary={original} action and segment={ratio}");
                assert!(ratio >= 4.5);
            }
        }
    }

    /// The surface draws iced's own light and dark theme: its roles are the system palette.
    #[test]
    fn the_roles_are_the_iced_theme_palette() {
        for (dark, native) in [(false, Theme::Light), (true, Theme::Dark)] {
            assert_eq!(theme(dark).palette(), native.palette());
            let extended = native.extended_palette();
            assert_eq!(
                role(Color::WindowBackground, dark),
                extended.background.base.color
            );
            assert_eq!(role(Color::Card, dark), extended.background.weakest.color);
            assert_eq!(
                role(Color::Separator, dark),
                extended.background.strong.color
            );
            assert_eq!(role(Color::Accent, dark), extended.primary.base.color);
        }
    }

    /// Body text is iced's default text size, the size the window reads at.
    #[test]
    fn body_text_is_the_iced_default_size() {
        assert_eq!(BODY, iced::Settings::default().default_text_size.0);
    }

    /// A card is iced's bordered box; a sidebar is a flat fill with square corners.
    #[test]
    fn a_card_is_the_iced_bordered_box() {
        for (dark, native) in [(false, Theme::Light), (true, Theme::Dark)] {
            let card = surface_style(&native, Color::Card, dark);
            let boxed = container::bordered_box(&native);
            assert_eq!(card.background, boxed.background);
            assert_eq!(card.border, boxed.border);
            let side = surface_style(&native, Color::Sidebar, dark);
            assert_eq!(side.border.radius, iced::border::Radius::default());
        }
    }

    /// The open section's row keeps ink text on a light tint of the accent, at the list radius.
    #[test]
    fn the_open_section_is_tinted_not_filled() {
        for (dark, native) in [(false, Theme::Light), (true, Theme::Dark)] {
            let extended = native.extended_palette();
            let open = tab_style(&native, button::Status::Active, true, dark);
            assert_eq!(open.text_color, extended.background.base.text);
            assert_eq!(open.background, Some(extended.primary.weak.color.into()));
            assert_eq!(
                open.border.radius,
                container::bordered_box(&native).border.radius
            );
        }
    }

    /// The accent and every role follow the active theme in light and dark; the palette
    /// primary is the theme accent, not a constant.
    #[test]
    fn theme_primary_is_the_theme_accent() {
        for dark in [false, true] {
            assert_eq!(theme(dark).palette().primary, role(Color::Accent, dark));
        }
        assert_ne!(
            role(Color::WindowBackground, false),
            role(Color::WindowBackground, true)
        );
    }

    /// A diagram, a preview and an area board draw as the core plans them, never as the red
    /// placeholder; a slider shows its value.
    #[test]
    fn drawn_pictures_are_not_placeholders() {
        use tessera_ui::preferences::diagram::RowDiagram;
        use tessera_ui::toolkit::component::PreviewFrame;
        let store = MirrorStore::new();
        let nodes = [
            (
                "diagram",
                TreeNode::new(
                    NodeId::root(Surface::Preferences).child("diagram"),
                    NodeKind::Diagram,
                )
                .with_diagram(RowDiagram::SwapOnDrag.geometry()),
            ),
            (
                "preview",
                TreeNode::new(
                    NodeId::root(Surface::Preferences).child("preview"),
                    NodeKind::Preview,
                )
                .with_preview(PreviewFrame::monitor_topology(0.5)),
            ),
            (
                "board",
                TreeNode::new(
                    NodeId::root(Surface::Preferences).child("board"),
                    NodeKind::AreaBoard,
                ),
            ),
        ];
        for (_, node) in &nodes {
            let resolved = ResolvedNode::of(
                node,
                None,
                0,
                Position::Frame(FRAME),
                &Localizer::with_locale("en"),
                Rc::new(DrawnValues::DEFAULT),
            );
            IcedPeer::new(&resolved, &store).update(&resolved);
        }
        let items = plan(&store, Surface::Preferences);
        assert!(
            items
                .iter()
                .all(|i| !matches!(i.widget, Widget::Placeholder(_)))
        );
        let by = |name: &str| {
            items
                .iter()
                .find(|item| item.id.to_string().ends_with(name))
                .map(|item| item.widget.clone())
                .expect("the node is painted")
        };
        assert!(matches!(
            by("diagram"),
            Widget::Picture(Picture::Diagram(_), _)
        ));
        assert!(matches!(
            by("preview"),
            Widget::Picture(Picture::Preview(_), _)
        ));
        assert!(matches!(by("board"), Widget::Container));
        let _ = element(&items, true, None, None);
    }
}
