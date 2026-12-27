// SPDX-License-Identifier: GPL-3.0-or-later
//! The text in the box of a stepper: the window holds it until it counts or a step starts from it.

use super::{Message, Msg, NodeId, Panes, Scene, Task, window};
use crate::{input::IcedInput, surface_draw::Widget};
use tessera_ui::toolkit::input::{BoxAct, BoxKey, box_act};

impl Panes {
    /// Puts the text the reader is typing back after a repaint of the window `key`.
    pub(super) fn keep_typed(&mut self, key: u64, typed: Option<(NodeId, String)>) {
        if let (Some((id, text)), Some(scene)) = (typed, self.scenes.get_mut(&key)) {
            scene.type_in(&id, text);
        }
    }

    /// Follows the text in the box of a stepper; whether `message` ends here.
    pub(super) fn typing(&mut self, message: &Message) -> bool {
        match message {
            Message::Typing(window, id, text) => {
                if let Some(scene) = self.scene_of(*window) {
                    scene.type_in(id, text.clone());
                }
                true
            }
            Message::Escape => self.scenes.values_mut().any(|scene| {
                box_act(BoxKey::Escape, scene.typed.is_some()) == Some(BoxAct::Drop)
                    && scene.drop_typed()
            }),
            Message::Control(window, Msg(id, _)) => {
                // The number in use shows until the core answers.
                if let Some(scene) = self.scene_of(*window)
                    && scene.typed.as_ref().is_some_and(|(typed, _)| typed == id)
                {
                    scene.drop_typed();
                }
                false
            }
            _ => false,
        }
    }
}

impl Scene {
    /// The text in the box of the stepper `id`.
    pub(super) fn typed_in(&self, id: &NodeId) -> Option<&str> {
        self.items.iter().find_map(|item| match &item.widget {
            Widget::Stepper { text, .. } if item.id == *id => Some(text.as_str()),
            _ => None,
        })
    }

    /// Shows `typed` in the box of the stepper `id`, if it is still on the page.
    pub(super) fn type_in(&mut self, id: &NodeId, typed: String) {
        self.typed = None;
        for item in &mut self.items {
            if let Widget::Stepper { number, text } = &mut item.widget
                && item.id == *id
            {
                self.typed = (typed != number.shown_text()).then(|| (id.clone(), typed.clone()));
                text.clone_from(&typed);
            }
        }
    }

    /// Puts the number in use back in the box; whether the box held another text.
    pub(super) fn drop_typed(&mut self) -> bool {
        let Some((id, _)) = self.typed.take() else {
            return false;
        };
        for item in &mut self.items {
            if let Widget::Stepper { number, text } = &mut item.widget
                && item.id == id
            {
                *text = number.shown_text();
            }
        }
        true
    }

    /// The text that counts now, because the focus goes from its box to `next`.
    pub(super) fn leave_box(&self, window: window::Id, next: Option<&NodeId>) -> Task<Message> {
        match &self.typed {
            Some((id, text))
                if next != Some(id) && box_act(BoxKey::FocusLeft, true) == Some(BoxAct::Keep) =>
            {
                Task::done(Message::Control(
                    window,
                    Msg(id.clone(), IcedInput::Text(text.clone())),
                ))
            }
            _ => Task::none(),
        }
    }

    /// `by` steps from the number in the box of the stepper `id`, where the core lets it step.
    pub(super) fn step_box(&self, id: &NodeId, by: i32) -> Option<Msg> {
        self.items.iter().find_map(|item| match &item.widget {
            Widget::Stepper { number, text } if item.id == *id && item.enabled => {
                let (less, more) = number.steps(text);
                (if by < 0 { less } else { more }).then(|| {
                    Msg(
                        id.clone(),
                        IcedInput::Step {
                            by,
                            typed: text.clone(),
                        },
                    )
                })
            }
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests;
