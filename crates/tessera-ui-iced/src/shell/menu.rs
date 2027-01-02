// SPDX-License-Identifier: GPL-3.0-or-later
//! Keyboard preview for action menus. The painted choice stays unselected.

use super::{Element, Item, Message, Msg, NodeId, Panes, Report, Scene, a11y, surface_draw};
use crate::{input::IcedInput, surface_draw::Widget};
use iced::widget::{button, center, column, container, opaque, stack, text};
use tessera_ui::toolkit::component::Role;
use tessera_ui::toolkit::design_values::DesignValues;

pub(super) fn actions<'a>(items: &'a [Item], id: &NodeId) -> Option<&'a [String]> {
    let item = items
        .iter()
        .find(|item| item.id == *id && a11y::focusable(item))?;
    match &item.widget {
        Widget::Choice {
            options,
            selected: None,
        } if item.semantics.role == Some(Role::Button) && !options.is_empty() => Some(options),
        _ => None,
    }
}

pub(super) fn press(
    marked: &mut Option<usize>,
    id: &NodeId,
    len: usize,
    activate: bool,
    reverse: bool,
) -> Option<Msg> {
    tessera_ui::toolkit::event::routing::menu_key(marked, len, activate, reverse)
        .map(|index| Msg(id.clone(), IcedInput::Choice(index)))
}

impl Scene {
    pub(super) fn preview(&self) -> Option<(&NodeId, &[String], usize)> {
        let index = self.menu?;
        let id = self.focus.as_ref()?;
        Some((id, actions(&self.items, id)?, index))
    }

    fn close_menu(&mut self) -> bool {
        if self.menu.take().is_none() {
            return false;
        }
        if let Some(window) = self.window {
            a11y::adapter::update(window, self.tree());
        }
        true
    }

    pub(super) fn content(&self) -> Element<'_, Report> {
        let pane = surface_draw::element_at_scale(
            &self.items,
            self.dark,
            self.drag.as_ref(),
            self.outline_focus(),
            self.scale.unwrap_or(1.0),
        );
        let mut layers = stack![pane];
        if let Some((id, options, index)) = self.preview() {
            let rows = DesignValues::iced_menu_entries(options, index).fold(
                column![],
                |rows, (i, label, marked)| {
                    let action = button(text(label))
                        .on_press(Report::Control(Msg(id.clone(), IcedInput::Choice(i))));
                    rows.push(if marked {
                        action.style(button::primary)
                    } else {
                        action.style(button::secondary)
                    })
                },
            );
            let menu = container(rows.spacing(DesignValues::ICED_MENU_GAP))
                .padding(DesignValues::ICED_MENU_PAD)
                .style(container::bordered_box);
            layers = layers.push(center(opaque(menu)));
        }
        layers.into()
    }
}

impl Panes {
    pub(super) fn dismiss_menu(&mut self, message: &Message) -> bool {
        use tessera_ui::toolkit::event::routing::{MenuDismissal, MenuInput, menu_dismissal};
        let (event, window) = match message {
            Message::Escape => (MenuInput::Escape, None),
            Message::CheckEntry(window, true) | Message::PointerPress(window, true) => {
                (MenuInput::IgnoredPress, Some(*window))
            }
            Message::Blur(window) => (MenuInput::Blur, Some(*window)),
            Message::Released(window) => (MenuInput::Release, Some(*window)),
            Message::Control(window, _) => (MenuInput::Control, Some(*window)),
            Message::Drag(window, _) => (MenuInput::Drag, Some(*window)),
            _ => (MenuInput::Other, None),
        };
        match menu_dismissal(event) {
            MenuDismissal::First => self.scenes.values_mut().any(Scene::close_menu),
            MenuDismissal::Window => {
                if let Some(scene) = window.and_then(|window| self.scene_of(window)) {
                    scene.close_menu();
                }
                false
            }
            MenuDismissal::Keep => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui_test_support::assert_eq;

    #[test]
    fn confirmation_emits_only_the_marked_index_and_closes() {
        let id = NodeId::root(Surface::Preferences).child("more");
        let mut marked = None;
        assert_eq!(press(&mut marked, &id, 3, true, false), None);
        assert_eq!(press(&mut marked, &id, 3, false, true), None);
        assert_eq!(
            press(&mut marked, &id, 3, true, false),
            Some(Msg(id, IcedInput::Choice(2)))
        );
        assert_eq!(marked, None);
    }
}
