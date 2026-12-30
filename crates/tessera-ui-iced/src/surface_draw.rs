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
    button, column, container, mouse_area, pick_list, pin, row, stack, text, text_input, toggler,
};
use iced::{Color as Rgb, Element, Length, Theme};

use tessera_ui::preferences::navigation::search_node;
use tessera_ui::preferences::pages::dialogs::{
    dialog_footer, dialog_footer_inset, pinned_to_dialog_footer,
};
use tessera_ui::toolkit::drawn::IconTileValues;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::TranslationTable as _;
use tessera_ui::toolkit::names::Color;

use crate::input::IcedInput;
use crate::picture::Picture;

mod button_look;
#[cfg(test)]
pub(crate) use button_look::accent_button;
pub(crate) use button_look::button_style;
mod icon;
pub(crate) use icon::{NeutralSymbol, TabIcon};
mod look;
pub(crate) use look::{
    BODY, CHECK_GAP, CHECK_SIDE, FONT, HEADING_ONE, HEADING_TWO, RADIO_GAP, RADIO_SIDE, pill,
    pill_text, role, theme,
};
use look::{tab_style, tile_style};
mod notice;
use notice::notice_ink;
mod parts;
pub(crate) use parts::words;
use parts::{keycap, number_slider, reason, title_bar};
mod plan;
pub(crate) use plan::plan;
mod row_drag;
mod semantics;
pub(crate) use row_drag::{Drag, Report, RowDrag, drop_line};
pub(crate) use semantics::set_order;

/// What one node draws as.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Widget {
    IconTile(TabIcon, IconTileValues),
    Symbol(Box<icon::NeutralSymbol>),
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
        step: u32,
        spoken: Option<String>,
    },
    /// A number between minus and plus; its box reads `text`, confirmed or not.
    Stepper {
        number: tessera_ui::toolkit::component::NumberState,
        text: String,
    },
    /// Why something was refused: the sign of its severity before the first word.
    Reason {
        sign: &'static str,
        text: String,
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
    /// A neutral picture rendered into a bounded raster.
    Picture(Box<Picture>),
    /// A node kind the painter has no widget for: shown, never dropped.
    Placeholder(String),
}

impl Widget {
    /// Whether the reader types in it.
    pub(crate) const fn takes_text(&self) -> bool {
        matches!(self, Self::Entry { .. } | Self::Stepper { .. })
    }
}

pub(crate) fn picture_motion(items: &mut [Item], reduced: bool) {
    for item in items {
        if let Widget::Picture(picture) = &mut item.widget {
            picture.set_reduced_motion(reduced);
        }
    }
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
    /// The keys that a shortcut recorder holds.
    pub(crate) value: Option<String>,
    /// What a reader hears after the name: the unit, the notes and why the control is off.
    pub(crate) description: Option<String>,
    pub(crate) expanded: Option<bool>,
    pub(crate) selected: Option<bool>,
    pub(crate) live: Option<tessera_ui::toolkit::component::Live>,
}

/// How an item's text is set beyond its widget: the ink role, the size and weight of a heading,
/// and what an empty choice says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Style {
    pub(crate) scrolls: bool,
    pub(crate) symbol: Option<icon::NeutralSymbol>,
    pub(crate) ink: Option<Color>,
    /// The outline of a badge on a selected row: its width and the role of the row's text.
    pub(crate) outline: Option<(u32, Color)>,
    pub(crate) badge: Option<(
        tessera_ui::toolkit::drawn::NavBadgeValues,
        tessera_ui::toolkit::component::Level,
    )>,
    /// A failure tag pill: solid danger fill with adaptive contrasting ink.
    pub(crate) failure_tag: Option<tessera_ui::toolkit::drawn::TagValues>,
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
    /// The side of the buttons of a stepper.
    pub(crate) stepper_button: u32,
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

fn control(item: &Item, dark: bool, scale: f32) -> Element<'_, Msg> {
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
                    .style({
                        let outline = item.style.outline;
                        move |_| {
                            let mut border = iced::Border::default()
                                .rounded(f32::from(badge.pill.radius as u16));
                            if let Some((width, ink)) = outline {
                                border = border.width(width as f32).color(role(ink, dark));
                            }
                            container::Style::default()
                                .background(Rgb::from_rgb8(r, g, b))
                                .border(border)
                        }
                    })
                    .into();
            }
            if let Some(tag) = item.style.failure_tag {
                let fill = role(
                    tessera_ui::toolkit::component::TagTone::FAILURE_FILL.role,
                    dark,
                );
                let rgb = [
                    (fill.r * 255.0).round() as u8,
                    (fill.g * 255.0).round() as u8,
                    (fill.b * 255.0).round() as u8,
                ];
                let [ir, ig, ib] = tessera_ui::accent::on_accent(rgb);
                return container(label.color(Rgb::from_rgb8(ir, ig, ib)))
                    .center(Length::Fill)
                    .style(move |_| {
                        container::Style::default()
                            .background(fill)
                            .border(iced::Border::default().rounded(f32::from(tag.radius as u16)))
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
            if let Some(symbol) = &item.style.symbol {
                return row![symbol.element(dark, scale), label]
                    .spacing(
                        tessera_ui_tables::iced::IcedTable
                            .spacing(tessera_ui::toolkit::names::Spacing::Symbol)
                            as f32,
                    )
                    .align_y(iced::Alignment::Center)
                    .into();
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
        Widget::Reason { sign, text } => reason(
            sign,
            text,
            role(item.style.ink.unwrap_or(Color::Text), dark),
        ),
        // Drawn by `element`: its box reports more than a control's input.
        Widget::Stepper { .. } | Widget::Container => iced::widget::space().into(),
        Widget::Rule => container(iced::widget::rule::horizontal(
            tessera_ui::toolkit::design_values::DesignValues::ICED_DIVIDER_WIDTH,
        ))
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
        Widget::Slider {
            value,
            low,
            high,
            step,
            ..
        } => number_slider(id, *value, *low..=*high, *step),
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
            // Return in the search field is a press of it.
            let submit = (on && id == search_node()).then(|| Msg(id.clone(), IcedInput::Press));
            let mut field =
                text_input(item.style.placeholder.as_deref().unwrap_or_default(), value)
                    .id(id.to_string())
                    .size(BODY)
                    .on_input_maybe(
                        on.then_some(move |typed| Msg(id.clone(), IcedInput::Text(typed))),
                    )
                    .on_submit_maybe(submit);
            if let Some((glyph, gap)) = icon {
                field = field.icon(text_input::Icon {
                    font: FONT,
                    code_point: glyph.chars().next().unwrap_or(' '),
                    size: None,
                    spacing: *gap as f32,
                    side: text_input::Side::Left,
                });
            }
            if let Some(symbol) = &item.style.symbol {
                row![symbol.element(dark, scale), field]
                    .align_y(iced::Alignment::Center)
                    .into()
            } else {
                field.into()
            }
        }
        Widget::Button(label) => button(
            row(item
                .style
                .symbol
                .as_ref()
                .map(|symbol| symbol.element(dark, scale))
                .into_iter()
                .chain([words(label.as_str())
                    .size(BODY)
                    .wrapping(if item.style.wrap_answer {
                        iced::widget::text::Wrapping::WordOrGlyph
                    } else {
                        iced::widget::text::Wrapping::None
                    })
                    .align_y(iced::alignment::Vertical::Center)
                    .height(Length::Fill)
                    .into()]))
            .spacing(
                tessera_ui_tables::iced::IcedTable
                    .spacing(tessera_ui::toolkit::names::Spacing::Symbol) as f32,
            )
            .align_y(iced::Alignment::Center),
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
            row(item
                .style
                .symbol
                .as_ref()
                .map(|symbol| symbol.element(dark, scale))
                .or_else(|| {
                    icon.map(|icon| match icon {
                        TabIcon::Glyph(text) => words(text).size(BODY).into(),
                        TabIcon::Svg(svg) => icon::drawn(svg, *open, dark, None),
                    })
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
            let content: Element<'_, Msg> = item
                .style
                .symbol
                .as_ref()
                .map(|symbol| symbol.element(dark, scale))
                .unwrap_or_else(|| match *icon {
                    TabIcon::Glyph(text) => words(text).size(BODY).into(),
                    TabIcon::Svg(svg) => icon::drawn(svg, false, dark, style.text_color),
                });
            container(content)
                .center(tile.side as f32)
                .style(move |_| style)
                .into()
        }
        Widget::Symbol(symbol) => symbol.element(dark, scale),
        Widget::Picture(picture) => match picture.image(dark, item.frame.2, item.frame.3) {
            Some(image) => iced::widget::image(image)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            None => iced::widget::Space::new()
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        },
        Widget::Placeholder(label) => text(label.as_str())
            .color(notice_ink(Color::Danger, Color::WindowBackground, dark))
            .into(),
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
    dialog_footer(items.iter().map(|item| &item.id))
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
pub(crate) fn element_at_scale<'a>(
    items: &'a [Item],
    dark: bool,
    drag: Option<&RowDrag>,
    focus: Option<&NodeId>,
    scale: f32,
) -> Element<'a, Report> {
    let footer = footer_id(items);
    let (pinned, scrolled): (Vec<&Item>, Vec<&Item>) = items
        .iter()
        .partition(|item| pinned_to_dialog_footer(&item.id, footer));
    let foot_top = pinned.iter().map(|item| item.frame.1).min().unwrap_or(0);
    // The nodes around the footer are as tall as the window: they are no content to scroll.
    let height = content_height(
        scrolled
            .iter()
            .copied()
            .filter(|item| !footer.is_some_and(|id| id.is_under(&item.id))),
    ) as f32;
    let foot_height = (content_height(pinned.iter().copied()) - foot_top) as f32;
    let margin = dialog_footer_inset(pinned.iter().map(|item| item.frame.0)) as f32;
    let place = move |item: &'a Item, top: u32| {
        let (x, y, width, height) = item.frame;
        let y = y - top;
        let drawn = match &item.widget {
            Widget::Stepper { number, text } => parts::stepper(item, number, text),
            _ => control(item, dark, scale).map(Report::Control),
        };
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
        if let Some((stroke, ink)) =
            tessera_ui::toolkit::focus_ring::painted_outline(Some(&item.id) == focus)
        {
            let ring = container(iced::widget::space())
                .width(width as f32)
                .height(height as f32)
                .style(move |_| container::Style {
                    border: iced::Border {
                        width: stroke as f32,
                        color: role(ink, dark),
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
mod tests;
