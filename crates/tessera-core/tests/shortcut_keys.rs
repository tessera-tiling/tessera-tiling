// SPDX-License-Identifier: GPL-3.0-or-later
//! The table of key names: one table, read by the configuration validation, the preferences
//! and the shortcut recorder, so a key has one spelling per purpose whoever reads it.

use tessera_core::actions::keys::{self, Key, NamedKey};

/// Every key of the table, with the spelling the accelerator syntax names it by.
#[test]
fn every_key_of_the_table_has_a_name_of_its_own() {
    let mut names: Vec<&str> = vec![
        NamedKey::Space.name(),
        NamedKey::Return.name(),
        NamedKey::Tab.name(),
        NamedKey::Escape.name(),
        NamedKey::BackSpace.name(),
        NamedKey::Delete.name(),
        NamedKey::Insert.name(),
        NamedKey::Home.name(),
        NamedKey::End.name(),
        NamedKey::PageUp.name(),
        NamedKey::PageDown.name(),
        NamedKey::Left.name(),
        NamedKey::Right.name(),
        NamedKey::Up.name(),
        NamedKey::Down.name(),
    ];
    for character in [',', '.', '-', '=', '[', ']', ';', '\'', '/', '\\', '`'] {
        let key = keys::key_of_character(character).expect("the table names the punctuation key");
        assert_eq!(key.character(), Some(character), "{character:?}");
        names.push(key.name());
    }
    names.sort_unstable();
    let count = names.len();
    names.dedup();
    assert_eq!(names.len(), count, "two keys of the table share a name");
}

/// The spelling of a key names that key back, and no other.
#[test]
fn a_spelling_names_the_key_it_belongs_to() {
    assert_eq!(
        keys::key_of_accelerator("Page_Up"),
        Some(Key::Named(NamedKey::PageUp))
    );
    assert_eq!(
        keys::key_of_accelerator("BackSpace"),
        Some(Key::Named(NamedKey::BackSpace))
    );
    assert_eq!(
        keys::key_of_accelerator("semicolon"),
        Some(Key::Punctuation(';'))
    );
    assert_eq!(
        keys::key_of_accelerator("comma"),
        Some(Key::Punctuation(','))
    );
    assert_eq!(keys::key_of_accelerator("no such key"), None);
}

/// The key of the table that types a character is the punctuation key of that character, and
/// a letter or a digit is no key of the table.
#[test]
fn a_character_names_the_key_that_types_it() {
    assert_eq!(keys::key_of_character(';'), Some(Key::Punctuation(';')));
    assert_eq!(keys::key_of_character('/'), Some(Key::Punctuation('/')));
    assert_eq!(keys::key_of_character('a'), None);
    assert_eq!(keys::key_of_character('7'), None);
    assert_eq!(keys::key_of_character(' '), None);
}
