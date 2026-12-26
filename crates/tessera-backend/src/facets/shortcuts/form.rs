// SPDX-License-Identifier: GPL-3.0-or-later
//! The form a chord is registered in: what the platform compares when keys are pressed.

use tessera_core::actions::keys;

use super::{KeyChord, Modifiers};

/// What one key types in the keyboard layout in use: a character, or the name of a dead key
/// (`dead_diaeresis`). Empty when it types neither.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutKey {
    pub plain: String,
    pub shifted: String,
}

/// What a platform compares with a registered shortcut when keys are pressed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ShortcutForm<'a> {
    /// The key and every modifier held.
    #[default]
    Key,
    /// What the keys type in this layout. Shift counts only with a letter: for any other key it
    /// is already in the character.
    Typed(&'a [LayoutKey]),
}

impl ShortcutForm<'_> {
    /// The chord to register so that the keys of `chord` trigger it. A chord without Shift, with
    /// a key that types no character or with a character the layout does not have stays as it is.
    #[must_use]
    pub fn chord(self, chord: &KeyChord) -> KeyChord {
        self.typed(chord).unwrap_or_else(|| chord.clone())
    }

    fn typed(self, chord: &KeyChord) -> Option<KeyChord> {
        let Self::Typed(layout) = self else {
            return None;
        };
        if !chord.modifiers.shift {
            return None;
        }
        let character = keys::character_of(&chord.key)?.to_string();
        let key = layout
            .iter()
            .find(|key| key.plain == character)
            .or_else(|| layout.iter().find(|key| key.shifted == character))?;
        if key.shifted.is_empty() || key.shifted == key.plain {
            return None;
        }
        let mut characters = key.shifted.chars();
        let letter =
            characters.next().is_some_and(char::is_alphabetic) && characters.next().is_none();
        Some(KeyChord {
            key: key.shifted.to_lowercase(),
            modifiers: Modifiers {
                shift: letter,
                ..chord.modifiers
            },
        })
    }
}

/// The keys of layout `current` as KDE reads them for a shortcut. A key that types no Latin-1
/// character with Shift (a dead key, a letter of another script) stands for what the first
/// other layout types there, unless a layout before that one has that character on a key of its
/// own. `layouts` are all the layouts in the order of the person, each with the same keys in the
/// same order.
#[must_use]
pub fn latin_keys(layouts: &[Vec<LayoutKey>], current: usize) -> Vec<LayoutKey> {
    let latin = |text: &str| {
        let mut characters = text.chars();
        matches!(characters.next(), Some('\u{20}'..='\u{ff}')) && characters.next().is_none()
    };
    let Some(keys) = layouts.get(current) else {
        return Vec::new();
    };
    let borrowed = |position: usize| {
        let (found, text) = layouts.iter().enumerate().find_map(|(index, layout)| {
            let text = &layout.get(position)?.shifted;
            (index != current && latin(text)).then_some((index, text))
        })?;
        let taken = layouts[..found]
            .iter()
            .flatten()
            .any(|key| key.plain == *text);
        (!taken).then(|| text.clone())
    };
    keys.iter()
        .enumerate()
        .map(|(position, key)| {
            let mut key = key.clone();
            if !key.shifted.is_empty()
                && !latin(&key.shifted)
                && let Some(text) = borrowed(position)
            {
                key.shifted = text;
            }
            key
        })
        .collect()
}

/// Whether an entry of the shortcut list of the system is still Tessera's to change or remove:
/// it holds exactly the keys Tessera gave it (none, for a new one). Other keys are the person's
/// choice and stay.
#[must_use]
pub fn entry_is_unchanged<K: PartialEq>(held: &[K], given: &[K]) -> bool {
    held == given
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_the_person_chose_stay() {
        assert!(entry_is_unchanged(&[5], &[5]));
        assert!(entry_is_unchanged::<i32>(&[], &[]));
        assert!(!entry_is_unchanged(&[6], &[5]));
        assert!(!entry_is_unchanged(&[5, 6], &[5]));
        assert!(!entry_is_unchanged(&[6], &[]));
    }

    /// The keys of a layout, each as what it types without and with Shift.
    fn layout(keys: &[(&str, &str)]) -> Vec<LayoutKey> {
        keys.iter()
            .map(|(plain, shifted)| LayoutKey {
                plain: (*plain).to_owned(),
                shifted: (*shifted).to_owned(),
            })
            .collect()
    }

    fn registered(layout: &[LayoutKey], key: &str, shift: bool) -> (String, bool) {
        let modifiers = Modifiers {
            alt: true,
            shift,
            ..Modifiers::NONE
        };
        let chord = ShortcutForm::Typed(layout).chord(&KeyChord {
            key: key.to_owned(),
            modifiers,
        });
        assert!(chord.modifiers.alt, "the other modifiers stay");
        (chord.key, chord.modifiers.shift)
    }

    #[test]
    fn a_sign_with_shift_is_registered_as_the_character_the_keys_type() {
        let us = layout(&[("j", "J"), ("1", "!"), ("/", "?"), (",", "<")]);
        let abnt2 = layout(&[("j", "J"), ("6", "dead_diaeresis"), ("/", "?"), ("ç", "Ç")]);
        let german = layout(&[("3", "§"), ("7", "/"), ("ß", "?"), (",", ";")]);
        let french = layout(&[("&", "1"), ("é", "2"), (":", "/"), (",", "?")]);
        for (name, layout, key, expected) in [
            ("us", &us, "1", "!"),
            ("us", &us, "/", "?"),
            ("us", &us, "slash", "?"),
            ("us", &us, "comma", "<"),
            ("abnt2", &abnt2, "/", "?"),
            ("abnt2", &abnt2, "6", "dead_diaeresis"),
            ("german", &german, "/", "/"),
            ("german", &german, "3", "§"),
            ("german", &german, ",", ";"),
            ("french", &french, "1", "1"),
            ("french", &french, "2", "2"),
            ("french", &french, "/", "/"),
        ] {
            assert_eq!(
                registered(layout, key, true),
                (expected.to_owned(), false),
                "{name} {key}"
            );
        }
    }

    #[test]
    fn a_letter_keeps_shift_and_every_other_chord_stays_as_it_is() {
        let layout = layout(&[("j", "J"), ("/", "?"), ("*", "*"), ("#", "")]);
        assert_eq!(registered(&layout, "J", true), ("j".to_owned(), true));
        for (key, shift) in [
            ("/", false),
            ("space", true),
            ("Return", true),
            ("f5", true),
            ("=", true),
            ("*", true),
            ("#", true),
        ] {
            assert_eq!(registered(&layout, key, shift), (key.to_owned(), shift));
        }
    }

    #[test]
    fn a_dead_key_stands_for_what_another_layout_types_there() {
        let us = layout(&[("6", "^"), ("`", "~")]);
        let abnt2 = layout(&[("6", "dead_diaeresis"), ("'", "\"")]);
        let form = |layouts: &[Vec<LayoutKey>], current| {
            registered(&latin_keys(layouts, current), "6", true).0
        };
        assert_eq!(form(&[us.clone(), abnt2.clone()], 1), "^", "us first");
        assert_eq!(form(&[abnt2.clone(), us.clone()], 0), "^", "us second");
        assert_eq!(form(std::slice::from_ref(&abnt2), 0), "dead_diaeresis");
        assert_eq!(form(&[us, abnt2.clone()], 0), "^", "us in use");
        // A layout before the lender types the character on a key of its own.
        let taken = layout(&[("6", "dead_diaeresis"), ("^", "¨")]);
        let lender = layout(&[("6", "^"), ("`", "~")]);
        assert_eq!(form(&[taken, lender], 0), "dead_diaeresis");
    }

    #[test]
    fn a_platform_that_compares_keys_registers_every_chord_as_it_is() {
        let chord = KeyChord {
            key: "/".to_owned(),
            modifiers: Modifiers {
                alt: true,
                shift: true,
                ..Modifiers::NONE
            },
        };
        assert_eq!(ShortcutForm::Key.chord(&chord), chord);
    }
}
