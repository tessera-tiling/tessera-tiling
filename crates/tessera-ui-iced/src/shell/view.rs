// SPDX-License-Identifier: GPL-3.0-or-later
//! What each window of the daemon shows, and the theme it is painted with.

use super::{Element, Message, State, card_window, guide, hud_draw, surface_draw, window};
use crate::surface_draw::Report;

/// The theme of a pane window is its scene's, so the window behind the page follows the
/// scheme; any other window keeps the daemon's.
pub(super) fn window_theme(state: &State, window: window::Id) -> Option<iced::Theme> {
    let key = state.panes.windows.get(&window)?;
    let scene = state.panes.scenes.get(key)?;
    Some(surface_draw::theme(scene.dark))
}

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
            scene.content().map(move |report| match report {
                Report::Hover(node, held) => Message::Hover(node, held),
                Report::Control(msg) => Message::Control(window, msg),
                Report::Drag(step) => Message::Drag(window, step),
            }),
        )
        .into();
    }
    let slot = state
        .windows
        .get(&window)
        .and_then(|id| state.slots.get(id));
    let Some((slot, place)) = slot.and_then(|slot| Some((slot, card_window::own_rect(slot)?)))
    else {
        return iced::widget::text("").into();
    };
    let age = slot.shown.elapsed();
    let card = hud_draw::card_element(&slot.view, age, |index| {
        Message::Press(window, slot.view.press.clone(), index)
    });
    let mark = slot.view.card.badge(place, slot.view.direction);
    hud_draw::placed(card, place, mark, hud_draw::card_alpha(&slot.view, age))
}
