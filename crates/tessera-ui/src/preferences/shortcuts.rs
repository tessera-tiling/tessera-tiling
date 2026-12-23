// SPDX-License-Identifier: GPL-3.0-or-later
//! Editable shortcut rows, read from the configured key bindings.

pub mod chord;
mod keycaps;

pub(crate) use keycaps::base_key_text;
pub use keycaps::modifier_label;
pub use keycaps::{keycap_titles, keycap_titles_on};

use tessera_core::actions::chord::ModifierGroup;
use tessera_core::actions::keys::BaseModifier;
use tessera_core::actions::keys::accelerator_key;
use tessera_settings::shortcuts::{Bindings, CommandBinding, KeyBinding, parse_chord};

use tessera_i18n::{BASE_KEYS, FluentArgs, Localizer};

use super::{ShortcutAction, ShortcutsPaneModel};

/// The glyph of the Up arrow key.
pub const KEY_UP: &str = "↑";
/// The glyph of the Down arrow key.
pub const KEY_DOWN: &str = "↓";
/// What joins the keys of a chord.
pub const KEY_JOIN: &str = "+";

/// How many base combinations (`group` 1..=`BASE_GROUP_COUNT`) the page edits.
pub const BASE_GROUP_COUNT: u8 = BASE_KEYS.len() as u8;

/// `modifiers` with the aliases the file also reads (`ctrl`, `alt`, `super`) spelled canonically.
pub(super) fn canonical_modifiers(modifiers: &[String]) -> Vec<String> {
    modifiers
        .iter()
        .map(|name| BaseModifier::from_alias(name).map_or(name.as_str(), |known| known.name()))
        .map(str::to_owned)
        .collect()
}

/// Why a list of modifiers does not serve as a base combination.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModifierGroupError {
    UnknownModifier(String),
    Empty,
    InUse(usize),
    ShiftOnly,
}

/// Why `modifiers` does not serve for the group `group` (1..=4), or `None` when it does.
pub fn modifier_group_error(
    model: &ShortcutsPaneModel,
    group: u8,
    modifiers: &[String],
) -> Option<ModifierGroupError> {
    if let Some(unknown) = modifiers
        .iter()
        .find(|name| !BASE_KEYS.iter().any(|(key, _)| *key == name.as_str()))
    {
        return Some(ModifierGroupError::UnknownModifier(unknown.clone()));
    }
    if modifiers.is_empty() {
        if group <= 2 {
            return Some(ModifierGroupError::Empty);
        }
        let uses = model
            .modifier_group_uses
            .get(usize::from(group).wrapping_sub(1))
            .copied()
            .unwrap_or(0);
        return (uses > 0).then_some(ModifierGroupError::InUse(uses));
    }
    modifiers
        .iter()
        .all(|name| name == "shift")
        .then_some(ModifierGroupError::ShiftOnly)
}

/// What the shortcut editor says about a refused base combination `group` (1..=4).
pub fn modifier_group_error_text(
    localizer: &Localizer,
    group: u8,
    error: &ModifierGroupError,
) -> String {
    let mut args = FluentArgs::new();
    args.set("number", group);
    match error {
        ModifierGroupError::Empty => localizer.text_with("error-ui-modifier-group-empty", &args),
        ModifierGroupError::InUse(count) => {
            args.set("count", *count);
            localizer.text_with("error-ui-modifier-group-in-use", &args)
        }
        // A name outside the four keys cannot be ticked; it is as unusable as shift alone.
        ModifierGroupError::ShiftOnly | ModifierGroupError::UnknownModifier(_) => {
            localizer.text("error-ui-modifier-group-shift-only")
        }
    }
}

/// One base combination as the Shortcuts page shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModifierGroupDescription {
    /// "Base combination 1".
    pub title: String,
    /// "Shortcuts that use it: 23."
    pub uses: String,
    /// Set for a group that is not set: how to create it.
    pub unset: Option<String>,
}

/// The group's introduction, above the four base combinations.
pub fn bases_hint(localizer: &Localizer) -> String {
    localizer.text("ui-shortcuts-bases-hint")
}

/// The four base combinations of `model`, in order.
pub fn describe_modifier_groups(
    localizer: &Localizer,
    model: &ShortcutsPaneModel,
) -> Vec<ModifierGroupDescription> {
    (0..4)
        .map(|n| {
            let mut args = FluentArgs::new();
            args.set("number", super::labels::display_ordinal(n as u32));
            args.set("count", model.modifier_group_uses[n]);
            ModifierGroupDescription {
                title: localizer.text_with("ui-shortcuts-base", &args),
                uses: localizer.text_with("ui-shortcuts-base-uses", &args),
                unset: model.modifier_groups[n]
                    .is_none()
                    .then(|| localizer.text("ui-shortcuts-base-unset")),
            }
        })
        .collect()
}

/// One editable shortcut row.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShortcutRow {
    pub action: ShortcutAction,
    /// Neutral accelerator spelling, for example `<Alt>space`.
    pub accelerator: String,
}

/// Accelerators from the configuration defaults.
pub fn default_shortcuts() -> Vec<ShortcutRow> {
    shortcuts_from_bindings(&Bindings::default())
}

pub(super) fn shortcuts_from_bindings(bindings: &Bindings) -> Vec<ShortcutRow> {
    ShortcutAction::ALL
        .iter()
        .copied()
        .map(|action| ShortcutRow {
            action,
            accelerator: accelerator_of(bindings, action.action_id()),
        })
        .collect()
}

/// The accelerator of the command `id`, as `ShortcutRow::accelerator` spells
/// it; empty when the command is off or has no binding.
pub(super) fn accelerator_of(bindings: &Bindings, id: &str) -> String {
    bindings
        .commands
        .get(id)
        .and_then(|binding| match binding {
            CommandBinding::Key(binding) => accelerator_spelling(bindings, binding),
            CommandBinding::Disabled => None,
        })
        .unwrap_or_default()
}

fn accelerator_spelling(bindings: &Bindings, binding: &KeyBinding) -> Option<String> {
    let chord = parse_chord(binding).ok()?;
    let mut modifiers = Vec::new();
    for group in chord.groups {
        let slot = match group {
            ModifierGroup::Mod1 => Some(&bindings.mod1),
            ModifierGroup::Mod2 => Some(&bindings.mod2),
            ModifierGroup::Mod3 => Some(bindings.mod3.as_ref()?),
            ModifierGroup::Mod4 => Some(bindings.mod4.as_ref()?),
            _ => None,
        };
        if let Some(slot) = slot {
            if slot.is_empty() {
                return None;
            }
            for name in slot {
                let parsed = parse_chord(&KeyBinding {
                    modifier: name.clone(),
                    key: "a".into(),
                })
                .ok()?;
                for modifier in parsed.groups {
                    if matches!(
                        modifier,
                        ModifierGroup::Mod1
                            | ModifierGroup::Mod2
                            | ModifierGroup::Mod3
                            | ModifierGroup::Mod4
                    ) {
                        return None;
                    }
                    if !modifiers.contains(&modifier) {
                        modifiers.push(modifier);
                    }
                }
            }
        } else if !modifiers.contains(&group) {
            modifiers.push(group);
        }
    }
    let mods = chord::ChordMods {
        control: modifiers.contains(&ModifierGroup::Control),
        alt: modifiers.contains(&ModifierGroup::Alt),
        shift: modifiers.contains(&ModifierGroup::Shift),
        super_key: modifiers.contains(&ModifierGroup::Super),
    };
    let key = accelerator_key(&chord.key)?;
    chord::accelerator_of(mods, chord::ChordKey::from_name(&key)?)
}

/// The combination as the keys a person presses, in the words of the
/// localizer's language: modifiers in the order Ctrl, Alt, Shift, Super, then
/// the key (`Ctrl+Alt+Espaço`). `None` when `accelerator` is not a
/// combination the shortcut syntax can parse, so the caller shows it as it is.
/// The unqualified key names are used when no session presentation is supplied.
///
/// The keys come back one by one, so each provider can draw them its own way
/// (a key chip) and join them with its own separator.
pub fn combination_keys(
    accelerator: &str,
    localizer: &tessera_i18n::Localizer,
) -> Option<Vec<String>> {
    keys_on(
        crate::preferences::ModifierNames::default(),
        accelerator,
        localizer,
    )
}

/// [`combination_keys`] as a session that names modifiers `names` names the Super key.
pub(crate) fn keys_on(
    names: crate::preferences::ModifierNames,
    accelerator: &str,
    localizer: &tessera_i18n::Localizer,
) -> Option<Vec<String>> {
    let shortcut = crate::tray::TrayShortcut::parse(accelerator)?;
    let mut keys: Vec<String> = BASE_KEYS
        .iter()
        .zip([shortcut.control, shortcut.alt, shortcut.shift])
        .filter(|(_, on)| *on)
        .map(|((_, id), _)| id.text(localizer))
        .collect();
    if shortcut.super_key {
        keys.push(modifier_label(BaseModifier::Super.name(), names, localizer));
    }
    keys.push(key_name(&shortcut.key, localizer));
    Some(keys)
}

/// [`combination_keys`] joined with `+` (`Ctrl+Alt+Espaço`).
pub fn combination_label(accelerator: &str, localizer: &tessera_i18n::Localizer) -> Option<String> {
    combination_keys(accelerator, localizer).map(|keys| keys.join(KEY_JOIN))
}

/// One key as a person reads it: a word from the catalog, an arrow, a
/// function key as it is, or a single character in capitals. Named-key and
/// punctuation identities come from the core vocabulary.
pub(crate) fn key_name(key: &str, localizer: &tessera_i18n::Localizer) -> String {
    use tessera_core::actions::keys::key_of_accelerator;

    let Some(core_key) = key_of_accelerator(key) else {
        return if key.chars().count() == 1 {
            key.to_uppercase()
        } else {
            key.to_owned()
        };
    };
    if let Some(character) = core_key.character() {
        return character.to_uppercase().collect();
    }
    let catalog_key = match core_key.name() {
        "space" => "ui-key-space",
        "Return" => "ui-key-return",
        "Escape" => "ui-key-escape",
        "Tab" => "ui-key-tab",
        "BackSpace" => "ui-key-backspace",
        "Delete" => "ui-key-delete",
        "Insert" => "ui-key-insert",
        "Home" => "ui-key-home",
        "End" => "ui-key-end",
        "Page_Up" => "ui-key-page-up",
        "Page_Down" => "ui-key-page-down",
        "Left" => return "←".to_owned(),
        "Right" => return "→".to_owned(),
        "Up" => return KEY_UP.to_owned(),
        "Down" => return KEY_DOWN.to_owned(),
        _ => return key.to_owned(),
    };
    localizer.text(catalog_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(accelerator: &str, locale: &str) -> Option<String> {
        combination_label(accelerator, &tessera_i18n::Localizer::with_locale(locale))
    }

    #[test]
    fn modifiers_come_in_the_canonical_order_whatever_the_spelling() {
        assert_eq!(
            keys_on(
                crate::preferences::ModifierNames::Super,
                "<Super><Shift><Alt><Control>j",
                &tessera_i18n::Localizer::with_locale("en")
            )
            .map(|keys| keys.join(KEY_JOIN))
            .as_deref(),
            Some("Ctrl+Alt+Shift+Super+J")
        );
    }

    #[test]
    fn key_names_follow_the_language() {
        assert_eq!(
            label("<Control>space", "pt-BR").as_deref(),
            Some("Ctrl+Espaço")
        );
        assert_eq!(label("<Control>space", "en").as_deref(), Some("Ctrl+Space"));
        assert_eq!(
            label("<Shift>Page_Up", "de").as_deref(),
            Some("Umschalt+Bild auf")
        );
        assert_eq!(label("<Alt>Return", "fr").as_deref(), Some("Alt+Entrée"));
    }

    #[test]
    fn arrows_function_keys_and_characters_read_plainly() {
        assert_eq!(label("<Alt>Left", "en").as_deref(), Some("Alt+←"));
        assert_eq!(label("<Alt>F5", "en").as_deref(), Some("Alt+F5"));
        assert_eq!(label("<Control>comma", "en").as_deref(), Some("Ctrl+,"));
        assert_eq!(label("<Control>a", "en").as_deref(), Some("Ctrl+A"));
        assert_eq!(
            label("<Control>bracketleft", "en").as_deref(),
            Some("Ctrl+[")
        );
    }

    #[test]
    fn a_name_the_syntax_cannot_parse_is_left_to_the_caller() {
        assert_eq!(label("<Hyper>j", "en"), None);
        assert_eq!(label("", "en"), None);
    }

    #[test]
    fn the_super_key_reads_the_session_modifier_name() {
        use crate::preferences::ModifierNames;
        for locale in tessera_i18n::shipped_locales() {
            let localizer = tessera_i18n::Localizer::with_locale(locale);
            let super_key = |names| keys_on(names, "<Super>j", &localizer).unwrap()[0].clone();
            assert_eq!(super_key(ModifierNames::Win), "Win", "{locale}");
            assert_eq!(super_key(ModifierNames::Glyphs), "\u{2318}", "{locale}");
            assert_eq!(super_key(ModifierNames::Super), "Super", "{locale}");
        }
    }

    #[test]
    fn every_language_names_every_special_key() {
        for locale in tessera_i18n::shipped_locales() {
            let localizer = tessera_i18n::Localizer::with_locale(locale);
            for accelerator in [
                "<Control><Alt><Shift><Super>space",
                "<Control>Return",
                "<Control>Escape",
                "<Control>Tab",
                "<Control>BackSpace",
                "<Control>Delete",
                "<Control>Insert",
                "<Control>Home",
                "<Control>End",
                "<Control>Page_Up",
                "<Control>Page_Down",
            ] {
                let keys = combination_keys(accelerator, &localizer).unwrap();
                assert!(
                    keys.iter().all(|key| !key.starts_with("ui-key-")),
                    "{locale}: {accelerator} has a missing key name: {keys:?}"
                );
            }
        }
    }
}
