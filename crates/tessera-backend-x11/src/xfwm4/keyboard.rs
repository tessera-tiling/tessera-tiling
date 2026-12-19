// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure XKB keymap translation and collision planning.
//!
//! The adapter does not claim XFCE's already-registered accelerators. Upstream
//! xfwm4-4.20.0 queries shortcut chords from the `xfce4-keyboard-shortcuts` channel
//! via `xfce_shortcuts_provider_new("xfwm4")` (`src/settings.c:1098`), reading the
//! user-customized bindings (`/xfwm4/custom/`, into which the provider clones the
//! defaults) (`src/settings.c:567-570`, `:533`, `:405-410`, `:449-468`), while
//! desktop commands reside under `/commands/custom/`. Callers obtain occupied chords
//! from the XFCE shortcuts provider before attempting X grabs; this module is
//! deterministic and never grabs a key itself.

use std::collections::HashSet;

use tessera_backend::facets::{ProtocolKeymap, plan_shortcut_registration};
use tessera_backend::{
    BindingCollision, BindingOwner, KeyBinding, KeyChord, Modifiers, ShortcutAction,
    UnresolvedReason,
};
use tessera_core::actions::keys::{BaseModifier, neutral_key};

use tessera_core::actions::chord::{
    ChordError, ModifierGroup, ParsedChord, PrimaryModifier, accelerator_error,
    chord_modifier_name, parse_shortcut_accelerator, parse_shortcut_chord,
};

/// Parses `mod+mod+key` spelling through the shared chord grammar of `tessera-core` and maps modifier groups
/// onto the backend's semantic modifiers.
pub fn parse_chord(value: &str) -> Result<KeyChord, ChordError> {
    // A leading or doubled `+` is an empty modifier token, not a missing modifier.
    if let Some((modifier, _)) = value.rsplit_once('+')
        && modifier.split('+').any(|part| part.trim().is_empty())
    {
        return Err(ChordError::UnknownModifier(String::new()));
    }
    let parsed = match parse_shortcut_chord(value) {
        Ok(parsed) => parsed,
        // The shared grammar refuses an unmodified text key. This adapter still
        // grabs one when the key is in its table (`space`, `f1`).
        Err(ChordError::MissingModifier(key)) if keysym_for_name(&key).is_some() => ParsedChord {
            groups: Vec::new(),
            key,
        },
        Err(error) => return Err(error),
    };
    let mut modifiers = Modifiers::default();
    for group in parsed.groups {
        assign_modifier(&mut modifiers, group)?;
    }
    let key = neutral_key(&parsed.key);
    if keysym_for_name(&key).is_none() {
        return Err(ChordError::UnknownKey(parsed.key));
    }
    Ok(KeyChord { key, modifiers })
}

/// Parses GTK/xfconf accelerator spelling through the shared chord grammar.
pub fn parse_accel(value: &str) -> Result<KeyChord, ChordError> {
    if !value.contains('<') {
        return parse_chord(value);
    }
    let primary = PrimaryModifier::Control;
    let (raw_key, mod_names) = parse_shortcut_accelerator(value, primary)
        .map_err(|_| accelerator_error(value, primary))?;
    let mut modifiers = Modifiers::default();
    for name in mod_names {
        let base = BaseModifier::from_alias(&name).ok_or(ChordError::UnknownModifier(name))?;
        set_modifier(&mut modifiers, base)?;
    }
    let key = neutral_key(&raw_key);
    if keysym_for_name(&key).is_none() {
        return Err(ChordError::UnknownKey(raw_key));
    }
    Ok(KeyChord { key, modifiers })
}

fn assign_modifier(modifiers: &mut Modifiers, group: ModifierGroup) -> Result<(), ChordError> {
    let base = group
        .base()
        .ok_or_else(|| ChordError::UnknownModifier(format!("{group:?}").to_ascii_lowercase()))?;
    set_modifier(modifiers, base)
}

/// Sets the modifier flag of a base modifier; a repeat is a duplicate.
fn set_modifier(modifiers: &mut Modifiers, base: BaseModifier) -> Result<(), ChordError> {
    let flag = match base {
        BaseModifier::Shift => &mut modifiers.shift,
        BaseModifier::Control => &mut modifiers.control,
        BaseModifier::Alt => &mut modifiers.alt,
        BaseModifier::Super => &mut modifiers.super_key,
    };
    if *flag {
        return Err(ChordError::DuplicateModifier(
            chord_modifier_name(base).to_owned(),
        ));
    }
    *flag = true;
    Ok(())
}

/// The server keymap is not a whole number of keycode rows.
#[derive(Debug, thiserror::Error)]
#[error("keyboard mapping length is not a whole number of keycode rows")]
pub struct MalformedKeymap;

/// One server keymap: a row of keysyms for each keycode.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Keymap {
    min_keycode: u8,
    keysyms_per_keycode: u8,
    keysyms: Vec<u32>,
}

impl Keymap {
    pub fn new(
        min_keycode: u8,
        keysyms_per_keycode: u8,
        keysyms: Vec<u32>,
    ) -> Result<Self, MalformedKeymap> {
        if keysyms_per_keycode == 0
            || !keysyms
                .len()
                .is_multiple_of(usize::from(keysyms_per_keycode))
        {
            return Err(MalformedKeymap);
        }
        Ok(Self {
            min_keycode,
            keysyms_per_keycode,
            keysyms,
        })
    }

    /// The keycode of `keysym`, searched column by column like libX11's
    /// `XKeysymToKeycode` (which xfwm4 uses, `src/keyboard.c:77`): group 1
    /// level 1 on any key beats a lower keycode that has it in a later column.
    pub fn keycode_for(&self, keysym: u32) -> Option<u8> {
        let per = usize::from(self.keysyms_per_keycode);
        (0..per).find_map(|column| {
            self.keysyms
                .chunks_exact(per)
                .position(|row| row[column] == keysym)
                .map(|index| self.min_keycode.saturating_add(index as u8))
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OccupiedBinding {
    pub chord: KeyChord,
    pub command: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyGrab {
    pub keycode: u8,
    pub modifiers: u16,
    pub action: ShortcutAction,
    /// The configured binding, for the collision a refused grab reports.
    pub binding: KeyBinding,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnresolvedBinding {
    pub binding: KeyBinding,
    pub reason: UnresolvedReason,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GrabPlan {
    pub grabs: Vec<KeyGrab>,
    pub collisions: Vec<BindingCollision>,
    pub unresolved: Vec<UnresolvedBinding>,
}

/// X11 [`ProtocolKeymap`] implementation over an XKB [`Keymap`] and XFCE occupied bindings.
pub struct X11ProtocolKeymap<'a> {
    keymap: &'a Keymap,
    occupied: &'a [OccupiedBinding],
}

impl<'a> X11ProtocolKeymap<'a> {
    /// Creates a [`ProtocolKeymap`] view over `keymap` and `occupied`.
    #[must_use]
    pub const fn new(keymap: &'a Keymap, occupied: &'a [OccupiedBinding]) -> Self {
        Self { keymap, occupied }
    }
}

/// Resolved X11 shortcut slot: canonical chord plus X11 keycode and modifier mask.
#[derive(Clone, Debug)]
pub struct X11ShortcutSlot {
    pub chord: KeyChord,
    pub keycode: u8,
    pub modifiers: u16,
}

impl PartialEq for X11ShortcutSlot {
    fn eq(&self, other: &Self) -> bool {
        self.chord == other.chord
    }
}

impl Eq for X11ShortcutSlot {}

impl std::hash::Hash for X11ShortcutSlot {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.chord.hash(state);
    }
}

impl ProtocolKeymap for X11ProtocolKeymap<'_> {
    type Slot = X11ShortcutSlot;

    fn is_printable_key(&self, key: &str) -> bool {
        let name = neutral_key(key);
        name.chars().count() == 1
            || matches!(
                name.as_str(),
                "comma"
                    | "period"
                    | "minus"
                    | "equal"
                    | "bracketleft"
                    | "bracketright"
                    | "semicolon"
                    | "apostrophe"
                    | "slash"
                    | "backslash"
                    | "grave"
            )
    }

    fn resolve(&self, chord: &KeyChord) -> Result<Self::Slot, UnresolvedReason> {
        let canonical = canonical_chord(chord);
        let keysym = keysym_for_name(&canonical.key).ok_or(UnresolvedReason::KeysymUnmapped)?;
        let keycode = self
            .keymap
            .keycode_for(keysym)
            .ok_or(UnresolvedReason::KeyNotInLayout)?;
        let modifiers = u16::from(canonical.modifiers.shift)
            | (u16::from(canonical.modifiers.control) << 2)
            | (u16::from(canonical.modifiers.alt) << 3)
            | (u16::from(canonical.modifiers.super_key) << 6);
        Ok(X11ShortcutSlot {
            chord: canonical,
            keycode,
            modifiers,
        })
    }

    fn reserved_owner(&self, slot: &Self::Slot) -> Option<BindingOwner> {
        self.occupied
            .iter()
            .find(|entry| canonical_chord(&entry.chord) == slot.chord)
            .map(|entry| BindingOwner::occupied_command(entry.command.clone()))
    }
}

/// Judges collisions, printable-key guards, and duplicates on the canonical keysym spelling
/// via [`plan_shortcut_registration`], mapping accepted bindings to X11 keycodes.
pub fn plan_keycode_grabs(
    bindings: &[KeyBinding],
    keymap: &Keymap,
    occupied: &[OccupiedBinding],
) -> GrabPlan {
    // Nothing is installed here: the session sends every grab in one batch afterwards.
    let adapter = X11ProtocolKeymap::new(keymap, occupied);
    let planned = plan_shortcut_registration(&adapter, bindings);
    let mut plan = GrabPlan::default();
    for entry in planned.entries {
        plan.grabs.push(KeyGrab {
            keycode: entry.slot.keycode,
            modifiers: entry.slot.modifiers,
            action: entry.binding.action,
            binding: entry.binding,
        });
    }
    for indexed in planned.collisions {
        match indexed.collision.owner {
            BindingOwner::Unresolved { reason } => {
                plan.unresolved.push(UnresolvedBinding {
                    binding: indexed.collision.binding,
                    reason,
                });
            }
            _ => {
                plan.collisions.push(indexed.collision);
            }
        }
    }
    plan
}

/// The chord with its key folded to the backend's neutral name (`enter` and `Return` are one key).
fn canonical_chord(chord: &KeyChord) -> KeyChord {
    KeyChord {
        key: neutral_key(&chord.key),
        modifiers: chord.modifiers,
    }
}

/// The X11 keysym of a neutral key name (the output of [`neutral_key`]); the adapter's
/// numeric table only.
fn keysym_for_name(name: &str) -> Option<u32> {
    let name = neutral_key(name);
    let value = match name.as_str() {
        "space" => 0x20,
        "return" => 0xff0d,
        "escape" => 0xff1b,
        "left" => 0xff51,
        "up" => 0xff52,
        "right" => 0xff53,
        "down" => 0xff54,
        "tab" => 0xff09,
        "backspace" => 0xff08,
        "delete" => 0xffff,
        "insert" => 0xff63,
        "home" => 0xff50,
        "end" => 0xff57,
        "page_up" => 0xff55,
        "page_down" => 0xff56,
        "comma" => 0x2c,
        "period" => 0x2e,
        "minus" => 0x2d,
        "equal" => 0x3d,
        "bracketleft" => 0x5b,
        "bracketright" => 0x5d,
        "semicolon" => 0x3b,
        "apostrophe" => 0x27,
        "slash" => 0x2f,
        "backslash" => 0x5c,
        "grave" => 0x60,
        _ if name.len() == 1 => u32::from(name.as_bytes()[0]),
        _ if name
            .strip_prefix('f')
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| (1..=35).contains(&n)) =>
        {
            0xffbd + name[1..].parse::<u32>().ok()?
        }
        _ => return None,
    };
    Some(value)
}

/// Generates lock mask combinations for passive grabs (NumLock, ScrollLock and CapsLock).
///
/// Upstream xfwm4-4.20.0 grabs each shortcut across all 8 combinations of
/// `NumLockMask`, `ScrollLockMask`, and `LockMask` (`src/keyboard.c:169-198`).
pub(crate) fn lock_variants_with_caps(
    base: u16,
    capslock_mask: u16,
    numlock_mask: u16,
    scrolllock_mask: u16,
) -> Vec<u16> {
    let mut variants = Vec::new();
    for num in [0, numlock_mask] {
        for scroll in [0, scrolllock_mask] {
            for caps in [0, capslock_mask] {
                variants.push(base | num | scroll | caps);
            }
        }
    }
    variants.sort_unstable();
    variants.dedup();
    variants
}

/// Normalizes modifier bits by stripping Lock (CapsLock) and NumLock masks.
///
/// Upstream xfwm4-4.20.0 strips lock bits (`MODIFIER_MASK & ~IGNORE_MASK`) when
/// resolving modifier maps and matching key events (`src/keyboard.c:116`, `src/screen.c:593`).
pub(crate) fn normalize_modifiers_with_caps(
    modifiers: u16,
    capslock_mask: u16,
    numlock_mask: u16,
    scrolllock_mask: u16,
) -> u16 {
    // 0x00ff: Shift..Mod5. Button1-5 (0x100-0x1000) and the XKB group bits are
    // not chord modifiers (xfwm4 `MODIFIER_MASK`, `src/keyboard.c:38`).
    modifiers & 0x00ff & !capslock_mask & !numlock_mask & !scrolllock_mask
}

/// Identifies modifier bit positions for CapsLock (`XK_Caps_Lock`), NumLock (`XK_Num_Lock`),
/// and ScrollLock (`XK_Scroll_Lock`), mirroring upstream xfwm4-4.20.0 `initModifiers`
/// (`src/keyboard.c:324-331`).
pub(crate) fn add_lock_keysyms(masks: &mut (u16, u16, u16), index: usize, keysyms: &[u32]) {
    if keysyms.contains(&0xffe5) {
        masks.0 |= 1 << index;
    }
    if keysyms.contains(&0xff7f) {
        masks.1 |= 1 << index;
    }
    if keysyms.contains(&0xff14) {
        masks.2 |= 1 << index;
    }
}

/// Information about an occupied Xfconf shortcut entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XfconfShortcut {
    pub chord: String,
    pub command: String,
}

/// Parses occupied shortcut lines from xfconf-query output.
///
/// Only the customized channels count: the window manager reads the
/// `/xfwm4/custom/` base (the provider clones the defaults into it and
/// writes `custom/override=true`), and the application commands live under
/// `/commands/custom/`. The `/xfwm4/default/` and `/commands/default/`
/// properties are the shipped defaults the provider has already cloned, so
/// reading them would report chords the window manager does not hold.
pub fn parse_xfconf_inventory(output: &str) -> Vec<XfconfShortcut> {
    let mut shortcuts = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("/commands/custom/override")
            || line.contains("/startup-notify")
        {
            continue;
        }
        let rest = line
            .strip_prefix("/commands/custom/")
            .or_else(|| line.strip_prefix("/xfwm4/custom/"));
        if let Some(rest) = rest
            && let Some((chord, cmd)) = rest.split_once(' ').or_else(|| rest.split_once('\t'))
        {
            shortcuts.push(XfconfShortcut {
                chord: chord.trim().to_owned(),
                command: cmd.trim().to_owned(),
            });
        }
    }
    shortcuts
}

/// Converts xfconf-query output into occupied chords the planner can compare.
///
/// An accelerator this vocabulary cannot parse is skipped: this adapter cannot
/// grab it either, so it never becomes a grab. Non-comparable shortcuts are
/// logged at debug level deduplicated by unparsed key.
pub fn occupied_from_inventory(output: &str) -> Vec<OccupiedBinding> {
    let mut reported_keys = HashSet::new();
    parse_xfconf_inventory(output)
        .into_iter()
        .filter_map(|entry| match parse_accel(&entry.chord) {
            Ok(chord) => Some(OccupiedBinding {
                chord,
                command: entry.command,
            }),
            Err(error) => {
                let key = match &error {
                    ChordError::UnknownKey(k) => k.clone(),
                    ChordError::UnknownModifier(m) => format!("modifier:{m}"),
                    ChordError::DuplicateModifier(m) => format!("dup_modifier:{m}"),
                    ChordError::MissingModifier(m) => format!("missing_modifier:{m}"),
                };
                if reported_keys.insert(key) {
                    tessera_backend::trace::log_event_detail(
                        crate::adapter::XFWM4_SLUG,
                        &format_args!(
                            "xfce shortcut {:?} is not comparable: {error:?}",
                            entry.chord
                        ),
                    );
                }
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// XKeysymToKeycode scans column by column, so group 1 level 1 wins over a
    /// lower keycode that carries the keysym in a later column.
    #[test]
    fn keycode_for_prefers_the_first_column_like_xkeysymtokeycode() {
        let (y, big_y, z, big_z) = (0x79, 0x59, 0x7a, 0x5a);
        let us_de = Keymap::new(29, 4, vec![y, big_y, z, big_z, z, big_z, y, big_y]).unwrap();
        assert_eq!(us_de.keycode_for(z), Some(30));
        assert_eq!(us_de.keycode_for(y), Some(29));
        let de_us = Keymap::new(29, 4, vec![z, big_z, y, big_y, y, big_y, z, big_z]).unwrap();
        assert_eq!(de_us.keycode_for(z), Some(29));
        assert_eq!(de_us.keycode_for(y), Some(30));
        assert_eq!(us_de.keycode_for(0x1234), None);
    }

    #[test]
    fn chord_parser_maps_modifier_names() {
        assert_eq!(
            parse_chord("alt+shift+j").unwrap().modifiers,
            Modifiers {
                alt: true,
                shift: true,
                ..Modifiers::default()
            }
        );
        assert_eq!(
            parse_accel("<Primary><Alt>t").unwrap(),
            parse_chord("ctrl+alt+t").unwrap()
        );
    }
}

#[cfg(test)]
mod lock_mapping_tests {
    use super::*;

    #[test]
    fn capslock_in_server_modifier_map_controls_grabs_and_events() {
        let mut masks = (0, 0, 0);
        for (index, keysyms) in [
            (1, &[0x0061][..]),
            (4, &[0xff7f][..]),
            (5, &[0xff14][..]),
            (6, &[0xffe5][..]),
        ] {
            add_lock_keysyms(&mut masks, index, keysyms);
        }
        assert_eq!(masks, (64, 16, 32));
        assert_eq!(
            lock_variants_with_caps(8, masks.0, masks.1, masks.2),
            vec![8, 24, 40, 56, 72, 88, 104, 120]
        );
        assert_eq!(
            normalize_modifiers_with_caps(8 | 64 | 16 | 32, masks.0, masks.1, masks.2),
            8
        );
        assert_eq!(
            normalize_modifiers_with_caps(8 | 2, masks.0, masks.1, masks.2),
            10
        );
    }

    /// The classic LockMask (bit 1) is the CapsLock mask when the server map
    /// names no other: the grabs and the event match must agree on it.
    #[test]
    fn lock_masks_expand_passive_grabs_and_normalize_key_events() {
        assert_eq!(lock_variants_with_caps(8, 2, 16, 0), vec![8, 10, 24, 26]);
        assert_eq!(
            lock_variants_with_caps(8, 2, 16, 32),
            vec![8, 10, 24, 26, 40, 42, 56, 58]
        );
        assert_eq!(lock_variants_with_caps(8, 2, 0, 0), vec![8, 10]);
        assert_eq!(normalize_modifiers_with_caps(8 | 2 | 16 | 32, 2, 16, 32), 8);
    }

    /// A held mouse button (Button1..5, bits 8-12) and the XKB group bits are
    /// not modifiers of the chord: xfwm4 compares `state & MODIFIER_MASK`.
    #[test]
    fn button_and_group_bits_do_not_hide_a_shortcut() {
        let mod4 = 64;
        for extra in [0x0100, 0x0400, 0x1000, 0x2000] {
            assert_eq!(normalize_modifiers_with_caps(mod4 | extra, 2, 16, 32), mod4);
        }
    }

    #[test]
    fn protocol_keymap_refuses_unmodified_printable_keys_and_allows_guarded_or_non_text() {
        let mut keysyms = vec![0; 58];
        keysyms[0] = 0x61; // keycode 10: 'a'
        keysyms[57] = 0xffbe; // keycode 67: 'F1'
        let map = Keymap::new(10, 1, keysyms).expect("test keymap");
        let bindings = vec![
            KeyBinding {
                chord: KeyChord {
                    key: "a".to_owned(),
                    modifiers: Modifiers {
                        shift: true,
                        ..Modifiers::NONE
                    },
                },
                action: ShortcutAction::FocusMain,
            },
            KeyBinding {
                chord: KeyChord {
                    key: "comma".to_owned(),
                    modifiers: Modifiers::NONE,
                },
                action: ShortcutAction::ToggleFloat,
            },
            KeyBinding {
                chord: KeyChord {
                    key: "F1".to_owned(),
                    modifiers: Modifiers::NONE,
                },
                action: ShortcutAction::RelaunchController,
            },
            KeyBinding {
                chord: KeyChord {
                    key: "a".to_owned(),
                    modifiers: Modifiers {
                        super_key: true,
                        ..Modifiers::NONE
                    },
                },
                action: ShortcutAction::SwapMain,
            },
        ];

        let plan = plan_keycode_grabs(&bindings, &map, &[]);
        assert_eq!(plan.grabs.len(), 2);
        assert_eq!(plan.grabs[0].action, ShortcutAction::RelaunchController);
        assert_eq!(plan.grabs[1].action, ShortcutAction::SwapMain);
        assert_eq!(plan.unresolved.len(), 2);
        assert_eq!(
            plan.unresolved[0].reason,
            UnresolvedReason::UnmodifiedTextKey
        );
        assert_eq!(
            plan.unresolved[1].reason,
            UnresolvedReason::UnmodifiedTextKey
        );
    }
}
