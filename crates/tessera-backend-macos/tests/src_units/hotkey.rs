// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::facets::{KeyChord, Modifiers, UnresolvedReason};
use tessera_backend_macos::hotkeys::*;

#[test]
fn every_chord_refusal_names_its_unresolved_reason() {
    assert_eq!(
        [
            ChordRefusal::UnknownKey,
            ChordRefusal::UnmodifiedTextKey,
            ChordRefusal::AbsentFromLayout,
        ]
        .map(UnresolvedReason::from),
        [
            UnresolvedReason::KeysymUnmapped,
            UnresolvedReason::UnmodifiedTextKey,
            UnresolvedReason::KeyNotInLayout,
        ]
    );
}

fn chord(key: &str, modifiers: Modifiers) -> KeyChord {
    KeyChord {
        key: key.to_owned(),
        modifiers,
    }
}

const ALL: Modifiers = Modifiers {
    control: true,
    alt: true,
    shift: true,
    super_key: true,
};

#[test]
fn modifiers_map_to_carbon_bits() {
    assert_eq!(carbon_modifiers(Modifiers::NONE), 0);
    assert_eq!(carbon_modifiers(ALL), 0x100 | 0x200 | 0x800 | 0x1000);
    let alt_shift = Modifiers {
        alt: true,
        shift: true,
        ..Modifiers::NONE
    };
    assert_eq!(carbon_modifiers(alt_shift), 0x800 | 0x200);
}

#[test]
fn no_two_canonical_keys_share_a_code() {
    let named = [
        "equal",
        "minus",
        "bracketright",
        "bracketleft",
        "apostrophe",
        "semicolon",
        "backslash",
        "comma",
        "slash",
        "period",
        "grave",
        "space",
        "return",
        "tab",
        "backspace",
        "escape",
        "delete",
        "insert",
        "home",
        "end",
        "page_up",
        "page_down",
        "left",
        "right",
        "down",
        "up",
    ];
    let names: Vec<String> = ('a'..='z')
        .chain('0'..='9')
        .map(String::from)
        .chain(named.map(String::from))
        .chain((1..=20).map(|n| format!("f{n}")))
        .collect();
    let mut seen = std::collections::HashMap::new();
    for name in &names {
        let code = key_for_name(name)
            .unwrap_or_else(|| panic!("{name} unmapped"))
            .code;
        if let Some(prev) = seen.insert(code, name) {
            panic!("{prev} and {name} share code {code:#x}");
        }
    }
    assert_eq!(seen.len(), names.len());
}

#[test]
fn a_chord_resolves_or_is_refused_with_a_reason() {
    let ctrl_alt = Modifiers {
        control: true,
        alt: true,
        ..Modifiers::NONE
    };
    assert_eq!(
        carbon_chord(&chord("j", ctrl_alt), None),
        Ok((0x26, 0x1800))
    );
    assert_eq!(
        carbon_chord(&chord("zzz", ctrl_alt), None),
        Err(ChordRefusal::UnknownKey)
    );
    assert_eq!(
        carbon_chord(&chord("j", Modifiers::NONE), None),
        Err(ChordRefusal::UnmodifiedTextKey)
    );
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    assert_eq!(
        carbon_chord(&chord("j", shift), None),
        Err(ChordRefusal::UnmodifiedTextKey)
    );
    // A non-text key is a safe bare grab.
    assert_eq!(
        carbon_chord(&chord("f5", Modifiers::NONE), None),
        Ok((0x60, 0))
    );
}

/// A Dvorak-like layout: `j` is typed by the ANSI `c` key (0x08), `,` by ANSI `w` (0x0D);
/// Dvorak has no `q` on the key it has on ANSI.
fn dvorak() -> KeyboardLayout {
    KeyboardLayout::from_translations(|code, shift| match (code, shift) {
        (0x08, false) => Some('j'),
        (0x08, true) => Some('J'),
        (0x0D, false) => Some(','),
        (0x24, false) => Some('\r'),
        (0x31, false) => Some(' '),
        _ => None,
    })
}

#[test]
fn a_text_key_follows_the_active_layout_and_control_keys_do_not() {
    let ctrl_alt = Modifiers {
        control: true,
        alt: true,
        ..Modifiers::NONE
    };
    let layout = dvorak();
    assert_eq!(
        carbon_chord(&chord("j", ctrl_alt), Some(&layout)),
        Ok((0x08, 0x1800))
    );
    assert_eq!(
        carbon_chord(&chord("J", ctrl_alt), Some(&layout)),
        Ok((0x08, 0x1800))
    );
    assert_eq!(
        carbon_chord(&chord("comma", ctrl_alt), Some(&layout)),
        Ok((0x0D, 0x1800))
    );
    // Return, arrows, F-keys and Space sit at one code on every layout.
    for (key, code) in [
        ("enter", 0x24),
        ("left", 0x7B),
        ("f5", 0x60),
        ("space", 0x31),
    ] {
        assert_eq!(
            carbon_chord(&chord(key, ctrl_alt), Some(&layout)),
            Ok((code, 0x1800)),
            "{key}"
        );
    }
}

#[test]
fn a_character_the_layout_does_not_type_is_refused_not_guessed() {
    let ctrl_alt = Modifiers {
        control: true,
        alt: true,
        ..Modifiers::NONE
    };
    assert_eq!(
        carbon_chord(&chord("k", ctrl_alt), Some(&dvorak())),
        Err(ChordRefusal::AbsentFromLayout)
    );
}

#[test]
fn a_shifted_layer_key_resolves_only_when_the_chord_holds_shift() {
    // AZERTY: the key at ANSI `1` types `&` plain and `1` with Shift.
    let azerty = KeyboardLayout::from_translations(|code, shift| match (code, shift) {
        (0x12, false) => Some('&'),
        (0x12, true) => Some('1'),
        _ => None,
    });
    let ctrl_alt = Modifiers {
        control: true,
        alt: true,
        ..Modifiers::NONE
    };
    let ctrl_alt_shift = Modifiers {
        shift: true,
        ..ctrl_alt
    };
    assert_eq!(
        carbon_chord(&chord("1", ctrl_alt), Some(&azerty)),
        Err(ChordRefusal::AbsentFromLayout)
    );
    assert_eq!(
        carbon_chord(&chord("1", ctrl_alt_shift), Some(&azerty)),
        Ok((0x12, 0x1A00))
    );
}

#[test]
fn the_lowest_code_wins_when_two_keys_type_the_same_character() {
    let layout = KeyboardLayout::from_translations(|code, shift| {
        (!shift && (code == 0x05 || code == 0x2B)).then_some('x')
    });
    assert_eq!(layout.key_code('x', false), Some(0x05));
}

#[test]
fn system_hotkeys_match_on_the_four_modifier_bits_only() {
    // Spotlight is command + Space; arrows carry the extra 0x20000 flag.
    let system = [
        SystemHotkey::new(0x31, 0x100),
        SystemHotkey::new(0x7B, 0x21200),
    ];
    assert!(is_reserved(&system, 0x31, 0x100));
    assert!(is_reserved(&system, 0x7B, 0x1200));
    assert!(!is_reserved(&system, 0x31, 0x900));
    assert!(!is_reserved(&system, 0x7B, 0x1A00));
}
