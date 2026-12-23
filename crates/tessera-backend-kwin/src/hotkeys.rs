// SPDX-License-Identifier: GPL-3.0-or-later
//! Global shortcuts on KWin: how a Tessera chord is spelled for the script.
//!
//! The script grabs a shortcut with `registerShortcut(title, text, keySequence, callback)`, which
//! takes a Qt key sequence (`Ctrl+Alt+K`, `Meta+Left`). The translation is pure and lives here so
//! the daemon decides what cannot be grabbed (a key with no Qt name, a text key typed alone, a
//! chord repeated) before anything crosses the bus.

use tessera_backend::facets::{
    BindingCollision, KeyBinding, KeyChord, Modifiers, ProtocolKeymap, UnresolvedReason,
    plan_shortcut_registration,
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

/// [`ProtocolKeymap`] for KWin's `registerShortcut` Qt key-sequence grammar.
pub(crate) struct KwinKeymap;

impl ProtocolKeymap for KwinKeymap {
    type Slot = String;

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
}

/// Spells every binding for the script. The id is `base` plus the binding's position, so an
/// answer or a trigger names the binding it is about without the script knowing of actions, and
/// a trigger left over from an earlier registration never names a grab of this one.
pub(crate) fn plan_registration(bindings: &[KeyBinding], base: u32) -> Plan {
    let planned = plan_shortcut_registration(&KwinKeymap, bindings);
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
    Plan { hotkeys, refused }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let plan = plan_registration(&bindings, 0x10000);
        let ids: Vec<_> = plan.hotkeys.iter().map(|h| h.id).collect();
        assert_eq!(ids, [0x10000, 0x10002]);
        assert_eq!(plan.refused.len(), 1);
        assert_eq!(plan.refused[0].owner, BindingOwner::Duplicate);
    }
}
