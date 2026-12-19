// SPDX-License-Identifier: GPL-3.0-or-later
//! The default bindings: every default chord comes from the core table, the
//! layout selection family keeps its upstream shortcuts, and the shipped
//! upstream document reads as the effective defaults.

use std::collections::BTreeMap;

use crate::support::load_text as load;

use tessera_config::{AppConfig, Bindings, CommandBinding, load_config, save_config};

/// The chord a configured binding spells, or `None` when the command is
/// explicitly disabled.
fn configured_chord(binding: Option<&CommandBinding>) -> Option<String> {
    match binding {
        Some(CommandBinding::Key(key)) => Some(format!("{}+{}", key.modifier, key.key)),
        Some(CommandBinding::Disabled) => None,
        None => None,
    }
}

/// The default chords of the configuration are the core's default chords.
///
/// The configuration never spells a chord of its own: it reads the one table
/// in `tessera-core::actions`. This test proves that in both directions:
///
/// - every chord the core declares is configured with exactly that chord, and
/// - every chord the configuration binds is a chord the core declares for
///   that same id.
///
/// The second direction is the one that makes a second table impossible: a
/// chord the core does not know is a chord the configuration invented, and the
/// test fails on it.
#[test]
fn default_chords_come_from_the_core_table_and_from_nowhere_else() {
    let bindings = Bindings::default();

    for entry in tessera_core::actions::default_chords() {
        let configured = configured_chord(bindings.commands.get(entry.id));
        assert_eq!(
            configured.as_deref(),
            Some(entry.chord),
            "`{}` must keep the chord the core declares",
            entry.id
        );
    }

    // Every chord the configuration binds must be one the core declares for
    // the same id. The numbered families are the only exception: the core
    // builds their ids from a prefix and an index, so they carry no chord of
    // their own.
    let core_chords: BTreeMap<&str, &str> = tessera_core::actions::default_chords()
        .iter()
        .map(|entry| (entry.id, entry.chord))
        .collect();
    for (id, binding) in &bindings.commands {
        let Some(chord) = configured_chord(Some(binding)) else {
            continue;
        };
        let Some(expected) = core_chords.get(id.as_str()) else {
            assert!(
                tessera_core::actions::parse_indexed(id).is_some(),
                "`{id}` binds `{chord}` but the core declares no chord for it"
            );
            continue;
        };
        assert_eq!(
            &chord, expected,
            "`{id}` must bind the chord the core declares"
        );
    }
}

/// The layout selection family keeps its four upstream shortcuts.
///
/// The core owns the family (`select-<layout-key>-layout`) and the chords it
/// ships; the configuration must bind all four with exactly those chords, so
/// deriving the defaults from the core cannot lose them.
#[test]
fn the_layout_selection_family_keeps_its_four_upstream_shortcuts() {
    let bindings = Bindings::default();
    let definitions = tessera_core::actions::layout_selection_definitions();
    assert_eq!(
        definitions.len(),
        4,
        "the family ships the four upstream layout shortcuts"
    );

    for definition in definitions {
        let configured = configured_chord(bindings.commands.get(definition.id));
        assert_eq!(
            configured.as_deref(),
            Some(definition.default_chord),
            "`{}` must keep the chord the core declares",
            definition.id
        );
        assert_eq!(
            tessera_core::actions::layout_selection_layout(definition.id),
            Some(definition.layout),
            "`{}` must name the layout the core declares",
            definition.id
        );
    }

    // The four ids are the upstream spellings.
    for (layout, id) in [
        (tessera_core::layout::LayoutId::Tall, "select-tall-layout"),
        (tessera_core::layout::LayoutId::Wide, "select-wide-layout"),
        (
            tessera_core::layout::LayoutId::Maximized,
            "select-maximized-layout",
        ),
        (
            tessera_core::layout::LayoutId::Column,
            "select-column-layout",
        ),
    ] {
        assert_eq!(
            tessera_core::actions::layout_selection_layout(id),
            Some(layout),
            "`{id}` must name its layout"
        );
        assert!(
            bindings.commands.contains_key(id),
            "`{id}` must stay configurable"
        );
    }
}

#[test]
fn upstream_v0243_document_matches_effective_defaults_and_round_trips() {
    // Unmodified shipped default document.
    let text = include_str!("../fixtures/default-bindings.txt");
    let config = load(text).unwrap();
    let defaults = AppConfig::default();
    assert_eq!(
        config.preferences().unwrap(),
        defaults.preferences().unwrap()
    );
    assert_eq!(config.bindings().unwrap(), defaults.bindings().unwrap());
    let mut original_fields = config.clone();
    original_fields.extra.clear();
    assert_eq!(original_fields, defaults);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(config, reloaded);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].field.as_deref(), Some("use-canary-build"));
}
