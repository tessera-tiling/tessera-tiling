// SPDX-License-Identifier: GPL-3.0-or-later
//! The small parts a control is drawn from: the title bar, a key cap and a shaped text.

use iced::widget::{column, slider};

use super::*;

/// The window's title bar: the title over the sidebar fill, `inset` from the start and centred
/// in the bar's height, over iced's own separator.
pub(super) fn title_bar<'a>(title: text::Text<'a>, inset: u32, dark: bool) -> Element<'a, Msg> {
    container(column![
        container(title)
            .padding(iced::Padding::ZERO.left(inset as f32))
            .center_y(Length::Fill),
        iced::widget::rule::horizontal(1),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_: &Theme| container::Style {
        background: Some(role(Color::Sidebar, dark).into()),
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
        .font(iced::Font {
            weight: iced::font::Weight::Medium,
            ..FONT
        });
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
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into()
}
