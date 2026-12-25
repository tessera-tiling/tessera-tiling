// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule that turns what the user did to a control node into the preference it changes.
//! A peer only reads its native control and sends [`UiEvent::Control`](super::event::UiEvent)
//! with an [`Edit`]; it never decides which change that is.

use tessera_i18n::Localizer;

use super::component::{NodeKind, NodeState, TreeNode};
use crate::preferences::edit::{Edit, change_for, option_ids, slider_error_message};
use crate::preferences::{FieldError, PreferencesChange, PreferencesModel};

/// What a copy button asks the window to copy: the text to put on the clipboard and the
/// catalog id of the message that confirms it. Every copy button of every surface uses it: the
/// library writes the clipboard and shows the message, and keeps no rule of its own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CopyRequest {
    /// The text to put on the clipboard.
    pub text: String,
    /// The catalog id of the message that confirms the copy.
    pub confirmation: tessera_i18n::Message,
}

/// `input` on `node` with a step of a number worked out. The step starts from the number in the
/// box, so a number typed and not confirmed counts first; it ends at the limits of the range. A
/// text that is no number of the range is not stepped from: it comes back as typed, to be refused
/// with its reason. Any other input comes back as it is.
#[must_use]
pub fn stepped(node: &TreeNode, input: Edit) -> Edit {
    let (Edit::Step { by, typed }, NodeState::Number(number)) = (&input, &node.state) else {
        return input;
    };
    let from = if *typed == number.shown_text() && number.draft.is_none() {
        Some(number.knob_value())
    } else {
        typed
            .trim()
            .parse()
            .ok()
            .filter(|value| (number.low..=number.high).contains(value))
    };
    let Some(from) = from else {
        return Edit::Text(typed.clone());
    };
    let way = by.unsigned_abs().saturating_mul(number.step);
    let to = if *by < 0 {
        from.saturating_sub(way)
    } else {
        from.saturating_add(way)
    };
    Edit::Number(to.clamp(number.low, number.high))
}

/// The change that `input` on `node` asks for, or the rejection of the input. It is `None`
/// when the node is disabled, is not a control of a Preferences row, or `input` does not fit
/// its kind. A [`NodeKind::Switch`] takes a toggle, a [`NodeKind::Radio`] a toggle on, a
/// [`NodeKind::Choice`] an index into its options, a [`NodeKind::Entry`] or a
/// [`NodeKind::TextField`] text and a [`NodeKind::Number`] a number from its knob or the text
/// of its box: a text that is not a whole number, or a value outside the range of its
/// [`NodeState::Number`], is refused with the reason the control names.
pub fn control_change(
    node: &TreeNode,
    input: Edit,
    prefs: &PreferencesModel,
    localizer: &Localizer,
) -> Option<Result<PreferencesChange, FieldError>> {
    if !node.enabled {
        return None;
    }
    let id = node.id.key("row")?;
    let edit = match (node.kind, input) {
        (NodeKind::Switch, edit @ Edit::Toggle(_))
        | (NodeKind::Choice, edit @ Edit::Choice(_))
        | (NodeKind::Entry | NodeKind::TextField | NodeKind::Color, edit @ Edit::Text(_))
        | (NodeKind::Number, edit @ Edit::Number(_)) => edit,
        (NodeKind::Number, Edit::Text(text)) => match text.trim().parse() {
            Ok(value) => Edit::Number(value),
            Err(_) => return Some(Err(FieldError::new(slider_error_message(id)))),
        },
        (NodeKind::Radio, Edit::Toggle(true)) => {
            // The option's key is the catalog id of its label, whatever language it reads in.
            let key = node.id.key("option")?;
            Edit::Choice(
                option_ids(id, prefs)?
                    .iter()
                    .position(|option| option.as_str() == key)?,
            )
        }
        _ => return None,
    };
    if let (NodeState::Number(number), Edit::Number(value)) = (&node.state, &edit)
        && !(number.low..=number.high).contains(value)
    {
        return Some(Err(FieldError::new(slider_error_message(id))));
    }
    change_for(id, edit, prefs, localizer)
}
