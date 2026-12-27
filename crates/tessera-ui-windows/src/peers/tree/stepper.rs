// SPDX-License-Identifier: GPL-3.0-or-later
//! The stepper: minus, the box and plus of a number the core declares one.
//!
//! The binding tells nothing of the text in a `NumberBox` before it cuts it to the range, so the
//! parts are native ones side by side.

use super::*;
use tessera_ui::toolkit::component::NumberState;
use tessera_ui::toolkit::input::{BoxAct, BoxKey, box_act};
use windows_reactor::{RepeatButton, VirtualKey};

/// What the reader does in the box of a stepper.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Typing {
    /// The box reads this text; it does not count yet.
    Text(String),
    /// The text counts: Return, or the focus left the box.
    Keep,
    /// The number in use comes back.
    Drop,
    /// So many steps from the number in the box.
    Step(i32),
    Key(BoxAct, String),
}

fn box_key(key: VirtualKey) -> Option<BoxKey> {
    Some(match key {
        VirtualKey::ENTER => BoxKey::Return,
        VirtualKey::ESCAPE => BoxKey::Escape,
        VirtualKey::UP => BoxKey::Up,
        VirtualKey::DOWN => BoxKey::Down,
        _ => return None,
    })
}

fn key_typing(key: BoxKey, text: String, shown: &str) -> Option<Typing> {
    box_act(key, text != shown).map(|act| Typing::Key(act, text))
}

impl From<BoxAct> for Typing {
    fn from(act: BoxAct) -> Self {
        match act {
            BoxAct::Keep => Self::Keep,
            BoxAct::Drop => Self::Drop,
            BoxAct::Step(by) => Self::Step(by),
        }
    }
}

impl Painter<'_, '_> {
    pub(super) fn stepper(&self, node: &TreeNode, number: &NumberState) -> View {
        let typed = self
            .typed
            .filter(|(target, _)| *target == node.id)
            .map(|(_, text)| text.clone());
        let text = typed.unwrap_or_else(|| number.shown_text());
        let (less, more) = number.steps(&text);
        let button = |sign: &str, by: i32, on: bool| {
            let id = node.id.clone();
            RepeatButton::new()
                .is_enabled(node.enabled && on)
                // A press is a step from the text in the box, not the end of typing.
                .allow_focus_on_interaction(false)
                .is_tab_stop(false)
                .min_width(f64::from(
                    DrawnValues::for_design(Design::Windows)
                        .layouts
                        .stepper_button,
                ))
                .automation_name(sign)
                .automation_help_text(self.spoken(node))
                .content(TextBlock::new().text(sign))
                .on_click(
                    self.context
                        .callback(move |()| Message::Typing(id.clone(), Typing::Step(by))),
                )
        };
        let id = node.id.clone();
        let mut field = TextBox::new()
            .resource_overrides(focus_underline())
            .text(text)
            .text_alignment(TextAlignment::Center)
            .automation_name(self.spoken(node))
            .automation_help_text(self.help(node))
            .is_enabled(node.enabled)
            .on_text_changed(self.context.callback(move |text: Rc<str>| {
                Message::Typing(id.clone(), Typing::Text(text.to_string()))
            }));
        if let SizeRule::AtLeast(measure) | SizeRule::Metric(measure) = number.value_width() {
            field = field.width(f64::from(self.table.metric(measure)));
        }
        let field = match &self.focus_button {
            Some((target, reference)) if *target == node.id => field.element_ref(*reference),
            _ => field,
        };
        let id = node.id.clone();
        let sender = self.context.sender();
        let shown = number.shown_text();
        let field = self
            .editor(field.into())
            .on_preview_key_down(RoutedCallback::with_text_box(
                |info| {
                    if info.modifiers == InputModifiers::NONE {
                        box_key(info.key)
                    } else {
                        None
                    }
                },
                move |key, text| {
                    key_typing(key, text, &shown)
                        .is_some_and(|typing| sender.send(Message::Typing(id.clone(), typing)))
                },
            ));
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .keyed_children([
                KeyedView::new("less", button("\u{2212}", -1, less)),
                KeyedView::new("box", field),
                KeyedView::new("more", button("+", 1, more)),
            ])
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_commits_the_field_value_before_text_changed() {
        let key = box_key(VirtualKey::ENTER).unwrap();
        assert_eq!(
            key_typing(key, "2".to_owned(), "1"),
            Some(Typing::Key(BoxAct::Keep, "2".to_owned()))
        );
    }

    #[test]
    fn escape_in_a_box_nobody_edited_is_left_to_the_window() {
        let key = box_key(VirtualKey::ESCAPE).unwrap();
        assert_eq!(key_typing(key, "1".to_owned(), "1"), None);
        assert_eq!(
            key_typing(key, "2".to_owned(), "1"),
            Some(Typing::Key(BoxAct::Drop, "2".to_owned()))
        );
        assert_eq!(box_key(VirtualKey::A), None);
    }
}
