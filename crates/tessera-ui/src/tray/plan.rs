// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows a native status menu realizes, decided without any toolkit: each entry in build
//! order, the index of its action, its key equivalent, the layout its thumbnail draws and why
//! it needs attention. A library walks the plan and only creates its own items.

use tessera_core::layout::LayoutId;

use super::{TrayAction, TrayMenuItem, TrayShortcut};

/// The logical key of a menu item key equivalent; a library spells it its own way.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlanKey {
    /// A character key, in lower case.
    Char(char),
    /// A function key, `F1` to `F35`.
    Function(u8),
    Return,
    Escape,
    Tab,
    BackSpace,
    Space,
    Up,
    Down,
    Left,
    Right,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
}

/// A menu item key equivalent: the key the menu matches and the modifiers it needs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyEquivalent {
    pub key: PlanKey,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

/// The key equivalent of a shortcut hint, `None` for a key the plan has no name for: an entry
/// without a hint is truer than one with a wrong one.
pub fn key_equivalent(shortcut: &TrayShortcut) -> Option<KeyEquivalent> {
    let key = if shortcut.is_character() {
        PlanKey::Char(shortcut.key.to_lowercase().chars().next()?)
    } else if let Some(c) =
        tessera_core::actions::keys::key_of_accelerator(&shortcut.key).and_then(|k| k.character())
    {
        PlanKey::Char(c)
    } else if let Some(number) = shortcut
        .key
        .strip_prefix('F')
        .and_then(|digits| digits.parse::<u8>().ok())
        .filter(|number| (1..=35).contains(number))
    {
        PlanKey::Function(number)
    } else {
        match shortcut.key.as_str() {
            "Return" => PlanKey::Return,
            "Escape" => PlanKey::Escape,
            "Tab" => PlanKey::Tab,
            "BackSpace" => PlanKey::BackSpace,
            "space" => PlanKey::Space,
            "Up" => PlanKey::Up,
            "Down" => PlanKey::Down,
            "Left" => PlanKey::Left,
            "Right" => PlanKey::Right,
            "Insert" => PlanKey::Insert,
            "Delete" => PlanKey::Delete,
            "Home" => PlanKey::Home,
            "End" => PlanKey::End,
            "Page_Up" => PlanKey::PageUp,
            "Page_Down" => PlanKey::PageDown,
            _ => return None,
        }
    };
    Some(KeyEquivalent {
        key,
        control: shortcut.control,
        alt: shortcut.alt,
        shift: shortcut.shift,
        super_key: shortcut.super_key,
    })
}

/// How the provider marks an item, independently of whether it is checked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mark {
    Plain,
    Check,
    Radio,
}

/// One row of a native menu.
#[derive(Debug, PartialEq)]
pub enum MenuEntry<'a> {
    Separator,
    Item {
        title: &'a str,
        enabled: bool,
        checked: bool,
        mark: Mark,
        shortcut: Option<&'a TrayShortcut>,
        /// Index into the action list; only enabled actions have one.
        tag: Option<isize>,
        /// The shortcut hint of the entry, drawn right-aligned.
        key: Option<KeyEquivalent>,
        submenu: Option<Vec<MenuEntry<'a>>>,
        /// The layout the entry stands for: the library draws its thumbnail as the image.
        layout: Option<LayoutId>,
        /// Why the entry needs attention: drawn as a warning symbol and spoken.
        attention: Option<&'a str>,
    },
}

/// The first checked entry, or the index after the group if none is checked.
pub fn selected_radio(entries: &[MenuEntry<'_>]) -> usize {
    entries
        .iter()
        .position(|entry| matches!(entry, MenuEntry::Item { checked: true, .. }))
        .unwrap_or(entries.len())
}

/// The reason replaces the shortcut in a menu with one secondary label. A shortcut would
/// not act when the entry is waiting for the user.
pub fn secondary_label(
    attention: Option<&str>,
    shortcut: Option<&TrayShortcut>,
    spell: impl FnOnce(&TrayShortcut) -> String,
) -> Option<String> {
    attention.map(str::to_owned).or_else(|| shortcut.map(spell))
}

/// The rows for `items` and the actions their tags index, in build order
/// (an item's tag is assigned before its submenu is walked).
pub fn plan_menu(items: &[TrayMenuItem]) -> (Vec<MenuEntry<'_>>, Vec<TrayAction>) {
    fn walk<'a>(
        items: &'a [TrayMenuItem],
        choices: &[usize],
        actions: &mut Vec<TrayAction>,
    ) -> Vec<MenuEntry<'a>> {
        items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                if item.is_separator() {
                    return MenuEntry::Separator;
                }
                let tag = item.action.as_ref().filter(|_| item.enabled).map(|action| {
                    actions.push(action.clone());
                    (actions.len() - 1) as isize
                });
                let mark = if choices.contains(&index) {
                    Mark::Radio
                } else if item.checked || item.action.as_ref().is_some_and(TrayAction::is_checkable)
                {
                    Mark::Check
                } else {
                    Mark::Plain
                };
                MenuEntry::Item {
                    title: &item.label,
                    enabled: item.enabled,
                    checked: item.checked,
                    mark,
                    shortcut: item.shortcut.as_ref(),
                    tag,
                    key: item.shortcut.as_ref().and_then(key_equivalent),
                    submenu: item
                        .is_submenu()
                        .then(|| walk(item.children(), &item.choices, actions)),
                    layout: item.layout,
                    attention: item.attention.as_deref(),
                }
            })
            .collect()
    }
    let mut actions = Vec::new();
    let entries = walk(items, &[], &mut actions);
    (entries, actions)
}

#[cfg(test)]
mod tests;
