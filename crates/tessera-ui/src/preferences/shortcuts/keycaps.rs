// SPDX-License-Identifier: GPL-3.0-or-later
//! The key caps of a combination, declared by the core so a library draws them and splits
//! nothing.

use tessera_core::actions::keys::BaseModifier;
use tessera_i18n::{BASE_KEYS, Localizer};

use super::keys_on;
use crate::preferences::ModifierNames;
use crate::toolkit::component::TextRef;
use crate::tray::TrayShortcut;

/// The catalogue label or glyph for a modifier key in a session that names modifiers `names`.
pub(crate) fn base_key_text(id: tessera_i18n::Message, names: ModifierNames) -> TextRef {
    if names == ModifierNames::Glyphs
        && let Some((name, _)) = BASE_KEYS.iter().find(|(_, key)| *key == id)
        && let Some(glyph) = modifier_glyph(name)
    {
        return TextRef::verbatim(glyph);
    }
    TextRef::new(modifier_message_id(id, names))
}

fn modifier_message_id(id: tessera_i18n::Message, names: ModifierNames) -> tessera_i18n::Message {
    match (id, names) {
        (tessera_i18n::ids::UI_KEY_SUPER, ModifierNames::Win) => tessera_i18n::ids::UI_KEY_WIN,
        _ => id,
    }
}

/// A localized modifier name or native glyph for a shortcut summary.
pub fn modifier_label(key: &str, names: ModifierNames, localizer: &Localizer) -> String {
    let name = BaseModifier::from_alias(key).map_or_else(|| key, |modifier| modifier.name());
    if names == ModifierNames::Glyphs
        && let Some(glyph) = modifier_glyph(name)
    {
        return glyph.to_owned();
    }
    BASE_KEYS.iter().find(|(key, _)| *key == name).map_or_else(
        || key.to_owned(),
        |(_, id)| modifier_message_id(*id, names).text(localizer),
    )
}

/// The keys of a combination as one text: glyphs stand side by side, names are joined with `+`.
pub(crate) fn joined(names: ModifierNames, keys: &[String]) -> String {
    keys.join(if names == ModifierNames::Glyphs {
        ""
    } else {
        super::KEY_JOIN
    })
}

/// The sole glyph table for modifiers and special keys, keyed by its name in [`BASE_KEYS`] or
/// the shortcut syntax.
fn modifier_glyph(key: &str) -> Option<&'static str> {
    match key {
        "control" => Some("\u{2303}"),
        "option" => Some("\u{2325}"),
        "shift" => Some("\u{21e7}"),
        "command" => Some("\u{2318}"),
        "Escape" => Some("\u{238b}"),
        "Tab" => Some("\u{21e5}"),
        "BackSpace" => Some("\u{232b}"),
        "Delete" => Some("\u{2326}"),
        _ => None,
    }
}

/// The keys of a combination with the default modifier names; see [`keycap_titles_on`].
#[must_use]
pub fn keycap_titles(accelerator: &str, localizer: &Localizer) -> Vec<String> {
    keycap_titles_on(ModifierNames::default(), accelerator, localizer)
}

/// The keys of a combination in a session that names modifiers `names`, one title per key.
/// With glyphs: `⌃⌥⇧⌘` in that order (a glyph each) then the key (`["⌥", "⇧", "Space"]`).
/// Otherwise: the key names (`["Alt", "Shift", "Space"]`, "Win" or "Super" for the Super key).
/// Empty when there is no combination; the name as it is when the shortcut syntax cannot parse
/// it.
#[must_use]
pub fn keycap_titles_on(
    names: ModifierNames,
    accelerator: &str,
    localizer: &Localizer,
) -> Vec<String> {
    if accelerator.is_empty() {
        return Vec::new();
    }
    let (Some(shortcut), Some(keys)) = (
        TrayShortcut::parse(accelerator),
        keys_on(names, accelerator, localizer),
    ) else {
        return vec![accelerator.to_owned()];
    };
    if names != ModifierNames::Glyphs {
        return keys;
    }
    let modifiers = [
        shortcut.control,
        shortcut.alt,
        shortcut.shift,
        shortcut.super_key,
    ];
    let mut titles: Vec<String> = BASE_KEYS
        .iter()
        .zip(modifiers)
        .filter(|(_, on)| *on)
        .map(|((name, _), _)| modifier_glyph(name).unwrap_or(name).to_owned())
        .collect();
    titles.push(match modifier_glyph(&shortcut.key) {
        Some(glyph) => glyph.to_owned(),
        None => keys.last().cloned().unwrap_or(shortcut.key),
    });
    titles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_key_labels_follow_the_session_modifier_names() {
        assert_eq!(
            base_key_text(tessera_i18n::ids::UI_KEY_SUPER, ModifierNames::Glyphs),
            TextRef::verbatim("\u{2318}")
        );
        assert_eq!(
            base_key_text(tessera_i18n::ids::UI_KEY_SUPER, ModifierNames::Win),
            TextRef::new(tessera_i18n::ids::UI_KEY_WIN)
        );
        assert_eq!(
            base_key_text(tessera_i18n::ids::UI_KEY_SUPER, ModifierNames::Super),
            TextRef::new(tessera_i18n::ids::UI_KEY_SUPER)
        );
        assert_eq!(
            base_key_text(tessera_i18n::ids::UI_KEY_ALT, ModifierNames::Win),
            TextRef::new(tessera_i18n::ids::UI_KEY_ALT)
        );
    }
    #[test]
    fn only_glyph_sessions_draw_glyphs() {
        let en = Localizer::with_locale("en");
        let on = |names, accelerator| keycap_titles_on(names, accelerator, &en);
        assert_eq!(
            on(ModifierNames::Glyphs, "<Control><Super>Escape"),
            ["\u{2303}", "\u{2318}", "\u{238b}"]
        );
        assert_eq!(
            on(ModifierNames::Super, "<Control><Super>Escape"),
            ["Ctrl", "Super", "Esc"]
        );
        assert_eq!(on(ModifierNames::Win, "<Alt><Super>j"), ["Alt", "Win", "J"]);
        assert!(on(ModifierNames::Super, "").is_empty());
    }
    #[test]
    fn summary_labels_follow_the_session_modifier_names() {
        let en = Localizer::with_locale("en");
        let de = Localizer::with_locale("de");
        assert_eq!(
            modifier_label("option", ModifierNames::Glyphs, &en),
            "\u{2325}"
        );
        assert_eq!(
            modifier_label("command", ModifierNames::Win, &en),
            en.text("ui-key-win")
        );
        assert_eq!(
            modifier_label("command", ModifierNames::Super, &en),
            en.text("ui-key-super")
        );
        assert_eq!(
            modifier_label("control", ModifierNames::Win, &de),
            de.text("ui-key-ctrl")
        );
    }
}
