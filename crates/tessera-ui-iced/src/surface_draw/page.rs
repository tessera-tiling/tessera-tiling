// SPDX-License-Identifier: GPL-3.0-or-later
//! One surface as a stack of its items: what scrolls, the pinned footer, the focus ring and
//! the line of a drag.

use iced::widget::{column, mouse_area, pin, stack};
use tessera_ui::preferences::pages::dialogs::{
    dialog_footer, dialog_footer_inset, pinned_to_dialog_footer,
};

use super::*;

/// The height the items need: the lowest bottom edge.
pub(crate) fn content_height<'a>(items: impl IntoIterator<Item = &'a Item>) -> u32 {
    items
        .into_iter()
        .map(|item| item.frame.1 + item.frame.3)
        .max()
        .unwrap_or(0)
}

/// The name of the scroller of `items`: a page and the dialog over it have one each.
pub(crate) fn scroll_id(items: &[Item]) -> iced::advanced::widget::Id {
    let first = items.first().map(|item| item.id.to_string());
    format!("scroll:{}", first.unwrap_or_default()).into()
}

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

fn is_chosen_level(item: &Item) -> bool {
    item.style.levels.is_some_and(|(_, chosen)| chosen)
}

/// The focus ring of `item`, and how far it stands outside the item.
fn ring<'a>(item: &Item, dark: bool) -> (f32, Element<'a, Report>) {
    let track = item
        .style
        .levels
        .map(|((track, _, _), chosen)| (track, chosen));
    let paint = tessera_ui::toolkit::drawn::DrawnValues::iced_button_paint(
        track,
        item.style.fill,
        item.style.ink,
        item.style.flat,
    );
    let (stroke, outset, ink) = paint.focus_outline();
    let (_, _, width, height) = item.frame;
    let (outset, radius) = item.style.row_outline.map_or((outset, 0.0), |ringed| {
        (ringed.outset(), ringed.corner(0.0, f64::from(height), None))
    });
    let (stroke, outset) = (stroke as f32, outset as f32);
    let ring = container(iced::widget::space())
        .width(width as f32 + 2.0 * outset)
        .height(height as f32 + 2.0 * outset)
        .style(move |_| container::Style {
            border: iced::Border {
                width: stroke,
                color: role(ink, dark),
                radius: (radius as f32).into(),
            },
            ..Default::default()
        });
    (outset, ring.into())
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
        // The stack drops an item without an area.
        let mut layers = stack![pin(cell).x(x as f32).y(y as f32)];
        if Some(&item.id) == focus && !is_chosen_level(item) {
            let (outset, outline) = ring(item, dark);
            layers = layers.push(pin(outline).x(x as f32 - outset).y(y as f32 - outset));
        }
        layers.into()
    };
    // The ring of a chosen level stands outside it, so it covers the levels beside it and nothing
    // that floats over them. Its place is there without the focus too: the widgets after it keep
    // their state.
    let layer = move |items: Vec<&'a Item>, top: u32| {
        let mut placed: Vec<Element<'a, Report>> =
            items.iter().map(|item| place(item, top)).collect();
        if let Some(last) = items.iter().rposition(|item| item.style.levels.is_some()) {
            let focused = items
                .iter()
                .find(|item| Some(&item.id) == focus && is_chosen_level(item));
            let over = focused.map_or_else(
                || pin(iced::widget::space()),
                |item| {
                    let (outset, ring) = ring(item, dark);
                    let (x, y) = (item.frame.0 as f32, (item.frame.1 - top) as f32);
                    pin(ring).x(x - outset).y(y - outset)
                },
            );
            placed.insert(last + 1, over.into());
        }
        placed
    };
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
    let form = iced::widget::scrollable(
        stack(layer(scrolled, 0).into_iter().chain(line))
            .width(Length::Fill)
            .height(height),
    )
    .id(scroll_id(items));
    if pinned.is_empty() {
        return form.into();
    }
    let foot_height = foot_height + margin;
    // The footer has a layer and a ground of its own: the text of a field at the edge of the
    // scroller is not clipped with it.
    let foot = container(stack(layer(pinned, foot_top)))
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
