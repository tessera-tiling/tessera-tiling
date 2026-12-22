// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(super) fn view(state: &State, window: window::Id) -> Element<'_, Message> {
    if let Some(g) = state.guide.as_ref().filter(|g| g.id == window) {
        return guide::guide_view(g, Message::ChangeKeys);
    }
    if let Some(scene) = state
        .panes
        .windows
        .get(&window)
        .and_then(|key| state.panes.scenes.get(key))
    {
        return iced::widget::themer(
            Some(surface_draw::theme(scene.dark)),
            surface_draw::element(&scene.items, scene.dark, scene.drag.as_ref()).map(
                move |report| match report {
                    Report::Control(msg) => Message::Control(window, msg),
                    Report::Drag(step) => Message::Drag(window, step),
                },
            ),
        )
        .into();
    }
    let Some(slot) = state
        .windows
        .get(&window)
        .and_then(|id| state.slots.get(id))
    else {
        return iced::widget::text("").into();
    };
    let card = hud_draw::card_element(&slot.view, slot.shown.elapsed());
    if slot.view.press.enabled() {
        iced::widget::mouse_area(card)
            .on_press(Message::Press(window, slot.view.press.clone()))
            .into()
    } else {
        card
    }
}
