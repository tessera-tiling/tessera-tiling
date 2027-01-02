// SPDX-License-Identifier: GPL-3.0-or-later
//! Decisions for key presses reported by native peers.
use tessera_core::actions::keys::BaseModifier;
use tessera_i18n::{Localizer, ids};

use crate::preferences::{ModifierNames, edit::Edit, modifier_label};
use crate::toolkit::{
    component::{NodeKind, Symbol, TextRef},
    id::NodeId,
};

pub const UNDO_SHORTCUT: &str = "Ctrl+Z";
pub const CLOSED_MOVE_INDEX: i32 = 0;

pub const fn routes_undo(chord: bool, editing: bool, recording: bool, question: bool) -> bool {
    chord && !editing && !recording && !question
}

pub fn undo_from_entries(focus: &[bool]) -> bool {
    routes_undo(true, focus.contains(&true), false, false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressEdit {
    Press,
    Toggle(bool),
}

#[derive(Clone, Copy)]
pub enum Activation {
    Button,
    Switch(bool),
    Radio,
}

impl Activation {
    pub const fn input(self) -> PressEdit {
        match self {
            Self::Button => PressEdit::Press,
            Self::Switch(value) => PressEdit::Toggle(!value),
            Self::Radio => PressEdit::Toggle(true),
        }
    }
}

/// The keyboard activation of a row whose own ID is its control.
pub const fn row_keyboard_activation(
    kind: NodeKind,
    look: crate::toolkit::component::Look,
) -> Option<PressEdit> {
    match (kind, look) {
        (NodeKind::ListRow, crate::toolkit::component::Look::CycleRow) => {
            Some(Activation::Button.input())
        }
        _ => None,
    }
}

pub const fn button_edit(kind: NodeKind) -> Edit {
    match kind {
        NodeKind::ShortcutRecorder => Edit::Toggle(true),
        _ => Edit::Press,
    }
}

pub const fn checked_edit(kind: NodeKind) -> Edit {
    match kind {
        NodeKind::Chip => Edit::Press,
        _ => Edit::Toggle(true),
    }
}

pub fn option_edit(
    has_radios: bool,
    radio: Option<&NodeId>,
    popup: Option<&NodeId>,
    index: usize,
) -> Option<(NodeId, Edit)> {
    if has_radios {
        radio.map(|node| (node.clone(), Edit::Toggle(true)))
    } else {
        popup.map(|node| (node.clone(), Edit::Choice(index)))
    }
}

pub fn sidebar_stop<T: Copy + PartialEq>(
    tabs: impl IntoIterator<Item = (T, bool)>,
    current: Option<T>,
) -> Option<T> {
    let mut first = None;
    let mut open = None;
    for (id, is_open) in tabs {
        if Some(id) == current {
            return Some(id);
        }
        first.get_or_insert(id);
        if is_open {
            open.get_or_insert(id);
        }
    }
    open.or(first)
}

pub fn arrow_choice(selected: Option<usize>, len: usize, reverse: bool) -> Option<usize> {
    let at = selected.filter(|&at| at < len)?;
    Some(wrapped(at, len, reverse))
}

/// Whether the Up or Down arrow goes backwards: Up goes back in a list and raises a number.
pub const fn vertical_goes_back(up: bool, number: bool) -> bool {
    up != number
}

fn wrapped(at: usize, len: usize, reverse: bool) -> usize {
    (at + if reverse { len - 1 } else { 1 }) % len
}

pub fn menu_key(
    marked: &mut Option<usize>,
    len: usize,
    activate: bool,
    reverse: bool,
) -> Option<usize> {
    if activate {
        if let Some(index) = marked.take() {
            return Some(index);
        }
        *marked = Some(0);
    } else if let Some(index) = marked {
        *index = wrapped(*index, len, reverse);
    }
    None
}

#[derive(Clone, Copy)]
pub enum MenuInput {
    Escape,
    IgnoredPress,
    Blur,
    Release,
    Control,
    Drag,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuDismissal {
    First,
    Window,
    Keep,
}

pub const fn menu_dismissal(event: MenuInput) -> MenuDismissal {
    match event {
        MenuInput::Escape => MenuDismissal::First,
        MenuInput::IgnoredPress
        | MenuInput::Blur
        | MenuInput::Release
        | MenuInput::Control
        | MenuInput::Drag => MenuDismissal::Window,
        MenuInput::Other => MenuDismissal::Keep,
    }
}

pub const fn closes_after_escape(handled: bool) -> bool {
    !handled
}

pub const fn settings_action_link(link: bool, symbol: Option<Symbol>, kind: NodeKind) -> bool {
    link || matches!(symbol, Some(Symbol::Disclosure)) || matches!(kind, NodeKind::Link)
}

pub fn recorder_text(text: &TextRef, localizer: &Localizer, names: ModifierNames) -> String {
    let line = text.resolve(localizer);
    if text.id == ids::UI_SHORTCUT_NEEDS_MODIFIER.as_str() {
        let name = |names| modifier_label(BaseModifier::Super.name(), names, localizer);
        line.replacen(&name(ModifierNames::Super), &name(names), 1)
    } else {
        line
    }
}

#[cfg(test)]
mod row_keyboard;
