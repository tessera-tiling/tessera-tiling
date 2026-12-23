// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt side of the shortcut recorder of the QML window: what a Qt key event is, in the
//! neutral terms of `tessera_ui::preferences::chord`, and how Qt spells a key sequence.
//!
//! The recorder is KDE's own `KeySequenceItem` (`org.kde.kquickcontrols`), which reads the keys
//! and hands over a Qt key-sequence text (`Ctrl+Alt+Space`). This module maps the Qt key code
//! and the modifier bits (or that text) to a [`ChordKey`] and [`ChordMods`]; what the press
//! means (a combination needs a modifier, Escape cancels, Tab leaves) and the accelerator the
//! preferences store are the grammar of `tessera-ui` ([`record_chord`], [`accelerator_of`]).
//! [`sequence_of`] is the way back, to show a stored accelerator in the control.

use tessera_ui::preferences::chord::{
    ChordKey, ChordMods, NamedKey, RecordedChord, parse_accelerator, record_chord, unshifted_char,
};
use tessera_ui::toolkit::recorder::{
    CaptureTransition, KeyCaptureTranslator, RawKeyStroke, ShortcutCaptureMachine,
};

/// `Qt::Key` values (`qnamespace.h`) the recorder names that no table below lists. Printable
/// keys are their Unicode code point (a letter is its capital).
mod key {
    pub const ESCAPE: i32 = 0x0100_0000;
    pub const BACKTAB: i32 = 0x0100_0002;
    pub const ENTER: i32 = 0x0100_0005;
    pub const F1: i32 = 0x0100_0030;
    pub const F35: i32 = 0x0100_0052;
}

/// `Qt::KeyboardModifier` bits.
mod modifier {
    pub const SHIFT: i32 = 0x0200_0000;
    pub const CONTROL: i32 = 0x0400_0000;
    pub const ALT: i32 = 0x0800_0000;
    /// The Super (Windows) key on Linux.
    pub const META: i32 = 0x1000_0000;
}

/// The keys that are not characters: the neutral key, its `Qt::Key` and the text
/// `QKeySequence::toString(PortableText)` spells it with.
const NAMED: [(NamedKey, i32, &str); 15] = [
    (NamedKey::Space, 0x20, "Space"),
    (NamedKey::Return, 0x0100_0004, "Return"),
    (NamedKey::Tab, 0x0100_0001, "Tab"),
    (NamedKey::Escape, key::ESCAPE, "Esc"),
    (NamedKey::BackSpace, 0x0100_0003, "Backspace"),
    (NamedKey::Delete, 0x0100_0007, "Del"),
    (NamedKey::Insert, 0x0100_0006, "Ins"),
    (NamedKey::Home, 0x0100_0010, "Home"),
    (NamedKey::End, 0x0100_0011, "End"),
    (NamedKey::PageUp, 0x0100_0016, "PgUp"),
    (NamedKey::PageDown, 0x0100_0017, "PgDown"),
    (NamedKey::Left, 0x0100_0012, "Left"),
    (NamedKey::Right, 0x0100_0014, "Right"),
    (NamedKey::Up, 0x0100_0013, "Up"),
    (NamedKey::Down, 0x0100_0015, "Down"),
];

/// The modifiers held in the `Qt::KeyboardModifiers` bits `bits`; the keypad flag is a flag of
/// the press, not a modifier of the shortcut.
fn mods_of(bits: i32) -> ChordMods {
    ChordMods {
        control: bits & modifier::CONTROL != 0,
        alt: bits & modifier::ALT != 0,
        shift: bits & modifier::SHIFT != 0,
        super_key: bits & modifier::META != 0,
    }
}

/// The key `code` (`Qt::Key`) is; Shift over a shifted symbol names the digit or punctuation
/// key under it, the key as it types without modifiers.
fn chord_key(code: i32, shifted: bool) -> ChordKey {
    if let Some((named, ..)) = NAMED.iter().find(|(_, qt, _)| *qt == code) {
        return ChordKey::Named(*named);
    }
    match code {
        key::BACKTAB => ChordKey::Named(NamedKey::Tab),
        key::ENTER => ChordKey::Named(NamedKey::Return),
        key::F1..=key::F35 => {
            u8::try_from(code - key::F1 + 1).map_or(ChordKey::Other, ChordKey::Function)
        }
        // Qt reports a letter as its capital and a printable key as its code point.
        _ => u32::try_from(code)
            .ok()
            .and_then(char::from_u32)
            .map(|c| if shifted { unshifted_char(c) } else { c })
            .and_then(ChordKey::from_char)
            .unwrap_or(ChordKey::Other),
    }
}

/// Native Qt key event (`Qt::Key`, `Qt::KeyboardModifiers`, press/release).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QtKeyEvent {
    pub key_code: i32,
    pub modifiers: i32,
    pub pressed: bool,
}

/// [`KeyCaptureTranslator`] for Qt key events.
#[derive(Clone, Copy, Debug, Default)]
pub struct QtKeyTranslator;

impl KeyCaptureTranslator<QtKeyEvent> for QtKeyTranslator {
    fn translate(&self, event: &QtKeyEvent) -> Option<RawKeyStroke> {
        let mods = mods_of(event.modifiers);
        Some(RawKeyStroke {
            key: chord_key(event.key_code, mods.shift),
            mods,
            pressed: event.pressed,
        })
    }
}

/// Drives a [`ShortcutCaptureMachine`] with a native [`QtKeyEvent`].
pub fn capture_qt_key(
    machine: &mut ShortcutCaptureMachine,
    event: QtKeyEvent,
) -> CaptureTransition {
    machine.handle_native(&QtKeyTranslator, &event)
}

/// What the native recorder does after `event` and the text it recorded: `listen` (it keeps
/// recording), `stop` (it stops and keeps the focus) or `leave` (it stops and the focus moves on).
/// The empty text is the recorder's clear: the shortcut is off.
pub fn record_key(
    machine: &mut ShortcutCaptureMachine,
    event: QtKeyEvent,
) -> (&'static str, Option<String>) {
    if !machine.is_active() {
        machine.begin();
    }
    match capture_qt_key(machine, event) {
        CaptureTransition::Committed(accelerator) => ("stop", Some(accelerator)),
        CaptureTransition::Cleared => ("stop", Some(String::new())),
        CaptureTransition::Cancelled => ("stop", None),
        CaptureTransition::Left => ("leave", None),
        CaptureTransition::PreviewModifiers(_)
        | CaptureTransition::RejectedNeedsModifier
        | CaptureTransition::Ignored => ("listen", None),
    }
}

/// The meaning of the press of `key_code` with `modifiers` (`Qt::Key`, `Qt::KeyboardModifiers`).
pub fn recorded(key_code: i32, modifiers: i32) -> RecordedChord {
    let stroke = QtKeyTranslator
        .translate(&QtKeyEvent {
            key_code,
            modifiers,
            pressed: true,
        })
        .expect("QtKeyTranslator always produces a RawKeyStroke");
    record_chord(stroke.mods, stroke.key)
}

/// The `Qt::Key` of `name` as `QKeySequence::toString(PortableText)` spells it.
fn sequence_key(name: &str) -> Option<i32> {
    if let Some((_, qt, _)) = NAMED.iter().find(|(_, _, text)| *text == name) {
        return Some(*qt);
    }
    match name {
        "Backtab" => return Some(key::BACKTAB),
        "Enter" => return Some(key::ENTER),
        _ => {}
    }
    if let Some(number) = name.strip_prefix('F').and_then(|n| n.parse::<i32>().ok()) {
        return (1..=35).contains(&number).then(|| key::F1 + number - 1);
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii() => Some(c.to_ascii_uppercase() as i32),
        _ => None,
    }
}

/// The press a Qt key-sequence text (`Ctrl+Alt+K`, one combination) stands for, ruled like
/// [`recorded`]; [`RecordedChord::Ignore`] for a text that is not one combination of a known
/// key.
pub fn from_sequence(text: &str) -> RecordedChord {
    let (mut held, mut rest) = (0, text.trim());
    'prefixes: loop {
        for (prefix, bit) in [
            ("Ctrl+", modifier::CONTROL),
            ("Alt+", modifier::ALT),
            ("Shift+", modifier::SHIFT),
            ("Meta+", modifier::META),
        ] {
            if let Some(after) = rest.strip_prefix(prefix) {
                (held, rest) = (held | bit, after);
                continue 'prefixes;
            }
        }
        break;
    }
    sequence_key(rest).map_or(RecordedChord::Ignore, |code| recorded(code, held))
}

/// The key sequence text of the accelerator `accelerator`, as `QKeySequence` reads it; empty
/// for a disabled shortcut or an accelerator the recorder cannot name.
pub fn sequence_of(accelerator: &str) -> String {
    let Some((mods, key)) = parse_accelerator(accelerator) else {
        return String::new();
    };
    let name = match key {
        ChordKey::Named(named) => NAMED
            .iter()
            .find(|(known, ..)| *known == named)
            .map(|(.., text)| (*text).to_owned()),
        ChordKey::Function(number) => Some(format!("F{number}")),
        ChordKey::Char(c) => Some(c.to_ascii_uppercase().to_string()),
        ChordKey::Other => None,
    };
    let Some(name) = name else {
        return String::new();
    };
    let mut text = String::new();
    for (held, prefix) in [
        (mods.super_key, "Meta+"),
        (mods.control, "Ctrl+"),
        (mods.alt, "Alt+"),
        (mods.shift, "Shift+"),
    ] {
        if held {
            text.push_str(prefix);
        }
    }
    text.push_str(&name);
    text
}

#[cfg(test)]
mod tests {
    use super::{
        CaptureTransition, QtKeyEvent, ShortcutCaptureMachine, capture_qt_key, from_sequence, key,
        modifier, sequence_of,
    };
    use tessera_ui::preferences::chord::{ChordMods, RecordedChord};

    #[test]
    fn the_sequence_text_and_the_accelerator_name_each_other() {
        for (sequence, accelerator) in [
            ("Ctrl+Alt+K", "<Control><Alt>k"),
            ("Meta+Shift+F9", "<Shift><Super>F9"),
            ("Ctrl+Space", "<Control>space"),
            ("Alt+Return", "<Alt>Return"),
            ("Ctrl+Shift+PgUp", "<Shift><Control>Page_Up"),
            ("Ctrl+Del", "<Control>Delete"),
            ("Ctrl+,", "<Control>comma"),
        ] {
            let Some((mods, key)) = tessera_ui::preferences::chord::parse_accelerator(accelerator)
            else {
                panic!("{accelerator}");
            };
            assert_eq!(
                from_sequence(sequence),
                RecordedChord::Chord(
                    tessera_ui::preferences::chord::accelerator_of(mods, key).expect("a name")
                ),
                "{sequence}"
            );
            assert_eq!(sequence_of(accelerator), sequence, "{accelerator}");
        }
        // A text the recorder's rules refuse to record: `NeedsModifier` is a refusal too, and
        // the bridge sends no accelerator for it, as it does for `Ignore`.
        for refused in [
            "K",
            "Shift+K",
            "Ctrl+Unknown",
            "Ctrl+K, Ctrl+C",
            "Ctrl+",
            "",
        ] {
            let chord = from_sequence(refused);
            assert!(
                matches!(chord, RecordedChord::Ignore | RecordedChord::NeedsModifier),
                "{refused:?} is recorded as {chord:?}"
            );
        }
    }

    #[test]
    fn qt_key_translator_drives_shortcut_capture_machine() {
        let mut machine = ShortcutCaptureMachine::new();
        machine.begin();

        assert_eq!(
            capture_qt_key(
                &mut machine,
                QtKeyEvent {
                    key_code: 'K' as i32,
                    modifiers: 0,
                    pressed: true,
                },
            ),
            CaptureTransition::RejectedNeedsModifier
        );
        assert!(machine.is_active());

        assert_eq!(
            capture_qt_key(
                &mut machine,
                QtKeyEvent {
                    key_code: 'K' as i32,
                    modifiers: modifier::CONTROL | modifier::ALT,
                    pressed: true,
                },
            ),
            CaptureTransition::Committed("<Control><Alt>k".to_owned())
        );
        assert!(!machine.is_active());

        machine.begin();
        assert_eq!(
            capture_qt_key(
                &mut machine,
                QtKeyEvent {
                    key_code: key::ESCAPE,
                    modifiers: 0,
                    pressed: true,
                },
            ),
            CaptureTransition::Cancelled
        );
        assert!(!machine.is_active());
    }

    #[test]
    fn qt_key_release_syncs_modifier_preview() {
        // `Qt::Key_Control`; a modifier-only press names no key (`ChordKey::Other`).
        const CONTROL_KEY: i32 = 0x0100_0021;
        let mut machine = ShortcutCaptureMachine::new();
        machine.begin();

        // Control held: the press reports the held modifier; capture stays active.
        assert_eq!(
            capture_qt_key(
                &mut machine,
                QtKeyEvent {
                    key_code: CONTROL_KEY,
                    modifiers: modifier::CONTROL,
                    pressed: true,
                },
            ),
            CaptureTransition::PreviewModifiers(ChordMods {
                control: true,
                ..ChordMods::default()
            })
        );
        assert!(machine.is_active());

        // Control released: the preview clears to the physically held modifiers.
        assert_eq!(
            capture_qt_key(
                &mut machine,
                QtKeyEvent {
                    key_code: CONTROL_KEY,
                    modifiers: 0,
                    pressed: false,
                },
            ),
            CaptureTransition::PreviewModifiers(ChordMods::default())
        );
        assert!(machine.is_active());

        // A release without a modifier change stays silent and keeps listening.
        assert_eq!(
            capture_qt_key(
                &mut machine,
                QtKeyEvent {
                    key_code: CONTROL_KEY,
                    modifiers: 0,
                    pressed: false,
                },
            ),
            CaptureTransition::Ignored
        );
        assert!(machine.is_active());
    }
}
