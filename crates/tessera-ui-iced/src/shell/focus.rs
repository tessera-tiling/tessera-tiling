// SPDX-License-Identifier: GPL-3.0-or-later
//! One keyboard target per painted pane, shared with the accessibility adapter.

use super::{
    Item, Message, Msg, NodeId, PANE_TITLE, Scene, Task, a11y, surface_draw, welcome, window,
};
use crate::{input::IcedInput, surface_draw::Widget};
use iced::keyboard::key::Named;
use tessera_ui::toolkit::component::NumberState;
use tessera_ui::toolkit::event::routing::vertical_goes_back;
use tessera_ui::toolkit::input::{BoxAct, BoxKey, box_act};

fn ordered(items: &[Item]) -> Vec<&Item> {
    let mut controls: Vec<_> = items.iter().filter(|item| a11y::focusable(item)).collect();
    controls.sort_by_key(|item| item.semantics.order.unwrap_or(usize::MAX));
    controls
}

/// The control that takes the keyboard when the core names `id`: a row takes none itself, so its
/// first control does.
pub(super) fn landing<'a>(items: &'a [Item], id: &NodeId) -> Option<&'a NodeId> {
    let controls = ordered(items);
    controls
        .iter()
        .find(|item| item.id == *id)
        .or_else(|| controls.iter().find(|item| item.id.is_under(id)))
        .map(|item| &item.id)
}

pub(super) fn step<'a>(
    ids: &[&'a NodeId],
    current: Option<&NodeId>,
    reverse: bool,
) -> Option<&'a NodeId> {
    let Some(at) = ids.iter().position(|id| Some(*id) == current) else {
        return if reverse { ids.last() } else { ids.first() }.copied();
    };
    let delta = if reverse { ids.len() - 1 } else { 1 };
    Some(ids[(at + delta) % ids.len()])
}

pub(super) fn initial(items: &[Item], previous: Option<&NodeId>) -> Option<NodeId> {
    let welcome = welcome::controls(items);
    if !welcome.is_empty() {
        return previous
            .filter(|id| welcome.contains(id))
            .or_else(|| welcome::advance(&welcome, None, false))
            .cloned();
    }
    previous
        .filter(|id| {
            items
                .iter()
                .any(|item| &item.id == *id && a11y::focusable(item))
        })
        .cloned()
}

pub(crate) fn next_focus(
    items: &[Item],
    current: Option<&NodeId>,
    reverse: bool,
) -> Option<NodeId> {
    let welcome = welcome::controls(items);
    if !welcome.is_empty() {
        return welcome::advance(&welcome, current, reverse).cloned();
    }
    // The sidebar is one Tab stop. Arrows move among its enabled tabs.
    let controls = ordered(items);
    use tessera_ui::toolkit::event::routing::sidebar_stop;
    let tabs = controls.iter().filter_map(|item| match item.widget {
        Widget::Tab { open, .. } => Some((&item.id, open)),
        _ => None,
    });
    let stop = sidebar_stop(tabs, current);
    let ids: Vec<_> = controls
        .iter()
        .filter(|item| !matches!(item.widget, Widget::Tab { .. }) || stop == Some(&item.id))
        .map(|item| &item.id)
        .collect();
    step(&ids, current, reverse).cloned()
}

fn adjust(items: &[Item], id: &NodeId, backwards: bool) -> Option<Msg> {
    let item = items
        .iter()
        .find(|item| item.id == *id && a11y::focusable(item))?;
    let input = match &item.widget {
        Widget::Slider {
            value,
            low,
            high,
            step,
            ..
        } => {
            let number = NumberState {
                value: *value,
                low: *low,
                high: *high,
                step: *step,
                draft: None,
            };
            IcedInput::Number(number.key_step(backwards))
        }
        // Action menus have no current value to adjust.
        Widget::Choice { options, selected } => IcedInput::Choice(
            tessera_ui::toolkit::event::routing::arrow_choice(*selected, options.len(), backwards)?,
        ),
        _ => return None,
    };
    Some(Msg(id.clone(), input))
}

impl Scene {
    pub(super) fn outline_focus(&self) -> Option<&NodeId> {
        let focused = self.focus.as_ref()?;
        let item = self.items.iter().find(|item| item.id == *focused)?;
        let ringed = item
            .style
            .row_outline
            .unwrap_or(tessera_ui::toolkit::focus_ring::Ringed::Control);
        ringed.shows(self.by_key).then_some(focused)
    }

    // A pointer press and Escape can change an entry's native editing state
    // without sending a text change. Read it back without moving the caret.
    pub(super) fn check_entry(&self, window: window::Id) -> Task<Message> {
        let checks = self
            .items
            .iter()
            .filter(|item| item.widget.takes_text() && a11y::focusable(item))
            .map(|item| {
                let id = item.id.clone();
                iced::widget::operation::is_focused(id.to_string())
                    .map(move |focused| focused.then(|| id.clone()))
            });
        Task::batch(checks)
            .collect()
            .map(move |entries| Message::EntryFocus(window, entries.into_iter().flatten().next()))
    }

    /// The text in the box of a stepper counts when the focus leaves it.
    pub(super) fn sync_entry(&mut self, window: window::Id, id: Option<&NodeId>) -> Task<Message> {
        let left = self.leave_box(window, id);
        let entry = |id: &NodeId| {
            self.items
                .iter()
                .any(|item| item.id == *id && item.widget.takes_text() && a11y::focusable(item))
        };
        if self.focus.as_ref() != id
            && id.map_or_else(|| self.focus.as_ref().is_some_and(entry), entry)
        {
            self.menu = None;
            self.focus = id.cloned();
            a11y::adapter::update(window, self.tree());
        }
        left
    }

    pub(super) fn tree(&self) -> accesskit::TreeUpdate {
        let mut tree = a11y::tree(
            &self.items,
            PANE_TITLE,
            self.parent.is_some(),
            self.focus.as_ref(),
        );
        if let Some((id, options, marked)) = self.preview() {
            a11y::menu(&mut tree, id, options, marked);
        }
        tree
    }

    pub(super) fn move_focus(&mut self, window: window::Id, id: NodeId) -> Task<Message> {
        self.menu = None;
        let left = self.leave_box(window, Some(&id));
        self.focus = Some(id.clone());
        a11y::adapter::update_focused(window, self.tree());
        // iced focuses a matching entry and releases every other text input.
        let native = left.chain(iced::widget::operation::focus(id.to_string()));
        let Some(y) = surface_draw::focus_offset(&self.items, &id) else {
            return native;
        };
        native.chain(iced::widget::operation::scroll_to(
            surface_draw::scroll_id(&self.items),
            iced::widget::scrollable::AbsoluteOffset { x: 0., y: y as f32 },
        ))
    }

    pub(super) fn key(&mut self, window: window::Id, key: Named, shift: bool) -> Task<Message> {
        self.by_key = true;
        if key == Named::Tab {
            return next_focus(&self.items, self.focus.as_ref(), shift)
                .map_or_else(Task::none, |id| self.move_focus(window, id));
        }
        let Some(id) = &self.focus else {
            return Task::none();
        };
        if self.typed_in(id).is_some() {
            let pressed = match key {
                Named::ArrowUp => BoxKey::Up,
                Named::ArrowDown => BoxKey::Down,
                // The other keys belong to the text in the box.
                _ => return Task::none(),
            };
            let Some(BoxAct::Step(by)) = box_act(pressed, true) else {
                return Task::none();
            };
            return self
                .step_box(id, by)
                .map_or_else(Task::none, |msg| Task::done(Message::Control(window, msg)));
        }
        let activate = matches!(key, Named::Enter | Named::Space);
        let slider = |item: &Item| item.id == *id && matches!(item.widget, Widget::Slider { .. });
        let reverse = match key {
            Named::ArrowUp | Named::ArrowDown => {
                vertical_goes_back(key == Named::ArrowUp, self.items.iter().any(slider))
            }
            _ => key == Named::ArrowLeft,
        };
        let msg = if let Some(options) = super::menu::actions(&self.items, id) {
            let previous = self.menu;
            let msg = super::menu::press(&mut self.menu, id, options.len(), activate, reverse);
            if self.menu != previous {
                a11y::adapter::update_focused(window, self.tree());
            }
            msg
        } else if activate {
            a11y::activate(&self.items, id)
        } else {
            let tabs: Vec<_> = ordered(&self.items)
                .into_iter()
                .filter(|item| matches!(item.widget, Widget::Tab { .. }))
                .map(|item| &item.id)
                .collect();
            if tabs.contains(&id)
                && let Some(next) = step(&tabs, Some(id), reverse).cloned()
            {
                let press = Message::Control(window, Msg(next.clone(), IcedInput::Press));
                return self.move_focus(window, next).chain(Task::done(press));
            }
            adjust(&self.items, id, reverse)
        };
        msg.map_or_else(Task::none, |msg| Task::done(Message::Control(window, msg)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_draw::{Semantics, Style};
    use tessera_ui::toolkit::{component::Role, id::Surface};
    use tessera_ui_test_support::assert_eq;

    fn choice(name: &'static str, options: &[&str], selected: Option<usize>) -> Item {
        Item {
            id: NodeId::root(Surface::Preferences).child(name),
            frame: (0, 0, 80, 32),
            widget: Widget::Choice {
                options: options.iter().map(|option| (*option).to_owned()).collect(),
                selected,
            },
            enabled: true,
            style: Style::default(),
            semantics: Semantics {
                order: None,
                expanded: None,
                selected: None,
                role: Some(if selected.is_some() {
                    Role::ComboBox
                } else {
                    Role::Button
                }),
                name: name.into(),
                value: None,
                description: None,
                live: None,
            },
        }
    }

    #[test]
    fn arrows_leave_shortcuts_more_and_layouts_move_closed() {
        for menu in [
            choice("more", &["Restore", "Disable"], None),
            choice("move", &["Up", "Down"], None),
        ] {
            let items = std::slice::from_ref(&menu);
            assert_eq!(next_focus(items, None, false), Some(menu.id.clone()));
            for backwards in [false, true] {
                assert_eq!(adjust(items, &menu.id, backwards), None);
            }
        }
    }

    #[test]
    fn arrows_cycle_a_selected_value_in_both_directions() {
        let item = choice("theme", &["System", "Light", "Dark"], Some(0));
        for (backwards, index) in [(false, 1), (true, 2)] {
            assert_eq!(
                adjust(std::slice::from_ref(&item), &item.id, backwards),
                Some(Msg(item.id.clone(), IcedInput::Choice(index)))
            );
        }
    }

    /// A size of the settings file can lie past both ends of the track.
    #[test]
    fn arrows_move_a_slider_from_where_its_knob_rests() {
        for (value, back, on) in [(50, 40, 60), (80, 60, 70), (20, 30, 40)] {
            let mut item = choice("size", &[], None);
            item.widget = Widget::Slider {
                value,
                low: 30,
                high: 70,
                step: 10,
                spoken: None,
            };
            for (backwards, expected) in [(true, back), (false, on)] {
                assert_eq!(
                    adjust(std::slice::from_ref(&item), &item.id, backwards),
                    Some(Msg(item.id.clone(), IcedInput::Number(expected))),
                    "from {value}"
                );
            }
        }
    }

    #[test]
    fn menu_keys_preview_then_confirm_the_marked_action() {
        for (menu, open) in [
            (
                choice("more", &["Restore", "Disable", "Swap"], None),
                Named::Enter,
            ),
            (choice("move", &["Up", "Down"], None), Named::Space),
        ] {
            let id = menu.id.clone();
            let mut panes = crate::shell::Panes::default();
            let window = window::Id::unique();
            panes.show(1, None, iced::Size::new(430., 600.), false, vec![menu]);
            let scene = panes.scenes.get_mut(&1).unwrap();
            scene.focus = Some(id.clone());
            assert_eq!(scene.key(window, open, false).units(), 0);
            assert_eq!(scene.menu, Some(0));
            assert_eq!(scene.key(window, Named::ArrowDown, false).units(), 0);
            assert_eq!(scene.menu, Some(1));
            assert_eq!(scene.key(window, Named::Enter, false).units(), 1);
            assert_eq!(scene.menu, None);
            assert_eq!(scene.key(window, Named::ArrowUp, false).units(), 0);
            assert_eq!(scene.key(window, open, false).units(), 0);
            drop(scene.content());
            assert!(panes.dismiss_menu(&Message::Escape));
            assert!(!panes.dismiss_menu(&Message::Escape));
        }
    }

    #[test]
    fn reader_follows_the_menu_mark_and_returns_to_the_button() {
        let item = choice("more", &["Restore", "Disable"], None);
        let id = item.id.clone();
        let mut panes = crate::shell::Panes::default();
        let window = window::Id::unique();
        panes.show(1, None, iced::Size::new(430., 600.), false, vec![item]);
        panes.opened(1, window);
        let scene = panes.scenes.get_mut(&1).unwrap();
        scene.focus = Some(id.clone());
        let closed = scene.tree();
        assert_eq!(closed.focus, a11y::node_id(&id));
        a11y::adapter::expect(window, closed.clone());
        let snapshot = || a11y::adapter::initial_tree(window).unwrap();

        let _ = scene.key(window, Named::Enter, false);
        let open = snapshot();
        let (menu, list) = open
            .nodes
            .iter()
            .find(|(_, node)| node.role() == accesskit::Role::Menu)
            .unwrap();
        assert!(open.nodes[0].1.children().contains(menu));
        let actions = list.children();
        assert_eq!(actions.len(), 2);
        for (action, label) in actions.iter().zip(["Restore", "Disable"]) {
            let (_, node) = open.nodes.iter().find(|(id, _)| id == action).unwrap();
            assert_eq!(node.role(), accesskit::Role::MenuItem);
            assert_eq!(node.label(), Some(label));
        }
        assert_eq!(open.focus, actions[0]);
        let _ = scene.key(window, Named::ArrowDown, false);
        assert_eq!(snapshot().focus, actions[1]);
        assert!(panes.dismiss_menu(&Message::Escape));
        assert_eq!(snapshot(), closed);
        a11y::adapter::detach(window);
    }
}
