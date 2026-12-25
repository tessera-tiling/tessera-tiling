// SPDX-License-Identifier: GPL-3.0-or-later
//! Global shortcuts on KWin: how a Tessera chord is spelled for the script.
//!
//! The script grabs a shortcut with `registerShortcut(title, text, keySequence, callback)`, which
//! takes a Qt key sequence (`Ctrl+Alt+K`, `Meta+Left`). The translation is pure and lives here so
//! the daemon decides what cannot be grabbed (a key with no Qt name, a text key typed alone, a
//! chord repeated) before anything crosses the bus.

use std::sync::Arc;

use tessera_backend::facets::{
    BindingCollision, KeyBinding, KeyChord, LayoutKey, Modifiers, ProtocolKeymap, ShortcutForm,
    UnresolvedReason, plan_shortcut_registration,
};
use tessera_core::actions::keys::{self, Key, NamedKey};

use crate::protocol::WireHotkey;

/// The Qt key sequence name for a core-owned named key.
fn qt_named_key(key: NamedKey) -> &'static str {
    match key {
        NamedKey::Space => "Space",
        NamedKey::Return => "Return",
        NamedKey::Tab => "Tab",
        NamedKey::Escape => "Esc",
        NamedKey::BackSpace => "Backspace",
        NamedKey::Delete => "Del",
        NamedKey::Insert => "Ins",
        NamedKey::Home => "Home",
        NamedKey::End => "End",
        NamedKey::PageUp => "PgUp",
        NamedKey::PageDown => "PgDown",
        NamedKey::Left => "Left",
        NamedKey::Right => "Right",
        NamedKey::Up => "Up",
        NamedKey::Down => "Down",
    }
}

/// The Qt name of a configured key and whether core policy classifies it as text.
fn qt_key(key: &str) -> Option<(String, bool)> {
    // What the layout types: a dead key, or a character no configured key is named by.
    if key.starts_with("dead_") || !key.is_ascii() {
        return Some((key.to_uppercase(), true));
    }
    let lower = keys::neutral_key(key);
    let accelerator = keys::accelerator_key(&lower)?;
    let name = match keys::key_of_accelerator(&accelerator) {
        Some(Key::Named(named)) => qt_named_key(named).to_owned(),
        Some(Key::Punctuation(character)) => character.to_string(),
        None => accelerator.to_ascii_uppercase(),
    };
    Some((name, keys::types_text(&lower)))
}

/// The Qt key sequence of `chord`, or the reason it has none.
pub(crate) fn key_sequence(chord: &KeyChord) -> Result<String, UnresolvedReason> {
    let (key, types_text) = qt_key(&chord.key).ok_or(UnresolvedReason::KeysymUnmapped)?;
    let Modifiers {
        control,
        alt,
        shift,
        super_key,
    } = chord.modifiers;
    if types_text && !chord.modifiers.guards_text_key() {
        return Err(UnresolvedReason::UnmodifiedTextKey);
    }
    let mut out = String::new();
    for (held, name) in [
        (control, "Ctrl+"),
        (alt, "Alt+"),
        (shift, "Shift+"),
        (super_key, "Meta+"),
    ] {
        if held {
            out.push_str(name);
        }
    }
    out.push_str(&key);
    Ok(out)
}

/// The dead keys in the order Qt numbers them, from `Qt::Key_Dead_Grave`.
const DEAD_KEYS: [&str; 19] = [
    "dead_grave",
    "dead_acute",
    "dead_circumflex",
    "dead_tilde",
    "dead_macron",
    "dead_breve",
    "dead_abovedot",
    "dead_diaeresis",
    "dead_abovering",
    "dead_doubleacute",
    "dead_caron",
    "dead_cedilla",
    "dead_ogonek",
    "dead_iota",
    "dead_voiced_sound",
    "dead_semivoiced_sound",
    "dead_belowdot",
    "dead_hook",
    "dead_horn",
];
const FIRST_DEAD_KEY: i32 = 0x0100_1250;

/// The number of a chord with a character or a dead key in the shortcut list of KDE.
fn key_number(chord: &KeyChord) -> Option<i32> {
    let key = match DEAD_KEYS.iter().position(|&dead| dead == chord.key) {
        Some(index) => FIRST_DEAD_KEY + i32::try_from(index).ok()?,
        None => {
            let character = keys::character_of(&chord.key)?;
            i32::try_from(u32::from(character.to_ascii_uppercase())).ok()?
        }
    };
    let held = [
        (chord.modifiers.shift, 0x0200_0000),
        (chord.modifiers.control, 0x0400_0000),
        (chord.modifiers.alt, 0x0800_0000),
        (chord.modifiers.super_key, 0x1000_0000),
    ];
    Some(
        held.iter()
            .filter(|(held, _)| *held)
            .fold(key, |number, (_, bit)| number | bit),
    )
}

/// An entry of the shortcut list of KDE and its key number.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct ListedShortcut {
    pub name: String,
    pub keys: i32,
}

impl ListedShortcut {
    /// The entry the script makes for `sequence`, with the keys of `chord`.
    fn new(sequence: &str, chord: &KeyChord) -> Option<Self> {
        Some(Self {
            name: format!("tessera:{sequence}"),
            keys: key_number(chord)?,
        })
    }
}

/// [`ProtocolKeymap`] for KWin's `registerShortcut` Qt key-sequence grammar, with what the keys
/// type in the layout in use. Without a layout a chord is registered as it is configured.
pub(crate) struct KwinKeymap(pub(crate) Option<Arc<[LayoutKey]>>);

impl ProtocolKeymap for KwinKeymap {
    type Slot = String;

    /// KWin compares what the keys type, and drops Shift unless they type a letter.
    fn form(&self) -> ShortcutForm<'_> {
        self.0
            .as_deref()
            .map_or(ShortcutForm::Key, ShortcutForm::Typed)
    }

    fn is_printable_key(&self, key: &str) -> bool {
        qt_key(key).is_some_and(|(_, types_text)| types_text)
    }

    fn resolve(&self, chord: &KeyChord) -> Result<Self::Slot, UnresolvedReason> {
        key_sequence(chord)
    }
}

/// What a registration sends, and what it already refused before sending.
pub(crate) struct Plan {
    /// The sequences for the script, each under the position of its binding.
    pub hotkeys: Vec<WireHotkey>,
    /// Bindings that never leave the daemon: a key with no Qt name, a chord repeated.
    pub refused: Vec<BindingCollision>,
    /// Entries of the form an earlier Tessera registered, which KWin never triggers.
    pub stale: Vec<ListedShortcut>,
    /// Entries whose key Qt has no text for.
    pub unspelled: Vec<ListedShortcut>,
}

/// Spells every binding for the script. The id is `base` plus the binding's position, so an
/// answer or a trigger names the binding it is about without the script knowing of actions, and
/// a trigger left over from an earlier registration never names a grab of this one.
pub(crate) fn plan_registration(
    bindings: &[KeyBinding],
    base: u32,
    layout: Option<Arc<[LayoutKey]>>,
) -> Plan {
    let keymap = KwinKeymap(layout);
    let planned = plan_shortcut_registration(&keymap, bindings);
    let mut stale = Vec::new();
    let mut unspelled = Vec::new();
    for entry in &planned.entries {
        let configured = &entry.binding.chord;
        if let Ok(old) = key_sequence(configured)
            && old != entry.slot
        {
            stale.extend(ListedShortcut::new(&old, configured));
        }
        let typed = keymap.form().chord(configured);
        if typed.key.starts_with("dead_") {
            unspelled.extend(ListedShortcut::new(&entry.slot, &typed));
        }
    }
    let hotkeys = planned
        .entries
        .into_iter()
        .map(|entry| WireHotkey {
            id: base + u32::from(u16::try_from(entry.index).unwrap_or(u16::MAX)),
            sequence: entry.slot,
        })
        .collect();
    let refused = planned
        .collisions
        .into_iter()
        .map(|entry| entry.collision)
        .collect();
    Plan {
        hotkeys,
        refused,
        stale,
        unspelled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::tests::system_layout;
    use tessera_backend::facets::{BindingOwner, ShortcutAction};

    fn binding(key: &str, control: bool, shift: bool, super_key: bool) -> KeyBinding {
        KeyBinding {
            chord: KeyChord {
                key: key.to_owned(),
                modifiers: Modifiers {
                    control,
                    alt: false,
                    shift,
                    super_key,
                },
            },
            action: ShortcutAction::ToggleFloat,
        }
    }

    #[test]
    fn a_chord_is_spelled_as_a_qt_key_sequence() {
        let spelled = |key, control, shift, super_key| {
            key_sequence(&binding(key, control, shift, super_key).chord)
        };
        assert_eq!(spelled("k", true, true, false), Ok("Ctrl+Shift+K".into()));
        assert_eq!(spelled("left", false, false, true), Ok("Meta+Left".into()));
        assert_eq!(
            spelled("page_up", true, false, false),
            Ok("Ctrl+PgUp".into())
        );
        assert_eq!(spelled(",", true, false, false), Ok("Ctrl+,".into()));
        assert_eq!(spelled("f5", false, false, false), Ok("F5".into()));
        assert_eq!(
            spelled("nonsense", true, false, false),
            Err(UnresolvedReason::KeysymUnmapped)
        );
        assert_eq!(
            spelled("k", false, true, false),
            Err(UnresolvedReason::UnmodifiedTextKey)
        );
    }

    #[test]
    fn function_key_range_comes_from_core_policy() {
        let last = format!("f{}", keys::MAX_FUNCTION_KEY);
        assert_eq!(
            qt_key(&last),
            Some((format!("F{}", keys::MAX_FUNCTION_KEY), false))
        );
        assert_eq!(qt_key(&format!("f{}", keys::MAX_FUNCTION_KEY + 1)), None);
    }

    #[test]
    fn a_repeated_sequence_is_refused_once_and_ids_follow_positions() {
        let bindings = [
            binding("k", true, false, false),
            binding("K", true, false, false),
            binding("j", true, false, false),
        ];
        let plan = plan_registration(&bindings, 0x10000, None);
        let ids: Vec<_> = plan.hotkeys.iter().map(|h| h.id).collect();
        assert_eq!(ids, [0x10000, 0x10002]);
        assert_eq!(plan.refused.len(), 1);
        assert_eq!(plan.refused[0].owner, BindingOwner::Duplicate);
        assert!(plan.stale.is_empty() && plan.unspelled.is_empty());
    }

    fn sequences(plan: &Plan) -> Vec<&str> {
        plan.hotkeys.iter().map(|h| h.sequence.as_str()).collect()
    }

    #[test]
    fn a_sign_with_shift_is_registered_as_the_layout_types_it() {
        let bindings =
            ["/", ",", ".", "1", "3", "6", "k"].map(|key| binding(key, true, true, false));
        for (layout, expected) in [
            ("us", ["?", "<", ">", "!", "#", "^", "Shift+K"]),
            ("br", ["?", "<", ">", "!", "#", "DEAD_DIAERESIS", "Shift+K"]),
            ("de", ["/", ";", ":", "!", "§", "&", "Shift+K"]),
            ("fr", ["/", "?", ".", "1", "3", "6", "Shift+K"]),
        ] {
            let plan = plan_registration(&bindings, 0, Some(system_layout(layout).into()));
            assert_eq!(
                sequences(&plan),
                expected.map(|key| format!("Ctrl+{key}")),
                "{layout}"
            );
            assert!(plan.refused.is_empty(), "{layout}");
        }
        let plan = plan_registration(&bindings[..1], 0, None);
        assert_eq!(sequences(&plan), ["Ctrl+Shift+/"], "no layout");
    }

    #[test]
    fn the_old_entries_and_the_key_without_a_text_are_named_with_their_numbers() {
        let bindings = ["6", "k"].map(|key| binding(key, true, true, false));
        let plan = plan_registration(&bindings, 0, Some(system_layout("br").into()));
        let entry = |name: &str, keys| ListedShortcut {
            name: name.to_owned(),
            keys,
        };
        assert_eq!(plan.stale, [entry("tessera:Ctrl+Shift+6", 0x0600_0036)]);
        assert_eq!(
            plan.unspelled,
            [entry("tessera:Ctrl+DEAD_DIAERESIS", 0x0500_1257)]
        );
    }

    #[test]
    fn all_default_shift_and_sign_shortcuts_and_a_recorded_sign_plan_for_us_and_abnt2() {
        let chord = |key: &str, control| KeyBinding {
            chord: KeyChord {
                key: key.to_owned(),
                modifiers: Modifiers {
                    control,
                    alt: true,
                    shift: true,
                    super_key: false,
                },
            },
            action: ShortcutAction::ToggleFloat,
        };
        let bindings = [
            chord("/", false),
            chord(",", false),
            chord(".", false),
            chord("1", true),
            chord("2", true),
            chord("3", true),
            chord("4", true),
            chord("5", true),
            chord("6", true),
            chord("7", true),
            chord("8", true),
            chord("9", true),
            chord("0", true),
            chord("minus", false),
        ];
        let us = [
            "Alt+?",
            "Alt+<",
            "Alt+>",
            "Ctrl+Alt+!",
            "Ctrl+Alt+@",
            "Ctrl+Alt+#",
            "Ctrl+Alt+$",
            "Ctrl+Alt+%",
            "Ctrl+Alt+^",
            "Ctrl+Alt+&",
            "Ctrl+Alt+*",
            "Ctrl+Alt+(",
            "Ctrl+Alt+)",
            "Alt+_",
        ];
        let br = [
            "Alt+?",
            "Alt+<",
            "Alt+>",
            "Ctrl+Alt+!",
            "Ctrl+Alt+@",
            "Ctrl+Alt+#",
            "Ctrl+Alt+$",
            "Ctrl+Alt+%",
            "Ctrl+Alt+DEAD_DIAERESIS",
            "Ctrl+Alt+&",
            "Ctrl+Alt+*",
            "Ctrl+Alt+(",
            "Ctrl+Alt+)",
            "Alt+_",
        ];
        for (layout, expected) in [("us", us), ("br", br)] {
            let plan = plan_registration(&bindings, 0, Some(system_layout(layout).into()));
            assert_eq!(sequences(&plan), expected, "{layout}");
            assert!(plan.refused.is_empty(), "{layout}");
            assert_eq!(plan.stale.len(), bindings.len(), "{layout}");
        }
        let br_plan = plan_registration(&bindings, 0, Some(system_layout("br").into()));
        assert_eq!(
            br_plan.unspelled,
            [ListedShortcut {
                name: "tessera:Ctrl+Alt+DEAD_DIAERESIS".to_owned(),
                keys: 0x0D00_1257,
            }]
        );
    }
}
