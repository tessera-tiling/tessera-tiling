// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral vocabulary of keyboard chords: key names with every spelling they
//! go by, and the modifier aliases.
//!
//! One table, read by the configuration validation, the preferences and every
//! backend, so a key has one spelling per purpose whoever reads it. The platform
//! code behind a name (virtual key, keysym, Qt code) stays in each adapter.

/// A key the accelerator syntax names by word and that types no character of its own.
///
/// The enum names the key; the table below says how it is spelled, so the name of a key
/// is written once and every reader (the validation, the preferences, the recorder)
/// reads the same one.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NamedKey {
    Space,
    Return,
    Tab,
    Escape,
    BackSpace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
}

/// A key of the table: one the accelerator syntax names by word.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Key {
    /// A key that types no character (`Page_Up`).
    Named(NamedKey),
    /// A punctuation key: the character it types (`;` is `semicolon`).
    Punctuation(char),
}

impl NamedKey {
    /// The word the accelerator syntax names this key by (`Page_Up`).
    #[must_use]
    pub fn name(self) -> &'static str {
        Key::Named(self).name()
    }
}

impl Key {
    /// The word the accelerator syntax names this key by (`Page_Up`, `semicolon`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Named(key) => entry_of(Kind::Named(key)).accelerator,
            Self::Punctuation(character) => entry_of(Kind::Punctuation(character)).accelerator,
        }
    }

    /// The character the key types; `None` for a key that types none.
    #[must_use]
    pub const fn character(self) -> Option<char> {
        match self {
            Self::Named(_) => None,
            Self::Punctuation(character) => Some(character),
        }
    }
}

/// What a table entry names: a named key or a punctuation key by the character it types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Named(NamedKey),
    Punctuation(char),
}

impl Kind {
    const fn key(self) -> Key {
        match self {
            Self::Named(key) => Key::Named(key),
            Self::Punctuation(character) => Key::Punctuation(character),
        }
    }
}

/// A key of the table: what it names, its neutral (configuration and backend) name, its
/// accelerator spelling, the other spellings it goes by and whether it types a character.
struct Entry {
    kind: Kind,
    neutral: &'static str,
    accelerator: &'static str,
    spellings: &'static [&'static str],
    types_text: bool,
}

const fn entry(
    kind: Kind,
    neutral: &'static str,
    accelerator: &'static str,
    spellings: &'static [&'static str],
    types_text: bool,
) -> Entry {
    Entry {
        kind,
        neutral,
        accelerator,
        spellings,
        types_text,
    }
}

/// Every key of the table. One-character letters and digits and `F1`-`F35` are not listed:
/// they name themselves.
const KEYS: &[Entry] = &[
    entry(Kind::Named(NamedKey::Space), "space", "space", &[], true),
    entry(
        Kind::Named(NamedKey::Return),
        "return",
        "Return",
        &["enter"],
        false,
    ),
    entry(
        Kind::Named(NamedKey::Escape),
        "escape",
        "Escape",
        &["esc"],
        false,
    ),
    entry(Kind::Named(NamedKey::Left), "left", "Left", &[], false),
    entry(Kind::Named(NamedKey::Right), "right", "Right", &[], false),
    entry(Kind::Named(NamedKey::Up), "up", "Up", &[], false),
    entry(Kind::Named(NamedKey::Down), "down", "Down", &[], false),
    entry(Kind::Named(NamedKey::Tab), "tab", "Tab", &[], false),
    entry(
        Kind::Named(NamedKey::BackSpace),
        "backspace",
        "BackSpace",
        &[],
        false,
    ),
    entry(
        Kind::Named(NamedKey::Delete),
        "delete",
        "Delete",
        &[],
        false,
    ),
    entry(
        Kind::Named(NamedKey::Insert),
        "insert",
        "Insert",
        &[],
        false,
    ),
    entry(Kind::Named(NamedKey::Home), "home", "Home", &[], false),
    entry(Kind::Named(NamedKey::End), "end", "End", &[], false),
    entry(
        Kind::Named(NamedKey::PageUp),
        "page_up",
        "Page_Up",
        &["pageup", "prior"],
        false,
    ),
    entry(
        Kind::Named(NamedKey::PageDown),
        "page_down",
        "Page_Down",
        &["pagedown", "next"],
        false,
    ),
    entry(Kind::Punctuation(','), "comma", "comma", &[","], true),
    entry(Kind::Punctuation('.'), "period", "period", &["."], true),
    entry(Kind::Punctuation('-'), "minus", "minus", &["-"], true),
    entry(Kind::Punctuation('='), "equal", "equal", &["="], true),
    entry(
        Kind::Punctuation('['),
        "bracketleft",
        "bracketleft",
        &["["],
        true,
    ),
    entry(
        Kind::Punctuation(']'),
        "bracketright",
        "bracketright",
        &["]"],
        true,
    ),
    entry(
        Kind::Punctuation(';'),
        "semicolon",
        "semicolon",
        &[";"],
        true,
    ),
    entry(
        Kind::Punctuation('\''),
        "apostrophe",
        "apostrophe",
        &["'", "quote"],
        true,
    ),
    entry(Kind::Punctuation('/'), "slash", "slash", &["/"], true),
    entry(
        Kind::Punctuation('\\'),
        "backslash",
        "backslash",
        &["\\"],
        true,
    ),
    entry(Kind::Punctuation('`'), "grave", "grave", &["`"], true),
];

/// The entry of the table the kind names.
fn entry_of(kind: Kind) -> &'static Entry {
    KEYS.iter()
        .find(|entry| entry.kind == kind)
        .expect("every key of the table is in it")
}

/// Highest function key a chord names (`F35`).
pub const MAX_FUNCTION_KEY: u8 = 35;

fn find(key: &str) -> Option<&'static Entry> {
    let lower = key.trim().to_ascii_lowercase();
    KEYS.iter()
        .find(|entry| entry.neutral == lower || entry.spellings.contains(&lower.as_str()))
}

/// The key the accelerator spelling `name` names: a named key or a punctuation key.
/// `None` when the spelling names no key.
#[must_use]
pub fn key_of_accelerator(name: &str) -> Option<Key> {
    KEYS.iter()
        .find(|entry| entry.accelerator == name)
        .map(|entry| entry.kind.key())
}

/// The key that types `character`: a punctuation key of the table. `None` when no key of
/// the table types it.
#[must_use]
pub fn key_of_character(character: char) -> Option<Key> {
    KEYS.iter()
        .find(|entry| matches!(entry.kind, Kind::Punctuation(key) if key == character))
        .map(|entry| entry.kind.key())
}

/// The neutral, lowercase name of a key as the configuration and every backend table
/// are keyed (`enter` -> `return`, `,` -> `comma`, `prior` -> `page_up`). A key outside
/// the table (letters, digits, `fN`) passes through trimmed and lowercased.
#[must_use]
pub fn neutral_key(key: &str) -> String {
    find(key).map_or_else(
        || key.trim().to_ascii_lowercase(),
        |entry| entry.neutral.to_owned(),
    )
}

/// The accelerator spelling of a key the preferences accept (`Return`, `Page_Up`, `F5`),
/// or `None` when the name is no key. A one-character key names itself, case kept.
#[must_use]
pub fn accelerator_key(name: &str) -> Option<String> {
    if let Some(entry) = find(name) {
        return Some(entry.accelerator.to_owned());
    }
    let trimmed = name.trim();
    if trimmed.len() == 1 {
        return Some(trimmed.to_owned());
    }
    let index = trimmed.strip_prefix(['f', 'F'])?.parse::<u8>().ok()?;
    (1..=MAX_FUNCTION_KEY)
        .contains(&index)
        .then(|| format!("F{index}"))
}

/// The character a key types, in lower case; `None` for a key named by word or number (`Return`,
/// `space`, `F5`). Takes any spelling of the key.
#[must_use]
pub fn character_of(key: &str) -> Option<char> {
    if let Some(entry) = find(key) {
        return entry.kind.key().character();
    }
    let mut characters = key.trim().chars();
    let character = characters.next()?;
    characters
        .next()
        .is_none()
        .then(|| character.to_lowercase().next().unwrap_or(character))
}

/// Whether the key types a character, so a chord of only Shift over it would fire
/// while the reader types. Takes any spelling of the key.
#[must_use]
pub fn types_text(key: &str) -> bool {
    key.chars().count() == 1 || find(key).is_some_and(|entry| entry.types_text)
}

/// The multi-character spellings of every named key (`enter`, `pageup`, `prior`...):
/// the names a chord may carry that are no single character and no `F1`-`F35`.
pub fn named_key_spellings() -> impl Iterator<Item = &'static str> {
    KEYS.iter()
        .flat_map(|entry| std::iter::once(entry.neutral).chain(entry.spellings.iter().copied()))
        .filter(|spelling| spelling.len() > 1)
}

/// The neutral names of the keys that type no character (`return`, `page_up`...), the keys a
/// chord may use without a modifier. `F1`-`F35` are non-text too and are not listed.
pub fn non_text_keys() -> impl Iterator<Item = &'static str> {
    KEYS.iter()
        .filter(|entry| !entry.types_text)
        .map(|entry| entry.neutral)
}

/// One of the four base modifiers, independent of the platform that names them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BaseModifier {
    Shift,
    Control,
    Alt,
    Super,
}

/// Every spelling of a base modifier the configuration reads.
const MODIFIER_ALIASES: &[(&str, BaseModifier)] = &[
    ("shift", BaseModifier::Shift),
    ("control", BaseModifier::Control),
    ("ctrl", BaseModifier::Control),
    ("option", BaseModifier::Alt),
    ("alt", BaseModifier::Alt),
    ("command", BaseModifier::Super),
    ("super", BaseModifier::Super),
];

impl BaseModifier {
    /// The configuration's name of the modifier.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shift => "shift",
            Self::Control => "control",
            Self::Alt => "option",
            Self::Super => "command",
        }
    }

    /// The modifier a spelling names, whatever its case (`ctrl`, `option`, `Super`).
    #[must_use]
    pub fn from_alias(alias: &str) -> Option<Self> {
        MODIFIER_ALIASES
            .iter()
            .find(|(spelling, _)| spelling.eq_ignore_ascii_case(alias))
            .map(|&(_, modifier)| modifier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spelling_of_page_up_names_the_same_key() {
        for spelling in ["page_up", "pageup", "prior", "Prior", " PageUp "] {
            assert_eq!(neutral_key(spelling), "page_up", "{spelling:?}");
            assert_eq!(
                accelerator_key(spelling).as_deref(),
                Some("Page_Up"),
                "{spelling:?}"
            );
        }
    }

    #[test]
    fn neutral_key_folds_aliases_case_and_punctuation() {
        for (input, want) in [
            ("Enter", "return"),
            ("RETURN", "return"),
            (" esc ", "escape"),
            ("next", "page_down"),
            (" , ", "comma"),
            (".", "period"),
            ("-", "minus"),
            ("=", "equal"),
            ("[", "bracketleft"),
            ("]", "bracketright"),
            (";", "semicolon"),
            ("Quote", "apostrophe"),
            ("/", "slash"),
            ("\\", "backslash"),
            ("`", "grave"),
            ("BackSpace", "backspace"),
            ("F5", "f5"),
            ("A", "a"),
            ("nonsense", "nonsense"),
            ("", ""),
        ] {
            assert_eq!(neutral_key(input), want, "{input:?}");
        }
    }

    #[test]
    fn the_accelerator_spelling_names_the_key_its_neutral_name_does() {
        for spelling in named_key_spellings() {
            let accelerator = accelerator_key(spelling).expect(spelling);
            assert_eq!(
                neutral_key(&accelerator),
                neutral_key(spelling),
                "{spelling}"
            );
            assert_eq!(
                accelerator_key(&spelling.to_ascii_uppercase()),
                Some(accelerator.clone()),
                "{spelling}"
            );
            assert_eq!(accelerator_key(&accelerator), Some(accelerator));
        }
    }

    #[test]
    fn named_key_spellings_list_the_words_and_no_single_character() {
        let spellings: Vec<_> = named_key_spellings().collect();
        for word in ["enter", "return", "prior", "pageup", "page_up", "quote"] {
            assert!(spellings.contains(&word), "{word}");
        }
        assert!(spellings.iter().all(|spelling| spelling.len() > 1));
    }

    #[test]
    fn accelerator_key_accepts_single_characters_and_function_keys_only_in_range() {
        assert_eq!(accelerator_key(" J ").as_deref(), Some("J"));
        assert_eq!(accelerator_key("f35").as_deref(), Some("F35"));
        assert_eq!(accelerator_key("f1").as_deref(), Some("F1"));
        assert_eq!(accelerator_key("f36"), None);
        assert_eq!(accelerator_key("f0"), None);
        assert_eq!(accelerator_key("nonsense"), None);
    }

    #[test]
    fn a_key_types_text_when_it_prints_a_character() {
        for key in ["space", "comma", "=", "bracketleft", "a", "7", "semicolon"] {
            assert!(types_text(key), "{key}");
        }
        for key in ["Return", "tab", "Page_Up", "left", "F5"] {
            assert!(!types_text(key), "{key}");
        }
    }

    #[test]
    fn a_key_has_the_character_it_types_whatever_its_spelling() {
        for (key, want) in [
            ("slash", Some('/')),
            ("/", Some('/')),
            ("J", Some('j')),
            ("7", Some('7')),
            ("Ç", Some('ç')),
            ("space", None),
            ("Return", None),
            ("F5", None),
            ("", None),
        ] {
            assert_eq!(character_of(key), want, "{key:?}");
        }
    }

    #[test]
    fn non_text_keys_are_the_named_keys_that_print_nothing() {
        let mut names: Vec<_> = non_text_keys().collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "backspace",
                "delete",
                "down",
                "end",
                "escape",
                "home",
                "insert",
                "left",
                "page_down",
                "page_up",
                "return",
                "right",
                "tab",
                "up"
            ]
        );
        assert!(names.iter().all(|name| !types_text(name)));
    }

    #[test]
    fn modifier_aliases_resolve_to_one_modifier_in_any_case() {
        for (alias, want) in [
            ("shift", BaseModifier::Shift),
            ("control", BaseModifier::Control),
            ("Ctrl", BaseModifier::Control),
            ("option", BaseModifier::Alt),
            ("ALT", BaseModifier::Alt),
            ("command", BaseModifier::Super),
            ("super", BaseModifier::Super),
        ] {
            assert_eq!(BaseModifier::from_alias(alias), Some(want), "{alias}");
        }
        assert_eq!(BaseModifier::from_alias("meta"), None);
        assert_eq!(BaseModifier::from_alias("mod1"), None);
        assert_eq!(BaseModifier::from_alias(""), None);
    }

    #[test]
    fn the_configuration_names_the_base_modifiers() {
        let names = [
            BaseModifier::Shift,
            BaseModifier::Control,
            BaseModifier::Alt,
            BaseModifier::Super,
        ]
        .map(BaseModifier::name);
        assert_eq!(names, ["shift", "control", "option", "command"]);
        for name in names {
            assert!(BaseModifier::from_alias(name).is_some(), "{name}");
        }
    }
}
