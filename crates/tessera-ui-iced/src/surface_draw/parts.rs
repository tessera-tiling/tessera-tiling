// SPDX-License-Identifier: GPL-3.0-or-later
//! The small parts a control is drawn from: the title bar, a key cap, a shaped text, a slider, a
//! stepper and the line of a refusal.

use iced::widget::{column, slider};
use tessera_ui::toolkit::component::NumberState;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_tables::iced::IcedTable;

use super::*;

/// The window's title bar: the title over the sidebar fill, `inset` from the start and centred
/// in the bar's height, over iced's own separator.
pub(super) fn title_bar<'a>(title: text::Text<'a>, inset: u32, dark: bool) -> Element<'a, Msg> {
    container(column![
        container(title)
            .padding(iced::Padding::ZERO.left(inset as f32))
            .center_y(Length::Fill),
        iced::widget::rule::horizontal(f32::from(DesignValues::ICED_TITLE_BAR_SEPARATOR)),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_: &Theme| container::Style {
        background: Some(role(DesignValues::ICED_TITLE_BAR_BACKGROUND, dark).into()),
        ..container::Style::default()
    })
    .into()
}

/// A key hint drawn as the key cap the core names, at the end of its frame and in its middle.
pub(super) fn keycap<'a>(
    content: &'a str,
    cap: tessera_ui::toolkit::drawn::KeycapValues,
    dark: bool,
) -> Element<'a, Msg> {
    let label = words(content)
        .size(BODY * cap.text_percent as f32 / 100.0)
        .color(role(cap.ink, dark))
        .font(crate::hud_draw::font(DesignValues::ICED_KEYCAP_WEIGHT));
    let shape = cap.shape;
    container(
        container(label)
            .padding([shape.padding_block as f32, shape.padding_inline as f32])
            .style(move |_: &Theme| container::Style {
                background: Some(role(cap.fill, dark).into()),
                border: iced::Border {
                    color: role(Color::Outline, dark),
                    width: shape.border_width as f32,
                    radius: (shape.radius as f32).into(),
                },
                ..container::Style::default()
            }),
    )
    .align_right(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

/// A text shaped as `measure` shapes it: without the kerning it can wrap in its own width.
pub(crate) fn words<'a>(content: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(content).shaping(text::Shaping::Advanced)
}

/// The slider of the number `id` with its value beside it; it stops at each `step` of `range`.
pub(super) fn number_slider<'a>(
    id: NodeId,
    value: u32,
    range: std::ops::RangeInclusive<u32>,
    step: u32,
) -> Element<'a, Msg> {
    let track = *range.start() as f32..=*range.end() as f32;
    let bar = slider(track, value as f32, move |value| {
        Msg(id.clone(), IcedInput::Number(value.round() as u32))
    });
    row![bar.step(step as f32), words(value.to_string()).size(BODY)]
        .spacing(DesignValues::ICED_SLIDER_VALUE_GAP)
        .align_y(iced::Alignment::Center)
        .into()
}

/// The words of a refusal after the sign of its severity, both in `ink`.
pub(super) fn reason<'a>(sign: &'a str, content: &'a str, ink: Rgb, rtl: bool) -> Element<'a, Msg> {
    let sign = words(sign)
        .size(BODY)
        .color(ink)
        .width(IcedTable.metric(Measure::IconSide) as f32);
    let content = words(content).size(BODY).color(ink).width(Length::Fill);
    let line = if rtl {
        row![content.align_x(iced::alignment::Horizontal::Right), sign]
    } else {
        row![sign, content]
    };
    line.spacing(IcedTable.spacing(Spacing::Tight) as f32)
        .into()
}

/// Minus, the box and plus of the number of `item`; the core says which buttons are on. A press
/// on a button counts at once, before the box reports that it lost the focus.
pub(super) fn stepper<'a>(
    item: &'a Item,
    number: &NumberState,
    typed: &'a str,
) -> Element<'a, Report> {
    let (less, more) = number.steps(typed);
    let button = |sign: &'static str, by: i32, on: bool| -> Element<'a, Report> {
        let status = if on {
            button::Status::Active
        } else {
            button::Status::Disabled
        };
        let face = container(words(sign).size(BODY))
            .center_x(item.style.stepper_button as f32)
            .center_y(Length::Fill)
            .style(move |theme: &Theme| {
                let look = button::secondary(theme, status);
                container::Style {
                    text_color: Some(look.text_color),
                    background: look.background,
                    border: look.border,
                    ..container::Style::default()
                }
            });
        if on {
            iced::widget::mouse_area(face)
                .on_press(Report::Control(Msg(
                    item.id.clone(),
                    IcedInput::Step {
                        by,
                        typed: typed.to_owned(),
                    },
                )))
                .into()
        } else {
            face.into()
        }
    };
    let mut field = text_input("", typed)
        .id(item.id.to_string())
        .size(BODY)
        .align_x(iced::Alignment::Center);
    if item.enabled {
        let id = item.id.clone();
        field = field
            .on_input(move |text| Report::Typing(id.clone(), text))
            .on_submit(Report::Control(Msg(
                item.id.clone(),
                IcedInput::Text(typed.to_owned()),
            )));
    }
    row![
        button(DesignValues::STEPPER_MINUS, -1, item.enabled && less),
        field,
        button(DesignValues::STEPPER_PLUS, 1, item.enabled && more),
    ]
    .align_y(iced::Alignment::Center)
    .into()
}
