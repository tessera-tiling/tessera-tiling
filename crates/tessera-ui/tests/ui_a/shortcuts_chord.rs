// SPDX-License-Identifier: GPL-3.0-or-later
//! The chord grammar of the shortcut recorder, once for every provider: what a key press
//! means while recording, and the accelerator text the preferences store.

use tessera_ui::preferences::chord::{
    ChordKey, ChordMods, RecordedChord, accelerator_of, parse_accelerator, record_chord,
};

const SPACE: ChordKey = ChordKey::Named(tessera_ui::preferences::chord::NamedKey::Space);
const TAB: ChordKey = ChordKey::Named(tessera_ui::preferences::chord::NamedKey::Tab);
const ESCAPE: ChordKey = ChordKey::Named(tessera_ui::preferences::chord::NamedKey::Escape);
const RETURN: ChordKey = ChordKey::Named(tessera_ui::preferences::chord::NamedKey::Return);
const LEFT: ChordKey = ChordKey::Named(tessera_ui::preferences::chord::NamedKey::Left);

fn key(c: char) -> ChordKey {
    ChordKey::Char(c)
}

fn mods(control: bool, alt: bool, shift: bool, super_key: bool) -> ChordMods {
    ChordMods {
        control,
        alt,
        shift,
        super_key,
    }
}

/// The combination a recording ends on: the accelerator text of `mods` over `key`.
fn chord(mods: ChordMods, key: ChordKey) -> RecordedChord {
    record_chord(mods, key)
}

#[test]
fn the_recorder_names_every_punctuation_key_the_core_table_knows() {
    for character in [',', '.', '-', '=', '[', ']', ';', '\'', '/', '\\', '`'] {
        let key = ChordKey::from_char(character).expect("punctuation key");
        let name = key.name().expect("named punctuation key");
        assert_eq!(ChordKey::from_name(&name), Some(key), "{character:?}");
    }
}

#[test]
fn tab_leaves_and_escape_alone_cancels() {
    assert_eq!(
        chord(mods(false, false, false, false), TAB),
        RecordedChord::Leave
    );
    assert_eq!(
        chord(mods(true, false, false, false), TAB),
        RecordedChord::Leave,
        "Tab with a modifier still leaves"
    );
    assert_eq!(
        chord(mods(false, false, false, false), ESCAPE),
        RecordedChord::Cancel
    );
    assert_eq!(
        chord(mods(false, false, true, false), ESCAPE),
        RecordedChord::NeedsModifier,
        "Escape with Shift moves nothing in a field: it needs a modifier"
    );
    assert!(matches!(
        chord(mods(true, false, false, false), ESCAPE),
        RecordedChord::Chord(_)
    ));
}

#[test]
fn a_key_with_no_modifier_needs_one() {
    assert_eq!(
        chord(mods(false, false, false, false), key('a')),
        RecordedChord::NeedsModifier
    );
    assert_eq!(
        chord(mods(false, false, true, false), key('a')),
        RecordedChord::NeedsModifier,
        "Shift alone over a key that writes text is not a shortcut"
    );
    assert_eq!(
        chord(mods(false, false, true, false), SPACE),
        RecordedChord::NeedsModifier
    );
    assert_eq!(
        chord(mods(false, false, true, false), RETURN),
        RecordedChord::NeedsModifier,
        "Return belongs to the field"
    );
    assert_eq!(
        chord(mods(false, false, true, false), LEFT),
        RecordedChord::NeedsModifier,
        "arrow keys belong to the field"
    );
    assert!(matches!(
        chord(mods(false, false, true, false), ChordKey::Function(5)),
        RecordedChord::Chord(_)
    ));
}

#[test]
fn a_key_with_a_command_modifier_is_a_combination() {
    for mods in [
        mods(true, false, false, false),
        mods(true, true, false, false),
        mods(false, false, false, true),
        mods(true, true, true, true),
    ] {
        assert!(matches!(chord(mods, key('k')), RecordedChord::Chord(_)));
    }
}

#[test]
fn a_key_nobody_names_is_never_heard() {
    assert_eq!(
        chord(mods(true, false, false, false), ChordKey::Other),
        RecordedChord::Ignore
    );
    assert_eq!(
        chord(mods(true, false, false, false), ChordKey::Function(36)),
        RecordedChord::Ignore,
        "F36 is past the keys the grammar names"
    );
}

#[test]
fn every_recorded_chord_is_an_accelerator_the_preferences_accept() {
    for (mods, key) in [
        (mods(true, false, false, false), key('a')),
        (mods(false, true, true, false), ChordKey::Function(9)),
        (mods(false, false, true, false), ChordKey::Function(5)),
        (mods(true, false, false, false), key(',')),
        (mods(false, false, false, true), ChordKey::Char('[')),
    ] {
        let RecordedChord::Chord(accelerator) = chord(mods, key) else {
            panic!("{key:?} with {mods:?} records");
        };
        let (parsed_mods, parsed_key) = parse_accelerator(&accelerator).expect("a combination");
        assert_eq!(
            accelerator_of(parsed_mods, parsed_key).as_deref(),
            Some(accelerator.as_str())
        );
    }
}

#[test]
fn an_accelerator_the_grammar_refuses_is_none() {
    for bad in ["", "<Unknown>a", "<Control>", "F0", "F36", "A", "Page"] {
        assert_eq!(parse_accelerator(bad), None, "{bad:?} is not a combination");
    }
    assert_eq!(
        parse_accelerator("<Control><Super>"),
        None,
        "modifiers alone are not a combination"
    );
}

#[test]
fn a_combination_reads_as_the_keys_the_reader_presses_in_the_catalog_language() {
    use tessera_i18n::Localizer;
    let RecordedChord::Chord(accelerator) = chord(mods(false, true, false, false), SPACE) else {
        panic!("Alt+Space records as a combination");
    };
    let english = Localizer::with_locale("en");
    assert!(tessera_ui::combination_label(&accelerator, &english).is_some());

    let portuguese = Localizer::with_locale("pt-BR");
    assert!(tessera_ui::combination_label(&accelerator, &portuguese).is_some());
    assert_eq!(tessera_ui::combination_label("<Weird>x", &english), None);
}
