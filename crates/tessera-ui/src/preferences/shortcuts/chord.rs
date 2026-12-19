// SPDX-License-Identifier: GPL-3.0-or-later
//! The chord grammar of the shortcut recorder, once for every provider.
//!
//! A library maps its native key event to a [`ChordKey`] and the modifiers held to
//! [`ChordMods`]; [`record_chord`] decides what the press means to a recorder and
//! [`accelerator_of`] spells a combination in the accelerator syntax the preferences store
//! (`<Control><Alt>j`). [`parse_accelerator`] is the way back, for a library that shows a
//! stored combination in a native text. The mapping from native events stays in the library.
//!
//! The names of the keys are the core's ([`tessera_core::actions::keys`]): the recorder
//! reads the same table as the configuration validation and the backends, so a key has one
//! spelling per purpose whoever reads it.

use tessera_core::actions::keys::{self, Key};

pub use tessera_core::actions::keys::NamedKey;

/// The identity of a key, whatever the layout or the toolkit that reported it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChordKey {
    /// A letter (lowercase), a digit or one punctuation key, as the key types it
    /// without modifiers.
    Char(char),
    Named(NamedKey),
    /// `F1` to `F35`.
    Function(u8),
    /// A key nobody names (a modifier, a media key).
    Other,
}

/// The modifiers held while a key goes down.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChordMods {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    /// The platform's logo key (Super, Windows or Command).
    pub super_key: bool,
}

impl ChordMods {
    const fn any(self) -> bool {
        self.control || self.alt || self.shift || self.super_key
    }

    /// Whether a modifier other than Shift is held: Shift alone makes no shortcut.
    const fn command(self) -> bool {
        self.control || self.alt || self.super_key
    }
}

#[derive(Clone, Copy)]
enum AcceleratorModifier {
    Control,
    Alt,
    Shift,
    Super,
}

impl AcceleratorModifier {
    const fn is_set(self, mods: ChordMods) -> bool {
        match self {
            Self::Control => mods.control,
            Self::Alt => mods.alt,
            Self::Shift => mods.shift,
            Self::Super => mods.super_key,
        }
    }

    fn set(self, mods: &mut ChordMods) {
        match self {
            Self::Control => mods.control = true,
            Self::Alt => mods.alt = true,
            Self::Shift => mods.shift = true,
            Self::Super => mods.super_key = true,
        }
    }
}

const MODIFIER_NAMES: [(AcceleratorModifier, &str); 4] = [
    (AcceleratorModifier::Control, "Control"),
    (AcceleratorModifier::Alt, "Alt"),
    (AcceleratorModifier::Shift, "Shift"),
    (AcceleratorModifier::Super, "Super"),
];

/// What a key press means to a recorder.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordedChord {
    /// A combination, in accelerator syntax.
    Chord(String),
    /// Escape alone: stop recording, keep the shortcut.
    Cancel,
    /// Tab: stop recording and let the focus move on.
    Leave,
    /// A modifier alone or a key nobody names: the press goes unheard, recording goes on.
    Ignore,
    /// A key without Ctrl, Alt or Super that writes text or moves through the text of a
    /// field: recording goes on, a library may say a modifier is needed.
    NeedsModifier,
}

/// The symbols a US layout types with Shift over the key that types the base character:
/// every digit and every punctuation key the core names. The table is US only; a provider
/// that knows the layout of the reader translates for itself (one asks the keymap, another
/// names the physical key) instead of asking this table.
const SHIFTED: [(char, char); 20] = [
    ('!', '1'),
    ('@', '2'),
    ('#', '3'),
    ('$', '4'),
    ('%', '5'),
    ('^', '6'),
    ('&', '7'),
    ('*', '8'),
    ('(', '9'),
    (')', '0'),
    ('_', '-'),
    ('+', '='),
    ('{', '['),
    ('}', ']'),
    (':', ';'),
    ('"', '\''),
    ('<', ','),
    ('>', '.'),
    ('?', '/'),
    ('~', '`'),
];

/// The character of the US key that types `c` with Shift; `c` itself when it is no shifted
/// symbol.
pub fn unshifted_char(c: char) -> char {
    SHIFTED
        .iter()
        .find(|(shifted, _)| *shifted == c)
        .map_or(c, |(_, base)| *base)
}

impl ChordKey {
    /// The key in accelerator spelling; `None` for [`ChordKey::Other`] or a character no
    /// keyboard key types (a control character, a space, an uppercase letter).
    pub fn name(self) -> Option<String> {
        match self {
            Self::Char(c) => {
                let c = unshifted_char(c);
                match keys::key_of_character(c) {
                    Some(key) => Some(key.name().to_owned()),
                    None => {
                        (c.is_ascii_graphic() && !c.is_ascii_uppercase()).then(|| c.to_string())
                    }
                }
            }
            Self::Named(key) => Some(key.name().to_owned()),
            Self::Function(n) => (1..=keys::MAX_FUNCTION_KEY)
                .contains(&n)
                .then(|| format!("F{n}")),
            Self::Other => None,
        }
    }

    /// The key a character types: a letter (any case, a toolkit reports capitals), a digit or a
    /// punctuation key the accelerator syntax names by word, the key under it for a shifted
    /// symbol (`!` is `1`); `None` for any other character.
    pub fn from_char(c: char) -> Option<Self> {
        let c = unshifted_char(c.to_ascii_lowercase());
        (c.is_ascii_alphanumeric() || keys::key_of_character(c).is_some()).then_some(Self::Char(c))
    }

    /// The key an accelerator spelling names, the inverse of [`name`](Self::name).
    pub fn from_name(name: &str) -> Option<Self> {
        match keys::key_of_accelerator(name) {
            Some(Key::Named(key)) => Some(Self::Named(key)),
            Some(Key::Punctuation(character)) => Some(Self::Char(character)),
            None => {
                if let Some(number) = name
                    .strip_prefix('F')
                    .and_then(|digits| digits.parse::<u8>().ok())
                    && (1..=keys::MAX_FUNCTION_KEY).contains(&number)
                {
                    return Some(Self::Function(number));
                }
                let mut chars = name.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if c.is_ascii_graphic() && !c.is_ascii_uppercase() => {
                        Some(Self::Char(unshifted_char(c)))
                    }
                    _ => None,
                }
            }
        }
    }

    /// Whether the key writes a character in a field, so Shift alone over it would fire while
    /// the reader types.
    const fn writes_text(self) -> bool {
        matches!(self, Self::Char(_) | Self::Named(NamedKey::Space))
    }

    /// Whether the key moves through the text of a field, changes it or cancels its work.
    const fn belongs_to_the_field(self) -> bool {
        matches!(
            self,
            Self::Named(
                NamedKey::Left
                    | NamedKey::Right
                    | NamedKey::Up
                    | NamedKey::Down
                    | NamedKey::Home
                    | NamedKey::End
                    | NamedKey::PageUp
                    | NamedKey::PageDown
                    | NamedKey::Insert
                    | NamedKey::Delete
                    | NamedKey::BackSpace
                    | NamedKey::Return
                    | NamedKey::Escape
            )
        )
    }
}

/// The combination of `mods` and `key` in accelerator syntax, modifiers in the order
/// Control, Alt, Shift, Super; `None` for a key with no name.
pub fn accelerator_of(mods: ChordMods, key: ChordKey) -> Option<String> {
    let name = key.name()?;
    let mut text = String::new();
    for (modifier, name) in MODIFIER_NAMES {
        if modifier.is_set(mods) {
            text.push('<');
            text.push_str(name);
            text.push('>');
        }
    }
    text.push_str(&name);
    Some(text)
}

/// The modifiers and the key of an accelerator in the syntax of [`accelerator_of`];
/// `None` for a text that is not one combination of a named key.
pub fn parse_accelerator(accelerator: &str) -> Option<(ChordMods, ChordKey)> {
    let (mut mods, mut rest) = (ChordMods::default(), accelerator);
    while let Some(open) = rest.strip_prefix('<') {
        let (name, after) = open.split_once('>')?;
        let (modifier, _) = MODIFIER_NAMES
            .iter()
            .find(|(_, candidate)| *candidate == name)?;
        modifier.set(&mut mods);
        rest = after;
    }
    ChordKey::from_name(rest).map(|key| (mods, key))
}

/// The GTK accelerator spelling of a stored combination, for display only.
///
/// The stored value stays in Tessera's canonical syntax; a provider converts
/// for display and never writes this back.
pub fn gtk_accelerator_display(accelerator: &str) -> Option<String> {
    let (mods, key) = parse_accelerator(accelerator)?;
    accelerator_of(mods, key)
}

/// What the press of `key` with `mods` means to a recording line. Tab leaves; Escape alone
/// cancels; a combination needs Ctrl, Alt or Super, except a key that writes nothing and
/// moves nothing in a field (`Shift+F5`) which Shift alone makes one.
pub fn record_chord(mods: ChordMods, key: ChordKey) -> RecordedChord {
    if key == ChordKey::Named(NamedKey::Tab) {
        return RecordedChord::Leave;
    }
    if key == ChordKey::Named(NamedKey::Escape) && !mods.any() {
        return RecordedChord::Cancel;
    }
    let Some(_) = key.name() else {
        return RecordedChord::Ignore;
    };
    if !mods.command() && (!mods.any() || key.writes_text() || key.belongs_to_the_field()) {
        return RecordedChord::NeedsModifier;
    }
    accelerator_of(mods, key).map_or(RecordedChord::Ignore, RecordedChord::Chord)
}

#[cfg(test)]
mod tests {
    use super::{ChordKey, unshifted_char};

    #[test]
    fn a_character_key_is_a_letter_a_digit_or_a_punctuation_the_core_spells() {
        assert_eq!(ChordKey::from_char('K'), Some(ChordKey::Char('k')));
        assert_eq!(ChordKey::from_char('7'), Some(ChordKey::Char('7')));
        for c in [',', '.', '-', '=', '[', ']', ';', '\'', '/', '\\', '`'] {
            assert_eq!(ChordKey::from_char(c), Some(ChordKey::Char(c)), "{c}");
        }
        // A space and a non-ASCII letter name no key.
        for c in [' ', '\u{e9}', '\n'] {
            assert_eq!(ChordKey::from_char(c), None, "{c:?}");
        }
    }

    #[test]
    fn a_shifted_us_symbol_is_the_key_under_it() {
        for (shifted, base) in [
            ('!', '1'),
            ('@', '2'),
            ('#', '3'),
            ('$', '4'),
            ('%', '5'),
            ('^', '6'),
            ('&', '7'),
            ('*', '8'),
            ('(', '9'),
            (')', '0'),
            ('_', '-'),
            ('+', '='),
            ('{', '['),
            ('}', ']'),
            (':', ';'),
            ('"', '\''),
            ('<', ','),
            ('>', '.'),
            ('?', '/'),
            ('~', '`'),
        ] {
            assert_eq!(unshifted_char(shifted), base, "{shifted}");
            assert_eq!(unshifted_char(base), base, "{base}");
        }
        assert_eq!(unshifted_char('a'), 'a');
        assert_eq!(unshifted_char('1'), '1');
        // Every path names a shifted symbol as the key under it, so `!` and `1` agree.
        assert_eq!(ChordKey::from_char('!'), Some(ChordKey::Char('1')));
        assert_eq!(ChordKey::from_name("!"), Some(ChordKey::Char('1')));
        assert_eq!(ChordKey::Char('!').name(), Some("1".to_owned()));
    }
}
