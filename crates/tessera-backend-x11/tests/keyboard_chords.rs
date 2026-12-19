// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Integration tests for X11 keyboard chord parsing, canonicalization,
//! modifier masks, and collision detection.

use tessera_backend::{
    BindingOwner, KeyBinding, KeyChord, Modifiers, ShortcutAction, UnresolvedReason,
};
use tessera_backend_x11::xfwm4::keyboard::{
    GrabPlan, Keymap, OccupiedBinding, occupied_from_inventory, parse_accel, parse_chord,
    plan_keycode_grabs,
};
use tessera_core::actions::chord::ChordError;

/// X11 modifier bitmasks as calculated by `plan_keycode_grabs`:
/// - Shift: bit 0 (value 1)
/// - Control: bit 2 (value 4)
/// - Alt / Mod1: bit 3 (value 8)
/// - Super / Mod4: bit 6 (value 64)
const MASK_SHIFT: u16 = 1;
const MASK_CONTROL: u16 = 4;
const MASK_ALT: u16 = 8;
const MASK_SUPER: u16 = 64;

fn test_binding(chord: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: parse_chord(chord).expect("valid chord for test binding"),
        action,
    }
}

fn keymap_from_entries(entries: &[(u8, &[u32])]) -> Keymap {
    let min = entries.first().expect("entries are non-empty").0;
    let per = entries
        .iter()
        .map(|(_, syms)| syms.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let max = entries
        .iter()
        .map(|(code, _)| *code)
        .max()
        .expect("entries non-empty");
    let mut keysyms = vec![0; usize::from(max - min + 1) * per];
    for (code, syms) in entries {
        let offset = usize::from(*code - min) * per;
        keysyms[offset..offset + syms.len()].copy_from_slice(syms);
    }
    Keymap::new(min, per as u8, keysyms).expect("test keymap is well formed")
}

// ---------------------------------------------------------------------------
// 1. Modifier combinations (mod1, mod2, shift, control, alt, super)
// ---------------------------------------------------------------------------

/// `c` control, `a` alt, `s` shift, `m` super.
fn mods(flags: &str) -> Modifiers {
    Modifiers {
        control: flags.contains('c'),
        alt: flags.contains('a'),
        shift: flags.contains('s'),
        super_key: flags.contains('m'),
    }
}

#[test]
fn modifier_spellings_parse_to_canonical_modifiers() {
    let rows: [(&str, &str, &[&str]); 11] = [
        // mod1: Option + Shift, mapped to Alt + Shift.
        (
            "j",
            "as",
            &[
                "alt+shift+j",
                "option+shift+j",
                "mod1+shift+j",
                "shift+alt+j",
                "shift+option+j",
                "shift+mod1+j",
                "ALT+SHIFT+J",
                "Option+Shift+j",
            ],
        ),
        // mod2: Control + Option + Shift, mapped to Control + Alt + Shift.
        (
            "space",
            "cas",
            &[
                "ctrl+alt+shift+space",
                "control+alt+shift+space",
                "ctrl+option+shift+space",
                "control+option+shift+space",
                "ctrl+mod1+shift+space",
                "shift+alt+ctrl+space",
                "alt+shift+control+space",
                "shift+ctrl+option+space",
                "CTRL+ALT+SHIFT+SPACE",
            ],
        ),
        ("k", "c", &["ctrl+k", "control+k"]),
        ("k", "a", &["alt+k", "option+k", "mod1+k"]),
        ("k", "s", &["shift+k"]),
        ("k", "m", &["super+k", "command+k", "meta+k", "mod4+k"]),
        (
            "m",
            "casm",
            &[
                "ctrl+alt+shift+super+m",
                "command+option+control+shift+m",
                "meta+mod1+shift+ctrl+m",
            ],
        ),
        ("a", "cs", &["ctrl+shift+a"]),
        ("a", "cm", &["ctrl+super+a"]),
        ("a", "am", &["alt+super+a"]),
        ("a", "sm", &["shift+super+a"]),
    ];

    for (key, flags, spellings) in rows {
        for spelling in spellings {
            let chord =
                parse_chord(spelling).unwrap_or_else(|e| panic!("failed for {spelling}: {e:?}"));
            assert_eq!(chord.key, key, "key mismatch for {spelling}");
            assert_eq!(
                chord.modifiers,
                mods(flags),
                "modifiers mismatch for {spelling}"
            );
        }
    }
}

#[test]
fn gtk_accelerator_parsing_handles_modifier_names() {
    assert_eq!(
        parse_accel("<Primary><Alt>t").unwrap(),
        parse_chord("ctrl+alt+t").unwrap()
    );
    assert_eq!(
        parse_accel("<Control><Shift>w").unwrap(),
        parse_chord("ctrl+shift+w").unwrap()
    );
    assert_eq!(
        parse_accel("<Ctrl><Mod1>q").unwrap(),
        parse_chord("ctrl+alt+q").unwrap()
    );
    assert_eq!(
        parse_accel("<Shift><Alt>Return").unwrap(),
        parse_chord("shift+alt+Return").unwrap()
    );
    assert_eq!(
        parse_accel("<Super><Shift>space").unwrap(),
        parse_chord("super+shift+space").unwrap()
    );
    assert_eq!(
        parse_accel("<Shift><Alt>F4").unwrap(),
        parse_chord("shift+alt+F4").unwrap()
    );
    assert_eq!(parse_accel("F1").unwrap(), parse_chord("F1").unwrap());
    assert_eq!(
        parse_accel("<Meta><Mod4>x"),
        Err(ChordError::DuplicateModifier("super".to_owned()))
    );
}

#[test]
fn modifier_bitmasks_in_plan_keycode_grabs_are_accurate() {
    // keycode 10 -> F1 (0xffbe), a non-text key so unmodified/shift-only chords are allowed.
    let map = keymap_from_entries(&[(10, &[0xffbe])]);

    let test_cases = [
        ("f1", 0),
        ("shift+f1", MASK_SHIFT),
        ("ctrl+f1", MASK_CONTROL),
        ("alt+f1", MASK_ALT),
        ("super+f1", MASK_SUPER),
        ("shift+ctrl+f1", MASK_SHIFT | MASK_CONTROL),
        ("shift+alt+f1", MASK_SHIFT | MASK_ALT), // mod1: 1 | 8 = 9
        ("ctrl+alt+shift+f1", MASK_CONTROL | MASK_ALT | MASK_SHIFT), // mod2: 4 | 8 | 1 = 13
        ("ctrl+alt+f1", MASK_CONTROL | MASK_ALT),
        ("ctrl+super+f1", MASK_CONTROL | MASK_SUPER),
        ("alt+super+f1", MASK_ALT | MASK_SUPER),
        ("shift+super+f1", MASK_SHIFT | MASK_SUPER),
        (
            "ctrl+alt+shift+super+f1",
            MASK_SHIFT | MASK_CONTROL | MASK_ALT | MASK_SUPER, // 77
        ),
    ];

    for (chord_str, expected_mask) in test_cases {
        let bindings = vec![test_binding(chord_str, ShortcutAction::FocusMain)];
        let plan = plan_keycode_grabs(&bindings, &map, &[]);
        assert_eq!(
            plan.grabs.len(),
            1,
            "failed to grab {chord_str}: collisions={:?}, unresolved={:?}",
            plan.collisions,
            plan.unresolved
        );
        assert_eq!(
            plan.grabs[0].modifiers, expected_mask,
            "incorrect mask for {chord_str}"
        );
        assert_eq!(plan.grabs[0].keycode, 10);
    }
}

#[test]
fn accelerator_keys_are_folded_to_the_neutral_name() {
    for (accel, key) in [
        ("<Shift><Alt>Return", "return"),
        ("<Super>Page_Up", "page_up"),
        ("<Primary>F5", "f5"),
        ("<Alt>BackSpace", "backspace"),
    ] {
        assert_eq!(parse_accel(accel).unwrap().key, key, "{accel}");
    }
}

#[test]
fn keysym_lookup_for_all_canonical_keys_in_plan_keycode_grabs() {
    // Mapping table:
    // space=0x20, Return=0xff0d, Escape=0xff1b, Left=0xff51, Up=0xff52, Right=0xff53, Down=0xff54,
    // Tab=0xff09, BackSpace=0xff08, Delete=0xffff, comma=0x2c, period=0x2e, minus=0x2d, equal=0x3d,
    // bracketleft=0x5b, bracketright=0x5d, F1=0xffbe, F12=0xffc9, F35=0xffe0
    let entries = [
        (20, &[0x20][..]),            // space
        (21, &[0xff0d][..]),          // Return
        (22, &[0xff1b][..]),          // Escape
        (23, &[0xff51][..]),          // Left
        (24, &[0xff52][..]),          // Up
        (25, &[0xff53][..]),          // Right
        (26, &[0xff54][..]),          // Down
        (27, &[0xff09][..]),          // Tab
        (28, &[0xff08][..]),          // BackSpace
        (29, &[0xffff][..]),          // Delete
        (30, &[0x2c][..]),            // comma
        (31, &[0x2e][..]),            // period
        (32, &[0x2d][..]),            // minus
        (33, &[0x3d][..]),            // equal
        (34, &[0x5b][..]),            // bracketleft
        (35, &[0x5d][..]),            // bracketright
        (36, &[0xffbe][..]),          // F1
        (37, &[0xffc9][..]),          // F12
        (38, &[0xffe0][..]),          // F35
        (39, &[u32::from(b'z')][..]), // 'z'
    ];
    let map = keymap_from_entries(&entries);

    let chords = [
        ("alt+space", 20),
        ("alt+enter", 21),
        ("alt+escape", 22),
        ("alt+left", 23),
        ("alt+up", 24),
        ("alt+right", 25),
        ("alt+down", 26),
        ("alt+tab", 27),
        ("alt+backspace", 28),
        ("alt+delete", 29),
        ("alt+,", 30),
        ("alt+.", 31),
        ("alt+-", 32),
        ("alt+=", 33),
        ("alt+[", 34),
        ("alt+]", 35),
        ("alt+f1", 36),
        ("alt+F12", 37),
        ("alt+f35", 38),
        ("alt+z", 39),
    ];

    for (chord_str, expected_keycode) in chords {
        let bindings = vec![test_binding(chord_str, ShortcutAction::FocusMain)];
        let plan = plan_keycode_grabs(&bindings, &map, &[]);
        assert_eq!(
            plan.grabs.len(),
            1,
            "failed to map {chord_str}: unresolved={:?}, collisions={:?}",
            plan.unresolved,
            plan.collisions
        );
        assert_eq!(plan.grabs[0].keycode, expected_keycode);
    }
}

/// Every spelling the preferences accept, from `tessera-core`: a key added there fails this
/// test until the keysym table maps it.
fn config_named_keys() -> Vec<String> {
    tessera_core::actions::keys::named_key_spellings()
        .map(str::to_owned)
        .collect()
}

/// The keymap is empty of the key, so a key the table maps is `KeysymAbsentFromKeymap` and one
/// it does not is `KeysymUnmapped`: no expected keysym is copied here.
#[test]
fn every_key_the_config_accepts_has_a_keysym() {
    let mut keys = config_named_keys();
    keys.extend(('a'..='z').chain('0'..='9').map(String::from));
    keys.extend((1..=35).map(|n| format!("f{n}")));
    keys.extend([",", ".", "-", "=", "[", "]"].map(String::from));
    let map = keymap_from_entries(&[(8, &[0][..])]);

    let mut unmapped = Vec::new();
    for key in &keys {
        assert!(
            tessera_core::actions::keys::accelerator_key(key).is_some(),
            "{key} is not a canonical key"
        );
        let unmapped_key = match parse_chord(&format!("alt+{key}")) {
            Err(_) => true,
            Ok(chord) => {
                let binding = KeyBinding {
                    chord,
                    action: ShortcutAction::FocusMain,
                };
                plan_keycode_grabs(&[binding], &map, &[])
                    .unresolved
                    .iter()
                    .any(|u| u.reason == UnresolvedReason::KeysymUnmapped)
            }
        };
        if unmapped_key {
            unmapped.push(key.as_str());
        }
    }
    assert!(unmapped.is_empty(), "no keysym for {unmapped:?}");
}

// ---------------------------------------------------------------------------
// 3. Detection of duplicate bindings and grab collision planning
// ---------------------------------------------------------------------------

#[test]
fn detects_exact_duplicate_bindings() {
    let map = keymap_from_entries(&[(10, &[0x6a])]); // 10 -> 'j'
    let bindings = vec![
        test_binding("alt+shift+j", ShortcutAction::FocusCounterClockwise),
        test_binding("alt+shift+j", ShortcutAction::FocusClockwise),
    ];

    let plan = plan_keycode_grabs(&bindings, &map, &[]);
    assert_eq!(
        plan.grabs.len(),
        1,
        "only the first binding should be grabbed"
    );
    assert_eq!(plan.grabs[0].action, ShortcutAction::FocusCounterClockwise);

    assert_eq!(plan.collisions.len(), 1);
    assert_eq!(plan.collisions[0].owner, BindingOwner::Duplicate);
    assert_eq!(
        plan.collisions[0].binding.action,
        ShortcutAction::FocusClockwise
    );
}

#[test]
fn detects_semantically_equivalent_duplicate_bindings() {
    let map = keymap_from_entries(&[(10, &[0x6b]), (11, &[0xff0d])]); // 'k', Return
    let bindings = vec![
        // Same chord with different modifier ordering and aliases:
        test_binding("alt+shift+k", ShortcutAction::FocusClockwise),
        test_binding("shift+option+k", ShortcutAction::FocusCounterClockwise),
        // Same chord with key alias and case differences:
        test_binding("mod1+shift+enter", ShortcutAction::SwapMain),
        test_binding("alt+shift+RETURN", ShortcutAction::FocusMain),
    ];

    let plan = plan_keycode_grabs(&bindings, &map, &[]);
    assert_eq!(
        plan.grabs.len(),
        2,
        "exactly two unique chords should be grabbed"
    );
    assert_eq!(plan.collisions.len(), 2);
    assert_eq!(plan.collisions[0].owner, BindingOwner::Duplicate);
    assert_eq!(plan.collisions[1].owner, BindingOwner::Duplicate);
}

#[test]
fn detects_multiple_duplicates_for_same_chord() {
    let map = keymap_from_entries(&[(10, &[0x6a])]);
    let bindings = vec![
        test_binding("ctrl+alt+j", ShortcutAction::FocusMain),
        test_binding("ctrl+alt+j", ShortcutAction::SwapMain),
        test_binding("alt+ctrl+j", ShortcutAction::CycleLayoutForward),
    ];

    let plan = plan_keycode_grabs(&bindings, &map, &[]);
    assert_eq!(plan.grabs.len(), 1);
    assert_eq!(plan.collisions.len(), 2);
    assert!(
        plan.collisions
            .iter()
            .all(|c| c.owner == BindingOwner::Duplicate)
    );
}

#[test]
fn detects_collision_with_occupied_xfce_binding() {
    let map = keymap_from_entries(&[(10, &[0x74]), (11, &[0x6a])]); // 't', 'j'
    let bindings = vec![
        test_binding("ctrl+alt+t", ShortcutAction::ToggleFloat),
        test_binding("ctrl+alt+j", ShortcutAction::FocusCounterClockwise),
    ];
    let occupied = vec![OccupiedBinding {
        chord: parse_chord("ctrl+alt+t").unwrap(),
        command: "xfce4-terminal".to_owned(),
    }];

    let plan = plan_keycode_grabs(&bindings, &map, &occupied);
    assert_eq!(plan.grabs.len(), 1);
    assert_eq!(plan.grabs[0].action, ShortcutAction::FocusCounterClockwise);

    assert_eq!(plan.collisions.len(), 1);
    assert_eq!(
        plan.collisions[0].owner,
        BindingOwner::Occupied {
            owner: Some("xfce4-terminal".to_owned()),
        }
    );
    assert_eq!(
        plan.collisions[0].binding.action,
        ShortcutAction::ToggleFloat
    );
}

#[test]
fn occupied_collision_takes_precedence_over_duplicate() {
    let map = keymap_from_entries(&[(10, &[0x74])]);
    let bindings = vec![
        test_binding("ctrl+alt+t", ShortcutAction::ToggleFloat),
        test_binding("alt+ctrl+t", ShortcutAction::FocusMain),
    ];
    let occupied = vec![OccupiedBinding {
        chord: parse_chord("ctrl+alt+t").unwrap(),
        command: "xfce4-terminal".to_owned(),
    }];

    let plan = plan_keycode_grabs(&bindings, &map, &occupied);
    assert_eq!(plan.grabs.len(), 0, "occupied chords must never be grabbed");
    // Both occurrences are flagged as occupied collisions
    assert_eq!(plan.collisions.len(), 2);
    for collision in &plan.collisions {
        assert_eq!(
            collision.owner,
            BindingOwner::Occupied {
                owner: Some("xfce4-terminal".to_owned()),
            }
        );
    }
}

#[test]
fn distinct_modifier_combinations_on_same_key_do_not_collide() {
    let map = keymap_from_entries(&[(65, &[0x20])]); // 65 -> space
    let bindings = vec![
        test_binding("alt+shift+space", ShortcutAction::CycleLayoutForward),
        test_binding("ctrl+alt+shift+space", ShortcutAction::CycleLayoutBackward),
        test_binding("ctrl+space", ShortcutAction::FocusMain),
        test_binding("space", ShortcutAction::ToggleFloat),
    ];

    let plan = plan_keycode_grabs(&bindings, &map, &[]);
    assert!(
        plan.collisions.is_empty(),
        "distinct chords must not collide"
    );
    assert_eq!(plan.grabs.len(), 4);
}

#[test]
fn plan_keycode_grabs_records_unresolved_bindings_accurately() {
    // Keymap only knows keycode 10 -> 'a' (0x61)
    let map = keymap_from_entries(&[(10, &[0x61])]);

    let bindings = vec![
        // Valid binding in keymap
        test_binding("ctrl+a", ShortcutAction::FocusMain),
        // Key is recognized by keysym table (space=0x20) but missing from this keymap
        test_binding("ctrl+space", ShortcutAction::CycleLayoutForward),
    ];

    let plan = plan_keycode_grabs(&bindings, &map, &[]);
    assert_eq!(plan.grabs.len(), 1);
    assert_eq!(plan.grabs[0].action, ShortcutAction::FocusMain);

    assert_eq!(plan.unresolved.len(), 1);
    assert_eq!(plan.unresolved[0].reason, UnresolvedReason::KeyNotInLayout);

    // Binding with a key chord not in keysym table
    let mut custom_binding = test_binding("ctrl+a", ShortcutAction::ShrinkMain);
    custom_binding.chord.key = "nonexistent_symbol".to_owned();
    let plan2 = plan_keycode_grabs(&[custom_binding], &map, &[]);
    assert_eq!(plan2.unresolved.len(), 1);
    assert_eq!(plan2.unresolved[0].reason, UnresolvedReason::KeysymUnmapped);
}

#[test]
fn without_configured_bindings_the_adapter_plans_nothing() {
    // The default chords live in `tessera-config`; a table here would be a
    // second source of truth, so no configured binding plans nothing.
    let map = keymap_from_entries(&[
        (38, &[0x6a, 0x4a]),
        (39, &[0x6b, 0x4b]),
        (65, &[0x20, 0x20]),
    ]);
    assert_eq!(plan_keycode_grabs(&[], &map, &[]), GrabPlan::default());
}

#[test]
fn plan_keycode_grabs_uses_the_keycode_of_a_multi_column_keymap_entry() {
    let map = keymap_from_entries(&[(38, &[0x6a, 0x4a]), (39, &[0x6b, 0x4b])]);
    let plan = plan_keycode_grabs(
        &[
            test_binding("alt+shift+j", ShortcutAction::FocusCounterClockwise),
            test_binding("ctrl+alt+shift+k", ShortcutAction::SwapClockwise),
        ],
        &map,
        &[],
    );
    assert!(plan.collisions.is_empty(), "{:?}", plan.collisions);
    assert!(plan.unresolved.is_empty(), "{:?}", plan.unresolved);
    let grab = |action| {
        plan.grabs
            .iter()
            .find(|grab| grab.action == action)
            .unwrap_or_else(|| panic!("{action:?} never became a grab"))
    };
    let j = grab(ShortcutAction::FocusCounterClockwise);
    assert_eq!((j.keycode, j.modifiers), (38, MASK_SHIFT | MASK_ALT));
    let k = grab(ShortcutAction::SwapClockwise);
    assert_eq!(
        (k.keycode, k.modifiers),
        (39, MASK_SHIFT | MASK_CONTROL | MASK_ALT)
    );
}

#[test]
fn xfce_inventory_chord_collides_with_configured_binding() {
    // `xfconf-query --channel xfce4-keyboard-shortcuts --list --verbose` output:
    // space-padded columns, one property per line.
    let inventory = "\
/commands/custom/<Primary><Alt>t          xfce4-terminal\n\
/commands/custom/<Primary><Alt>t/startup-notify    true\n\
/commands/custom/<Alt>F2                  xfce4-appfinder --collapsed\n\
/xfwm4/default/<Alt>F4                    close_window_key\n";
    let map = keymap_from_entries(&[(28, &[0x74]), (38, &[0x6a]), (41, &[0x66]), (68, &[0xffbf])]);
    let occupied = occupied_from_inventory(inventory);
    assert_eq!(occupied.len(), 2, "{occupied:?}");

    let bindings = vec![
        test_binding("ctrl+alt+t", ShortcutAction::ToggleFloat),
        test_binding("alt+shift+j", ShortcutAction::FocusCounterClockwise),
        test_binding("alt+f2", ShortcutAction::CycleLayoutForward),
    ];
    let plan = plan_keycode_grabs(&bindings, &map, &occupied);

    let terminal = plan
        .collisions
        .iter()
        .find(|collision| collision.binding.action == ShortcutAction::ToggleFloat)
        .expect("ctrl+alt+t collides with the XFCE terminal shortcut");
    assert_eq!(
        terminal.owner,
        BindingOwner::Occupied {
            owner: Some("xfce4-terminal".to_owned())
        }
    );
    assert!(
        plan.collisions
            .iter()
            .any(|collision| collision.binding.action == ShortcutAction::CycleLayoutForward),
        "alt+f2 collides with the XFCE appfinder shortcut"
    );
    // Only the free chord is grabbed; occupied chords are never stolen.
    assert_eq!(plan.grabs.len(), 1, "{:?}", plan.grabs);
    assert_eq!(plan.grabs[0].action, ShortcutAction::FocusCounterClockwise);
}

#[test]
fn keymap_rejects_malformed_keyboard_mapping_replies() {
    assert!(Keymap::new(8, 4, vec![0x61, 0x41]).is_err());
    assert!(Keymap::new(8, 0, vec![]).is_err());
}

/// A binding exactly as the session hands it over: the config's neutral key
/// spelling, not an X keysym name.
fn neutral_binding(key: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: mods("cas"),
        },
        action,
    }
}

#[test]
fn plan_keycode_grabs_accepts_the_neutral_key_vocabulary_of_the_config() {
    // keycode 36 -> Return, 113 -> Left, 114 -> Right, 59 -> comma.
    let map = keymap_from_entries(&[
        (36, &[0xff0d]),
        (59, &[0x2c]),
        (113, &[0xff51]),
        (114, &[0xff53]),
    ]);
    let bindings = vec![
        neutral_binding("enter", ShortcutAction::SwapMain),
        neutral_binding("left", ShortcutAction::ThrowToWorkspacePrevious),
        neutral_binding("right", ShortcutAction::ThrowToWorkspaceNext),
        neutral_binding(",", ShortcutAction::IncreaseMain),
    ];

    let plan = plan_keycode_grabs(&bindings, &map, &[]);
    assert!(plan.unresolved.is_empty(), "{:?}", plan.unresolved);
    assert!(plan.collisions.is_empty(), "{:?}", plan.collisions);
    let keycode = |action| {
        plan.grabs
            .iter()
            .find(|grab| grab.action == action)
            .unwrap_or_else(|| panic!("{action:?} never became a grab"))
            .keycode
    };
    assert_eq!(keycode(ShortcutAction::SwapMain), 36);
    assert_eq!(keycode(ShortcutAction::ThrowToWorkspacePrevious), 113);
    assert_eq!(keycode(ShortcutAction::ThrowToWorkspaceNext), 114);
    assert_eq!(keycode(ShortcutAction::IncreaseMain), 59);
}

#[test]
fn plan_keycode_grabs_judges_collisions_on_the_canonical_key() {
    // `enter` (config) and `Return` (xfconf accelerator) are one key.
    let map = keymap_from_entries(&[(36, &[0xff0d])]);
    let occupied = vec![OccupiedBinding {
        chord: parse_accel("<Primary><Alt><Shift>Return").unwrap(),
        command: "launcher".to_owned(),
    }];
    let plan = plan_keycode_grabs(
        &[neutral_binding("enter", ShortcutAction::SwapMain)],
        &map,
        &occupied,
    );
    assert_eq!(plan.collisions.len(), 1);
    assert!(plan.grabs.is_empty());

    let duplicate = plan_keycode_grabs(
        &[
            neutral_binding("enter", ShortcutAction::SwapMain),
            neutral_binding("Return", ShortcutAction::FocusMain),
        ],
        &map,
        &[],
    );
    assert_eq!(duplicate.collisions.len(), 1);
    assert_eq!(duplicate.collisions[0].owner, BindingOwner::Duplicate);
    assert_eq!(duplicate.grabs.len(), 1);
}

// ---------------------------------------------------------------------------
// 4. Rejection of invalid/empty chords without panicking
// ---------------------------------------------------------------------------

#[test]
fn rejects_empty_and_whitespace_chords_without_panicking() {
    assert_eq!(
        parse_chord(""),
        Err(ChordError::MissingModifier(String::new()))
    );
    assert_eq!(
        parse_chord("   "),
        Err(ChordError::MissingModifier(String::new()))
    );
    assert_eq!(
        parse_chord("\t\r\n"),
        Err(ChordError::MissingModifier(String::new()))
    );
    assert_eq!(
        parse_chord(" \t "),
        Err(ChordError::MissingModifier(String::new()))
    );
}

#[test]
fn rejects_missing_key_in_chords_without_panicking() {
    assert_eq!(
        parse_chord("alt+"),
        Err(ChordError::UnknownKey(String::new()))
    );
    assert_eq!(
        parse_chord("ctrl+shift+"),
        Err(ChordError::UnknownKey(String::new()))
    );
    assert_eq!(
        parse_chord("+space"),
        Err(ChordError::UnknownModifier(String::new()))
    );
    assert_eq!(
        parse_chord("+"),
        Err(ChordError::UnknownModifier(String::new()))
    );
    assert_eq!(
        parse_chord("ctrl++j"),
        Err(ChordError::UnknownModifier(String::new()))
    );
}

#[test]
fn rejects_unknown_modifiers_without_panicking() {
    assert_eq!(
        parse_chord("hyper+j"),
        Err(ChordError::UnknownModifier("hyper".to_owned()))
    );
    assert_eq!(
        parse_chord("fn+space"),
        Err(ChordError::UnknownModifier("fn".to_owned()))
    );
    assert_eq!(
        parse_chord("windows+k"),
        Err(ChordError::UnknownModifier("windows".to_owned()))
    );
    assert_eq!(
        parse_chord("alt+invalid_mod+Return"),
        Err(ChordError::UnknownModifier("invalid_mod".to_owned()))
    );
}

#[test]
fn rejects_duplicate_modifiers_without_panicking() {
    assert_eq!(
        parse_chord("ctrl+ctrl+j"),
        Err(ChordError::DuplicateModifier("control".to_owned()))
    );
    assert_eq!(
        parse_chord("control+ctrl+j"),
        Err(ChordError::DuplicateModifier("control".to_owned()))
    );
    assert_eq!(
        parse_chord("alt+alt+k"),
        Err(ChordError::DuplicateModifier("alt".to_owned()))
    );
    assert_eq!(
        parse_chord("alt+option+k"),
        Err(ChordError::DuplicateModifier("alt".to_owned()))
    );
    assert_eq!(
        parse_chord("mod1+alt+k"),
        Err(ChordError::DuplicateModifier("alt".to_owned()))
    );
    assert_eq!(
        parse_chord("shift+shift+space"),
        Err(ChordError::DuplicateModifier("shift".to_owned()))
    );
    assert_eq!(
        parse_chord("super+super+x"),
        Err(ChordError::DuplicateModifier("super".to_owned()))
    );
    assert_eq!(
        parse_chord("command+super+x"),
        Err(ChordError::DuplicateModifier("super".to_owned()))
    );
    assert_eq!(
        parse_chord("meta+mod4+x"),
        Err(ChordError::DuplicateModifier("super".to_owned()))
    );
}

#[test]
fn rejects_unknown_or_invalid_keys_without_panicking() {
    assert_eq!(
        parse_chord("alt+invalidkey"),
        Err(ChordError::UnknownKey("invalidkey".to_owned()))
    );
    // Function keys out of range 1..=35
    assert_eq!(
        parse_chord("alt+f0"),
        Err(ChordError::UnknownKey("f0".to_owned()))
    );
    assert_eq!(
        parse_chord("alt+f36"),
        Err(ChordError::UnknownKey("f36".to_owned()))
    );
    assert_eq!(
        parse_chord("alt+f999"),
        Err(ChordError::UnknownKey("f999".to_owned()))
    );
    // Modifiers without a key
    assert_eq!(
        parse_chord("ctrl+alt"),
        Err(ChordError::UnknownKey(String::new()))
    );
    assert_eq!(
        parse_chord("shift+control"),
        Err(ChordError::UnknownKey(String::new()))
    );
    // Unsupported multi-byte characters
    assert_eq!(
        parse_chord("alt+ñ"),
        Err(ChordError::UnknownKey("ñ".to_owned()))
    );
}

#[test]
fn rejects_invalid_gtk_accelerators_without_panicking() {
    assert!(parse_accel("").is_err());
    assert!(parse_accel("   ").is_err());
    assert_eq!(
        parse_accel("<Primary"),
        Err(ChordError::UnknownModifier("<Primary".to_owned()))
    );
    assert_eq!(
        parse_accel("<InvalidModifier>t"),
        Err(ChordError::UnknownModifier("invalidmodifier".to_owned()))
    );
    assert_eq!(
        parse_accel("<Primary><Primary>t"),
        Err(ChordError::DuplicateModifier("control".to_owned()))
    );
    assert_eq!(
        parse_accel("<Primary><Alt>"),
        Err(ChordError::UnknownKey(String::new()))
    );
    assert_eq!(
        parse_accel("<Primary>invalidkey"),
        Err(ChordError::UnknownKey("invalidkey".to_owned()))
    );
}

// ---------------------------------------------------------------------------
// 5. Deduplication and quiet tracing for non-comparable XFCE shortcuts
// ---------------------------------------------------------------------------

#[test]
fn occupied_from_inventory_reports_unknown_key_once_via_tracing() {
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct LogCapture(Arc<Mutex<Vec<String>>>);

    impl tracing::Subscriber for LogCapture {
        fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
            metadata.level() <= &tracing::Level::DEBUG
        }

        fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }

        fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}

        fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}

        fn event(&self, event: &tracing::Event<'_>) {
            struct MessageVisitor<'a>(&'a mut String);
            impl tracing::field::Visit for MessageVisitor<'_> {
                fn record_debug(
                    &mut self,
                    _field: &tracing::field::Field,
                    value: &dyn std::fmt::Debug,
                ) {
                    use std::fmt::Write;
                    let _ = write!(self.0, "{value:?} ");
                }
            }
            let mut msg = String::new();
            event.record(&mut MessageVisitor(&mut msg));
            self.0.lock().unwrap().push(msg);
        }

        fn enter(&self, _span: &tracing::span::Id) {}

        fn exit(&self, _span: &tracing::span::Id) {}
    }

    let capture = LogCapture::default();
    let inventory = "\
/commands/custom/<Primary><Alt>KP_8 xfce4-appfinder
/commands/custom/<Shift><Super>KP_8 xfce4-screenshooter
/commands/custom/<Control>KP_8 xfce4-terminal
/commands/custom/<Primary><Alt>t xfce4-terminal
";

    let occupied =
        tracing::subscriber::with_default(capture.clone(), || occupied_from_inventory(inventory));

    assert_eq!(occupied.len(), 1);
    assert_eq!(occupied[0].command, "xfce4-terminal");
    assert_eq!(occupied[0].chord, parse_chord("ctrl+alt+t").unwrap());

    let logged = capture.0.lock().unwrap().clone();
    let kp8_logs: Vec<&String> = logged.iter().filter(|msg| msg.contains("KP_8")).collect();

    assert_eq!(
        kp8_logs.len(),
        1,
        "expected unknown key 'KP_8' to be reported once, got: {kp8_logs:?}"
    );
}

#[test]
fn xfconf_custom_channel_inventory_parses_window_manager_custom_chords() {
    use tessera_backend_x11::xfwm4::keyboard::parse_xfconf_inventory;

    // The window manager reads the customized channel only: the provider
    // clones the defaults into `/xfwm4/custom/` and sets `custom/override`,
    // so `/xfwm4/default/` holds nothing the window manager still owns.
    let inventory = "\
/commands/custom/override                true\n\
/commands/custom/<Primary><Alt>t         xfce4-terminal\n\
/xfwm4/default/<Alt>F4                   close_window_key\n\
/xfwm4/custom/<Super>d                   show_desktop_key\n\
/xfwm4/custom/<Primary><Alt>Delete       lock_screen_key\n\
/xfwm4/custom/<Alt>Tab\tcycle_windows_key\n\
";

    let parsed = parse_xfconf_inventory(inventory);
    assert_eq!(parsed.len(), 4);
    assert!(
        !parsed.iter().any(|item| item.command == "close_window_key"),
        "the shipped default must not be read as an active shortcut"
    );

    let desktop = parsed
        .iter()
        .find(|item| item.command == "show_desktop_key")
        .expect("must find custom desktop shortcut");
    assert_eq!(desktop.chord, "<Super>d");

    let lock = parsed
        .iter()
        .find(|item| item.command == "lock_screen_key")
        .expect("must find custom lock screen shortcut");
    assert_eq!(lock.chord, "<Primary><Alt>Delete");

    let tab = parsed
        .iter()
        .find(|item| item.command == "cycle_windows_key")
        .expect("must find custom tab-separated window manager shortcut");
    assert_eq!(tab.chord, "<Alt>Tab");

    let occupied = occupied_from_inventory(inventory);
    assert_eq!(occupied.len(), 4);
    assert!(
        occupied
            .iter()
            .any(|entry| entry.command == "show_desktop_key"
                && entry.chord == parse_chord("super+d").unwrap())
    );
    assert!(
        occupied
            .iter()
            .any(|entry| entry.command == "lock_screen_key"
                && entry.chord == parse_chord("ctrl+alt+delete").unwrap())
    );
    assert!(
        occupied
            .iter()
            .any(|entry| entry.command == "cycle_windows_key"
                && entry.chord == parse_chord("alt+tab").unwrap())
    );

    // Collides with a configured binding requesting the same chord.
    let map = keymap_from_entries(&[(32, &[0x64])]);
    let plan = plan_keycode_grabs(
        &[test_binding("super+d", ShortcutAction::FocusMain)],
        &map,
        &occupied,
    );
    assert_eq!(plan.collisions.len(), 1);
    assert_eq!(
        plan.collisions[0].owner,
        BindingOwner::Occupied {
            owner: Some("show_desktop_key".to_owned())
        }
    );
    assert!(plan.grabs.is_empty());
}

#[test]
fn occupied_chord_stolen_violates_semantic_contract() {
    struct StealingFacet;
    impl tessera_backend::GlobalHotkeyRegister for StealingFacet {
        fn poll_reregister_keymap(
            &self,
        ) -> Result<
            Option<tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome>>,
            tessera_backend::BackendError,
        > {
            Ok(None)
        }
        fn conflict_detection(&self) -> tessera_backend::facets::ConflictDetection {
            tessera_backend::facets::ConflictDetection::RegistrationOnly
        }

        fn register(
            &self,
            _bindings: &[tessera_backend::KeyBinding],
        ) -> Result<
            tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome>,
            tessera_backend::BackendError,
        > {
            // Steals the chord by reporting no collision.
            Ok(tessera_backend::OperationResult::Applied {
                observed: tessera_backend::HotkeyRegisterOutcome::Executed {
                    collisions: Vec::new(),
                },
                at: std::time::Instant::now(),
            })
        }
    }
    impl tessera_backend::GlobalHotkeyUnregister for StealingFacet {
        fn unregister(
            &self,
        ) -> Result<
            tessera_backend::OperationResult<tessera_backend::HotkeyUnregisterOutcome>,
            tessera_backend::BackendError,
        > {
            Ok(tessera_backend::OperationResult::Applied {
                observed: tessera_backend::HotkeyUnregisterOutcome::Executed,
                at: std::time::Instant::now(),
            })
        }
    }

    let fixture = tessera_backend_test_support::contract::ContractFixture {
        window: tessera_backend::WindowId::new(1),
        gone_window: tessera_backend::WindowId::new(2),
        unknown_workspace: tessera_core::WorkspaceId::new(999),
        unknown_output: tessera_backend::OutputId::new(u64::MAX),
        occupied_chord: tessera_backend_test_support::contract::chord("t", true, true),
        refused_window: None,
        pick_timeout: None,
        native: tessera_backend_test_support::contract::NativeFacts::UNREAD,
    };

    let violations = tessera_backend_test_support::contract::shortcut_violations(
        &tessera_backend::operation::SystemClock,
        &StealingFacet,
        &StealingFacet,
        &fixture,
    );
    assert!(
        violations
            .iter()
            .any(|violation| violation.starts_with("shortcut.occupied-chord-stolen")),
        "contract must reject stolen chords: {violations:?}"
    );
}
