// SPDX-License-Identifier: GPL-3.0-or-later
//! Maps what an iced control reports to the neutral event the native peers send.
//!
//! The peer's widgets emit raw output (a toggler's `bool`, a text field's `String`,
//! a button's press). [`to_neutral`] turns each into the same [`UiEvent::Control`]
//! a GTK peer sends for the same node — the shared [`Edit`] is the whole contract,
//! so "same as GTK" is "the same [`Edit`] variant", which is what
//! `tessera-ui-gtk`'s `factory.rs` builds (check/switch -> `Edit::Toggle`, entry ->
//! `Edit::Text`, button -> `Edit::Press`).

use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::id::NodeId;

/// What an iced control reports before `tessera-ui` turns it into a change — the
/// mirror of [`Edit`] on the iced side of the boundary.
#[derive(Clone, Debug, PartialEq)]
pub enum IcedInput {
    Toggle(bool),
    Text(String),
    /// Index into [`tessera_ui::preferences::edit::choices`].
    Choice(usize),
    Number(u32),
    /// So many steps from the number in the box of a stepper, which reads `typed`.
    Step {
        by: i32,
        typed: String,
    },
    /// User acted on the node with no value: button, chip, card, tab.
    Press,
}

/// Turns one iced control's output into the neutral event the native peers send
/// for the same node: [`UiEvent::Control`] carrying the same [`Edit`].
pub fn to_neutral(node: &NodeId, input: IcedInput) -> UiEvent {
    let input = match input {
        IcedInput::Toggle(on) => Edit::Toggle(on),
        IcedInput::Text(text) => Edit::Text(text),
        IcedInput::Choice(at) => Edit::Choice(at),
        IcedInput::Number(whole) => Edit::Number(whole),
        IcedInput::Step { by, typed } => Edit::Step { by, typed },
        IcedInput::Press => Edit::Press,
    };
    UiEvent::Control {
        node: node.clone(),
        input,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::toolkit::id::Surface;

    #[test]
    fn input_maps_to_neutral_events() {
        let node = NodeId::root(Surface::Preferences).child("control");

        // The events GTK's peers send for the same controls (tessera-ui-gtk
        // factory.rs: check/switch -> Edit::Toggle, entry -> Edit::Text, button ->
        // Edit::Press). The iced side must reach the identical UiEvent::Control.
        let gtk_toggle = UiEvent::Control {
            node: node.clone(),
            input: Edit::Toggle(true),
        };
        let gtk_text = UiEvent::Control {
            node: node.clone(),
            input: Edit::Text("half-typed".into()),
        };
        let gtk_press = UiEvent::Control {
            node: node.clone(),
            input: Edit::Press,
        };

        assert_eq!(to_neutral(&node, IcedInput::Toggle(true)), gtk_toggle);
        assert_eq!(
            to_neutral(&node, IcedInput::Text("half-typed".into())),
            gtk_text
        );
        assert_eq!(to_neutral(&node, IcedInput::Press), gtk_press);
    }
}
