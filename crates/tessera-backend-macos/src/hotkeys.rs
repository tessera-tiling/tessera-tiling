// SPDX-License-Identifier: GPL-3.0-or-later
//! Global hotkeys: the pure chord -> Carbon translation and the client seam types.
//!
//! `RegisterEventHotKey` takes a *virtual key code* (`kVK_*`, `HIToolbox/Events.h`) and a
//! Carbon modifier mask: a code names a physical key, not a character. The table below holds
//! the ANSI (US) positions. A key that types a character is resolved through the active
//! keyboard layout first ([`KeyboardLayout`], read with `TISCopyCurrentKeyboardLayoutInputSource`
//! and `UCKeyTranslate`), so on AZERTY or Dvorak `j` fires on the key labelled J; the ANSI
//! position is only the fallback for a client that cannot read the layout. Control keys
//! (Return, arrows, F-keys) sit at the same code on every layout. A layout switch changes the
//! mapping, so the session registers again on `kTISNotifySelectedKeyboardInputSourceChanged`.

use std::collections::HashMap;
use std::sync::Arc;

use tessera_backend::facets::{KeyChord, Modifiers, UnresolvedReason};
use tessera_core::actions::keys::{self, NamedKey};

/// Runs on the thread that delivers the Carbon event (the main run loop); must not block.
pub type HotkeySink = Arc<dyn Fn() + Send + Sync>;

/// Trait for a hotkey registration handle that can be explicitly unregistered.
pub trait HotkeyRegistrationHandle: Send + Sync {
    /// Explicitly unregisters the hotkey and reports any failure.
    fn unregister(&mut self) -> Result<(), HotkeyError>;
}

/// Keeps one registration alive; dropping it releases the chord.
pub struct HotkeyRegistration(Box<dyn HotkeyRegistrationHandle>);

impl HotkeyRegistration {
    #[must_use]
    pub fn new<H: HotkeyRegistrationHandle + 'static>(handle: H) -> Self {
        Self(Box::new(handle))
    }

    pub fn unregister(&mut self) -> Result<(), HotkeyError> {
        self.0.unregister()
    }
}

/// Why a chord could not be registered.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum HotkeyError {
    /// `eventHotKeyExistsErr` (-9878): this process already holds the chord.
    #[error("the chord is already registered in this process")]
    Taken,
    /// Any other `OSStatus` from `RegisterEventHotKey`/`InstallEventHandler`.
    #[error("Carbon hotkey call failed (OSStatus {0})")]
    Failed(i32),
}

impl tessera_backend::Classify for HotkeyError {
    fn class(&self) -> tessera_backend::ErrorClass {
        match self {
            Self::Taken => tessera_backend::ErrorClass::Refused,
            Self::Failed(_) => tessera_backend::ErrorClass::Permanent,
        }
    }
}

/// `cmdKey`, `shiftKey`, `optionKey`, `controlKey` from `HIToolbox/Events.h`.
pub const CMD_KEY: u32 = 1 << 8;
pub const SHIFT_KEY: u32 = 1 << 9;
pub const OPTION_KEY: u32 = 1 << 11;
pub const CONTROL_KEY: u32 = 1 << 12;

/// Carbon modifier mask for a chord's modifiers (super = Command, alt = Option).
#[must_use]
pub fn carbon_modifiers(modifiers: Modifiers) -> u32 {
    [
        (modifiers.super_key, CMD_KEY),
        (modifiers.shift, SHIFT_KEY),
        (modifiers.alt, OPTION_KEY),
        (modifiers.control, CONTROL_KEY),
    ]
    .into_iter()
    .filter(|&(on, _)| on)
    .fold(0, |mask, (_, bit)| mask | bit)
}

/// The four modifier bits a hotkey comparison looks at; `CopySymbolicHotKeys` also sets
/// bits (0x20000 on arrow and function keys) that a chord never carries.
const MODIFIER_MASK: u32 = CMD_KEY | SHIFT_KEY | OPTION_KEY | CONTROL_KEY;

/// A chord the operating system reserves for one of its own shortcuts
/// (`CopySymbolicHotKeys`, enabled entries only). The OS does not say which shortcut it is.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SystemHotkey {
    pub key_code: u32,
    /// Carbon modifier mask, reduced to command, shift, option and control.
    pub modifiers: u32,
}

impl SystemHotkey {
    /// The reserved chord of a raw symbolic hotkey entry.
    #[must_use]
    pub const fn new(key_code: u32, raw_modifiers: u32) -> Self {
        Self {
            key_code,
            modifiers: raw_modifiers & MODIFIER_MASK,
        }
    }
}

/// What the active keyboard layout types: for each character the lowest `kVK_*` code that
/// types it with no modifier, and with Shift held. Built from `UCKeyTranslate` by the client;
/// kept pure here so the chord resolution is testable on any host.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct KeyboardLayout {
    plain: HashMap<char, u32>,
    shifted: HashMap<char, u32>,
}

impl KeyboardLayout {
    /// Highest `kVK_*` code of the main typing block (`kVK_ANSI_Grave`); the keypad and the
    /// control keys above it type the same characters as the main block or none.
    const LAST_TYPING_CODE: u32 = 0x32;

    /// A layout from the characters `translate(key_code, shift)` types; a control character
    /// or no character leaves the key out.
    pub fn from_translations(mut translate: impl FnMut(u32, bool) -> Option<char>) -> Self {
        let mut layout = Self::default();
        for code in 0..=Self::LAST_TYPING_CODE {
            for (shift, map) in [(false, &mut layout.plain), (true, &mut layout.shifted)] {
                if let Some(typed) = translate(code, shift).filter(|c| !c.is_control() && *c != ' ')
                {
                    map.entry(typed).or_insert(code);
                }
            }
        }
        layout
    }

    /// The code that types `character` unshifted, or shifted when `shift` is allowed (the
    /// chord already holds Shift, so the shifted layer is the key's label).
    #[must_use]
    pub fn key_code(&self, character: char, shift: bool) -> Option<u32> {
        self.plain
            .get(&character)
            .or_else(|| shift.then(|| self.shifted.get(&character)).flatten())
            .copied()
    }
}

/// The character a configured key name types, when its code depends on the layout.
/// `None` for keys at a fixed code (Return, arrows, F-keys, Space).
pub(crate) fn layout_character(name: &str) -> Option<char> {
    let canonical = keys::neutral_key(name);
    let mut chars = canonical.chars();
    if let (Some(only), None) = (chars.next(), chars.next()) {
        return (only != ' ').then_some(only);
    }
    Some(match canonical.as_str() {
        "equal" => '=',
        "minus" => '-',
        "bracketright" => ']',
        "bracketleft" => '[',
        "apostrophe" | "quote" => '\'',
        "semicolon" => ';',
        "backslash" => '\\',
        "comma" => ',',
        "slash" => '/',
        "period" => '.',
        "grave" => '`',
        _ => return None,
    })
}

/// Whether the OS reserves `(key_code, modifiers)` for a system shortcut.
#[must_use]
pub fn is_reserved(system: &[SystemHotkey], key_code: u32, modifiers: u32) -> bool {
    system
        .iter()
        .any(|hotkey| hotkey.key_code == key_code && hotkey.modifiers == modifiers & MODIFIER_MASK)
}

/// A resolved key: its `kVK_*` code and whether it types a character.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Key {
    pub code: u32,
    /// True when pressing the key bare types text, so a global grab would eat ordinary typing.
    pub text: bool,
}

const fn text(code: u32) -> Option<Key> {
    Some(Key { code, text: true })
}

const fn control(code: u32) -> Option<Key> {
    Some(Key { code, text: false })
}

/// Carbon virtual key code (`kVK_*`) of a key the core names by word.
pub(crate) const fn virtual_key(key: NamedKey) -> u16 {
    match key {
        NamedKey::Space => 0x31,
        NamedKey::Return => 0x24,
        NamedKey::Tab => 0x30,
        NamedKey::Escape => 0x35,
        NamedKey::BackSpace => 0x33,
        NamedKey::Delete => 0x75,
        NamedKey::Insert => 0x72, // kVK_Help, the PC Insert position
        NamedKey::Home => 0x73,
        NamedKey::End => 0x77,
        NamedKey::PageUp => 0x74,
        NamedKey::PageDown => 0x79,
        NamedKey::Left => 0x7B,
        NamedKey::Right => 0x7C,
        NamedKey::Up => 0x7E,
        NamedKey::Down => 0x7D,
    }
}

/// `kVK_*` code for a configured key name; `None` when the name has no code.
///
/// Accepts the configuration's neutral spelling (`enter`, `esc`, `,`, `f5`) and the canonical
/// X keysym spelling (`Return`, `Escape`, `comma`), case-insensitively.
#[must_use]
pub fn key_for_name(name: &str) -> Option<Key> {
    let lower = keys::neutral_key(name);
    if let Some(n) = lower
        .strip_prefix('f')
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| (1..=20).contains(n))
    {
        // kVK_F1..F20 are not contiguous.
        const F: [u32; 20] = [
            0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F, 0x69, 0x6B,
            0x71, 0x6A, 0x40, 0x4F, 0x50, 0x5A,
        ];
        return control(F[(n - 1) as usize]);
    }
    if let Some(keys::Key::Named(named)) =
        keys::accelerator_key(&lower).and_then(|name| keys::key_of_accelerator(&name))
    {
        let code = u32::from(virtual_key(named));
        return if keys::types_text(&lower) {
            text(code)
        } else {
            control(code)
        };
    }
    match lower.as_str() {
        "a" => text(0x00),
        "s" => text(0x01),
        "d" => text(0x02),
        "f" => text(0x03),
        "h" => text(0x04),
        "g" => text(0x05),
        "z" => text(0x06),
        "x" => text(0x07),
        "c" => text(0x08),
        "v" => text(0x09),
        "b" => text(0x0B),
        "q" => text(0x0C),
        "w" => text(0x0D),
        "e" => text(0x0E),
        "r" => text(0x0F),
        "y" => text(0x10),
        "t" => text(0x11),
        "1" => text(0x12),
        "2" => text(0x13),
        "3" => text(0x14),
        "4" => text(0x15),
        "6" => text(0x16),
        "5" => text(0x17),
        "equal" => text(0x18),
        "9" => text(0x19),
        "7" => text(0x1A),
        "minus" => text(0x1B),
        "8" => text(0x1C),
        "0" => text(0x1D),
        "bracketright" => text(0x1E),
        "o" => text(0x1F),
        "u" => text(0x20),
        "bracketleft" => text(0x21),
        "i" => text(0x22),
        "p" => text(0x23),
        "l" => text(0x25),
        "j" => text(0x26),
        "apostrophe" => text(0x27),
        "k" => text(0x28),
        "semicolon" => text(0x29),
        "backslash" => text(0x2A),
        "comma" => text(0x2B),
        "slash" => text(0x2C),
        "n" => text(0x2D),
        "m" => text(0x2E),
        "period" => text(0x2F),
        "grave" => text(0x32),
        _ => None,
    }
}

/// Carbon `(key code, modifier mask)` for a chord, or why it has none.
///
/// A key that types a character takes its code from `layout` when the client could read it
/// (the ANSI position otherwise); a character the layout does not type is refused.
pub fn carbon_chord(
    chord: &KeyChord,
    layout: Option<&KeyboardLayout>,
) -> Result<(u32, u32), ChordRefusal> {
    let key = key_for_name(&chord.key).ok_or(ChordRefusal::UnknownKey)?;
    if key.text && !chord.modifiers.guards_text_key() {
        return Err(ChordRefusal::UnmodifiedTextKey);
    }
    let code = match (
        layout,
        key.text.then(|| layout_character(&chord.key)).flatten(),
    ) {
        (Some(layout), Some(character)) => layout
            .key_code(character, chord.modifiers.shift)
            .ok_or(ChordRefusal::AbsentFromLayout)?,
        _ => key.code,
    };
    Ok((code, carbon_modifiers(chord.modifiers)))
}

/// Why a chord never reaches Carbon.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChordRefusal {
    /// The key name has no `kVK_*` code.
    UnknownKey,
    /// A text key with no Control, Option or Command would capture ordinary typing.
    UnmodifiedTextKey,
    /// The active keyboard layout has no key that types the character.
    AbsentFromLayout,
}

impl From<ChordRefusal> for UnresolvedReason {
    fn from(refusal: ChordRefusal) -> Self {
        match refusal {
            ChordRefusal::UnknownKey => Self::KeysymUnmapped,
            ChordRefusal::UnmodifiedTextKey => Self::UnmodifiedTextKey,
            ChordRefusal::AbsentFromLayout => Self::KeyNotInLayout,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_aliases_resolve_to_one_key_and_unknown_names_to_none() {
        for (a, b) in [
            ("j", "J"),
            ("enter", "Return"),
            ("esc", "Escape"),
            (",", "comma"),
            ("left", "Left"),
            ("f4", "F4"),
        ] {
            assert!(key_for_name(a).is_some(), "{a}");
            assert_eq!(key_for_name(a), key_for_name(b), "{a} vs {b}");
        }
        assert_eq!(key_for_name("f21"), None);
        assert_eq!(key_for_name("nonsense"), None);
    }
    #[test]
    fn layout_character_accepts_core_neutral_key_spellings() {
        for (name, character) in [
            ("=", '='),
            ("-", '-'),
            ("]", ']'),
            ("[", '['),
            ("'", '\''),
            (";", ';'),
            ("\\", '\\'),
            (",", ','),
            ("/", '/'),
            (".", '.'),
            ("`", '`'),
        ] {
            assert_eq!(layout_character(name), Some(character), "{name}");
        }
    }
}
