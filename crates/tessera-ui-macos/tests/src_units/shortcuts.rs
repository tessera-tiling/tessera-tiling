// SPDX-License-Identifier: GPL-3.0-or-later
//! The key grammar of the Shortcuts recorder through the public API: a key press becomes a
//! combination in GTK syntax, and the main menu's key equivalents are reserved.

use tessera_ui::preferences::chord::ChordMods;
use tessera_ui::preferences::parse_shortcut;
use tessera_ui::toolkit::recorder::{CaptureTransition, RawKeyStroke, ShortcutCaptureMachine};
use tessera_ui_macos::preferences::pages::shortcuts::{KEYS, app_menu_chord, chord_key};

const SPACE: u16 = 49;
const F5: u16 = 96;
const ONE: u16 = 18;
const J: u16 = 38;
const ESCAPE: u16 = 53;
const TAB: u16 = 48;
const LEFT: u16 = 123;

fn record(mods: ChordMods, code: u16, typed: Option<char>) -> CaptureTransition {
    let mut machine = ShortcutCaptureMachine::new();
    machine.begin();
    machine.handle_key_stroke(RawKeyStroke {
        key: chord_key(code, typed),
        mods,
        pressed: true,
    })
}

/// A press the recorder lets go on: no combination comes out of it.
fn no_chord(transition: CaptureTransition) -> bool {
    matches!(
        transition,
        CaptureTransition::Ignored
            | CaptureTransition::PreviewModifiers(_)
            | CaptureTransition::RejectedNeedsModifier
    )
}

const fn mods(control: bool, alt: bool, shift: bool, super_key: bool) -> ChordMods {
    ChordMods {
        control,
        alt,
        shift,
        super_key,
    }
}

#[test]
fn a_chord_is_written_in_gtk_syntax_with_the_canonical_modifier_order() {
    assert_eq!(
        record(mods(false, true, true, false), SPACE, None),
        CaptureTransition::Committed("<Alt><Shift>space".into())
    );
    assert_eq!(
        record(mods(true, false, false, true), J, Some('J')),
        CaptureTransition::Committed("<Control><Super>j".into())
    );
    assert_eq!(
        record(mods(false, false, false, true), ONE, Some('!')),
        CaptureTransition::Committed("<Super>1".into())
    );
    assert_eq!(
        record(mods(false, false, true, false), F5, None),
        CaptureTransition::Committed("<Shift>F5".into())
    );
}

#[test]
fn escape_is_reported_tab_leaves_and_a_bare_key_is_not_a_combination() {
    assert_eq!(
        record(ChordMods::default(), ESCAPE, None),
        CaptureTransition::Cancelled
    );
    assert_eq!(
        record(ChordMods::default(), TAB, None),
        CaptureTransition::Left
    );
    assert_eq!(
        record(mods(false, false, true, false), TAB, None),
        CaptureTransition::Left
    );
    assert!(no_chord(record(ChordMods::default(), SPACE, None)));
    assert!(no_chord(record(ChordMods::default(), J, Some('j'))));
    assert_eq!(
        record(mods(false, true, false, false), ESCAPE, None),
        CaptureTransition::Committed("<Alt>Escape".into())
    );
}

#[test]
fn shift_alone_does_not_make_a_chord_over_a_key_that_types_or_edits() {
    for code in [SPACE, ONE, LEFT, J] {
        assert!(
            no_chord(record(mods(false, false, true, false), code, Some('j'))),
            "{code}"
        );
    }
}

#[test]
fn a_key_without_a_name_is_ignored() {
    assert!(no_chord(record(
        mods(false, false, false, true),
        200,
        Some('é')
    )));
}

#[test]
fn every_table_key_is_recorded_as_the_core_grammar_says() {
    use tessera_ui::preferences::chord::{ChordKey, RecordedChord, record_chord};
    for (code, name) in KEYS {
        let key = ChordKey::from_name(name).unwrap_or_else(|| panic!("{name} has no key"));
        for held in 0..16_u8 {
            let (control, alt, shift, command) =
                (held & 1 != 0, held & 2 != 0, held & 4 != 0, held & 8 != 0);
            let core = ChordMods {
                control,
                alt,
                shift,
                super_key: command,
            };
            let transition = record(core, *code, None);
            if key == ChordKey::Named(tessera_ui::preferences::chord::NamedKey::BackSpace)
                && core == ChordMods::default()
            {
                assert_eq!(transition, CaptureTransition::Cleared);
                continue;
            }
            match record_chord(core, key) {
                RecordedChord::Cancel => assert_eq!(transition, CaptureTransition::Cancelled),
                RecordedChord::Leave => assert_eq!(transition, CaptureTransition::Left),
                RecordedChord::Chord(accel) => {
                    assert_eq!(transition, CaptureTransition::Committed(accel))
                }
                RecordedChord::NeedsModifier => {
                    assert_eq!(transition, CaptureTransition::RejectedNeedsModifier)
                }
                RecordedChord::Ignore => assert!(no_chord(transition)),
            }
        }
    }
    assert_eq!(
        record(mods(false, false, false, true), 41, None),
        CaptureTransition::Committed("<Super>semicolon".into())
    );
}

#[test]
fn every_recorded_chord_is_one_the_shared_validator_accepts() {
    for (m, code, typed) in [
        (mods(false, true, true, false), SPACE, None),
        (mods(true, true, true, true), J, Some('j')),
        (mods(false, false, false, true), ONE, None),
    ] {
        let CaptureTransition::Committed(accelerator) = record(m, code, typed) else {
            panic!("{code} should record");
        };
        assert!(
            parse_shortcut(
                &accelerator,
                tessera_core::actions::chord::PrimaryModifier::Command
            )
            .is_ok(),
            "{accelerator} is refused by the validator"
        );
    }
}

#[test]
fn an_app_menu_combination_is_reserved() {
    // Every app's menu answers these: a global hotkey would take them from all apps.
    for chord in [
        "<Super>q",
        "<Super>w",
        "<Super>h",
        "<Super>m",
        "<Super>comma",
    ] {
        assert!(app_menu_chord(chord), "{chord}");
    }
    // With another modifier it is no longer the menu's.
    assert!(!app_menu_chord("<Control><Super>q"));
    assert!(!app_menu_chord("<Super>j"));
    assert!(!app_menu_chord(""));
}

#[test]
fn every_key_of_the_main_menu_is_reserved() {
    let keys = tessera_ui::tray::app_menu::AppMenuModel::MENU
        .iter()
        .flat_map(|submenu| submenu.entries)
        .filter_map(|entry| match entry {
            tessera_ui::tray::app_menu::AppMenuEntry::Item(spec) if !spec.key.is_empty() => {
                Some(spec)
            }
            _ => None,
        });
    for spec in keys {
        let key = if spec.key == "," { "comma" } else { spec.key };
        let chord = format!(
            "{}{}<Super>{key}",
            if spec.option { "<Alt>" } else { "" },
            if spec.shift { "<Shift>" } else { "" },
        );
        assert!(app_menu_chord(&chord), "{chord}");
    }
}
