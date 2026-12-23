// SPDX-License-Identifier: GPL-3.0-or-later
//! Keyboard preview for action menus. The painted choice stays unselected.

use super::{Element, Item, Message, Msg, NodeId, Panes, Report, Scene, a11y, surface_draw};
use crate::{input::IcedInput, surface_draw::Widget};
use iced::widget::{button, center, column, container, opaque, stack, text};
use tessera_ui::toolkit::component::Role;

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
    if activate {
        if let Some(index) = marked.take() {
            return Some(Msg(id.clone(), IcedInput::Choice(index)));
        }
        *marked = Some(0);
    } else if let Some(index) = marked {
        let delta = if reverse { len - 1 } else { 1 };
        *index = (*index + delta) % len;
    }
    None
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
        let pane = surface_draw::element(
            &self.items,
            self.dark,
            self.drag.as_ref(),
            self.focus.as_ref(),
        );
        let mut layers = stack![pane];
        if let Some((id, options, index)) = self.preview() {
            let rows = options
                .iter()
                .enumerate()
                .fold(column![], |rows, (i, label)| {
                    let action = button(text(label.as_str()))
                        .on_press(Report::Control(Msg(id.clone(), IcedInput::Choice(i))));
                    rows.push(if i == index {
                        action.style(button::primary)
                    } else {
                        action.style(button::secondary)
                    })
                });
            let menu = container(rows.spacing(6))
                .padding(12)
                .style(container::bordered_box);
            layers = layers.push(center(opaque(menu)));
        }
        layers.into()
    }
}

impl Panes {
    pub(super) fn dismiss_menu(&mut self, message: &Message) -> bool {
        match message {
            Message::Escape => self.scenes.values_mut().any(Scene::close_menu),
            Message::CheckEntry(window, true)
            | Message::Blur(window)
            | Message::Released(window)
            | Message::Control(window, _)
            | Message::Drag(window, _) => {
                if let Some(scene) = self.scene_of(*window) {
                    scene.close_menu();
                }
                false
            }
            _ => false,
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
