// SPDX-License-Identifier: GPL-3.0-or-later
//! Core side: every semantic name resolves, at run time, to a value of its own.
//! No test reads a table's source: the provider libraries run the probe (`tests/probe.rs`).

use std::collections::HashSet;

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::DrawnText;
use tessera_ui_test_support::test_support::{ProbeTable, all_names, resolve_names};

#[test]
fn the_names_are_not_empty_and_unique() {
    let names = all_names();
    let unique: HashSet<_> = names.iter().collect();
    assert!(names.len() > 40);
    assert_eq!(unique.len(), names.len());
}

#[test]
fn every_name_of_the_table_trait_resolves_to_a_value_of_its_own() {
    let resolved = resolve_names(&ProbeTable);
    let table_names = all_names()
        .into_iter()
        .filter(|(enum_name, _)| *enum_name != "Color")
        .count();
    assert_eq!(resolved.len(), table_names);
    let values: HashSet<_> = resolved.iter().map(|(_, value)| value).collect();
    assert_eq!(values.len(), resolved.len(), "two names share a value");
}

#[test]
fn every_drawn_text_resolves_through_the_probe_to_values_of_its_own() {
    let mut seen = HashSet::new();
    for style in DrawnText::ALL {
        let default = DrawnValues::DEFAULT.text(*style);
        let probe = tessera_ui_test_support::test_support::DRAWN_PROBE.text(*style);
        assert_ne!(default, probe, "{style:?} ignores the probe");
        assert!(
            seen.insert(format!("{probe:?}")),
            "{style:?} repeats another style's probe value"
        );
    }
}
