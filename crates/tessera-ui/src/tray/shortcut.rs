// SPDX-License-Identifier: GPL-3.0-or-later
//! The key combination shown as a hint on a menu entry, parsed with the same
//! accelerator syntax used by shortcut preferences. Menu hints do not register shortcuts.

use crate::preferences::shortcuts::{KEY_JOIN, key_name};
use tessera_core::actions::chord::{PrimaryModifier, parse_shortcut_accelerator};
use tessera_core::actions::keys::BaseModifier;
use tessera_i18n::Localizer;

/// A shortcut hint on a menu entry. It only decorates: the combination itself
/// is registered by the shortcut backend, never by the menu.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayShortcut {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
    /// The key as the accelerator spells it: one character (`t`) or a name (`Page_Up`, `F5`).
    pub key: String,
}

impl TrayShortcut {
    /// Parses `<Control><Alt><Shift>t` with the shared accelerator grammar;
    /// whatever it refuses is `None`. Preferences store an explicit modifier.
    pub fn parse(accelerator: &str) -> Option<Self> {
        let (key, modifiers) =
            parse_shortcut_accelerator(accelerator, PrimaryModifier::Control).ok()?;
        let has = |modifier| {
            modifiers
                .iter()
                .any(|name| BaseModifier::from_alias(name) == Some(modifier))
        };
        Some(Self {
            control: has(BaseModifier::Control),
            alt: has(BaseModifier::Alt),
            shift: has(BaseModifier::Shift),
            super_key: has(BaseModifier::Super),
            key,
        })
    }

    /// Whether the key is a single character (`t`).
    pub fn is_character(&self) -> bool {
        self.key.chars().count() == 1
    }

    /// The key as menus write it: a single letter in capitals, a name unchanged.
    fn key_label(&self) -> String {
        if self.is_character() {
            self.key.to_uppercase()
        } else {
            self.key.clone()
        }
    }

    /// The modifier names, in reading order.
    fn modifier_names(&self) -> impl Iterator<Item = &'static str> {
        [
            (self.control, "Control"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.super_key, "Super"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
    }

    /// Encodes the shortcut for the selected menu presentation.
    pub fn menu_keys(&self, drawn: &crate::toolkit::drawn::DrawnValues) -> Vec<String> {
        if *drawn == crate::toolkit::drawn::DrawnValues::for_design(crate::Design::Kde) {
            self.qt_menu_keys()
        } else {
            self.dbusmenu_keys()
        }
    }

    /// Punctuation in a Qt key sequence uses the character.
    pub fn qt_menu_keys(&self) -> Vec<String> {
        let mut keys = self.dbusmenu_keys();
        if let Some(c) =
            tessera_core::actions::keys::key_of_accelerator(&self.key).and_then(|k| k.character())
            && let Some(last) = keys.last_mut()
        {
            *last = c.to_string();
        }
        keys
    }
    /// The modifier names followed by the key, in reading order.
    pub fn dbusmenu_keys(&self) -> Vec<String> {
        self.modifier_names()
            .map(str::to_owned)
            .chain([self.key_label()])
            .collect()
    }

    /// The combination as a person reads it (`Ctrl+Alt+Shift+T`), with each part named by
    /// `name` when available and by the localizer otherwise. The rendered shortcut label.
    pub fn display_with(
        &self,
        localizer: &Localizer,
        name: impl Fn(ShortcutPart<'_>) -> Option<String>,
    ) -> String {
        let mut parts: Vec<String> = [
            (self.control, ShortcutPart::Control, "ui-key-ctrl"),
            (self.alt, ShortcutPart::Alt, "ui-key-alt"),
            (self.shift, ShortcutPart::Shift, "ui-key-shift"),
            (self.super_key, ShortcutPart::Super, "ui-key-super"),
        ]
        .into_iter()
        .filter(|(on, ..)| *on)
        .map(|(_, part, id)| name(part).unwrap_or_else(|| localizer.text(id)))
        .collect();
        parts.push(
            name(ShortcutPart::Key(&self.key)).unwrap_or_else(|| key_name(&self.key, localizer)),
        );
        parts.join(KEY_JOIN)
    }

    /// [`Self::display_with`] with only the catalog names.
    pub fn display(&self, localizer: &Localizer) -> String {
        self.display_with(localizer, |_| None)
    }
}

/// One part of a shortcut with an optional catalog-provided name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutPart<'a> {
    Control,
    Alt,
    Shift,
    Super,
    /// The key as the accelerator spells it (`t`, `Page_Up`, `F5`).
    Key(&'a str),
}

#[cfg(test)]
mod tests {
    use super::TrayShortcut;
    use crate::parse_shortcut;
    use tessera_core::actions::chord::PrimaryModifier;

    #[test]
    fn one_accelerator_grammar_serves_prefs_and_tray() {
        for text in [
            "<Control><Alt>t",
            "<Super>Page_Up",
            "<Alt>F5",
            "<Control>enter",
            "<Shift>t",
            "<Alt><Alt>t",
            "<Control>nonsense",
            "<Control>",
            "t",
            "",
        ] {
            let accepted = parse_shortcut(text, PrimaryModifier::Control)
                .map(|rendered| {
                    TrayShortcut::parse(&rendered).expect("a rendered accelerator parses")
                })
                .is_ok();
            assert_eq!(TrayShortcut::parse(text).is_some(), accepted, "{text:?}");
        }
    }

    #[test]
    fn keys_read_control_alt_shift_whatever_order_the_accelerator_wrote() {
        for text in ["<Shift><Control><Alt>t", "<Alt><Shift><Control>t"] {
            let keys = TrayShortcut::parse(text).expect("parses").dbusmenu_keys();
            assert_eq!(keys, ["Control", "Alt", "Shift", "T"], "{text}");
        }
    }
}
