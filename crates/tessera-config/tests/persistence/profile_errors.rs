// SPDX-License-Identifier: GPL-3.0-or-later
//! Each fault of a profile says the field, the value and the limit, so that a person can correct it.

use tessera_config::ConfigDiagnostic;
use tessera_i18n::{Localizer, shipped_locales};

use crate::support::TempConfig;

const WHEN: &str = "when: { outputs: { count-at-least: 1 } }";
const SET: &str = "set: { window-margin-size: 4 }";

/// One profile for each fault, with what the page says of it in English.
fn faults() -> Vec<(String, &'static str)> {
    let with = |fields: &str| format!("{{ name: desk, {fields} }}");
    let when = |when: &str| with(&format!("when: {when}, {SET}"));
    let set = |set: &str| with(&format!("{WHEN}, set: {set}"));
    let time = |time: &str| when(&format!("{{ time: {time} }}"));
    vec![
        (format!("{{ {WHEN}, {SET} }}"), "The profile has no name."),
        (
            format!("{{ name: 2024, {WHEN}, {SET} }}"),
            "Tessera cannot read the value of name.",
        ),
        (
            when("{ outputs: { connected-all: DP-1 } }"),
            "Tessera cannot read the value of connected-all.",
        ),
        (
            when("{ network: { ssid: 5 } }"),
            "Tessera cannot read the value of ssid.",
        ),
        (
            time("{ days: [mon], to: \"18:00\" }"),
            "The time has no from.",
        ),
        (
            format!("{{ name: {}, {WHEN}, {SET} }}", "x".repeat(65)),
            "name can have at most 64 characters.",
        ),
        (
            format!("{{ name: Desk, {WHEN}, {SET} }}"),
            "name can have only a to z, 0 to 9 and “-”, not “D”.",
        ),
        (
            with(&format!("priority: 140, {WHEN}, {SET}")),
            "priority must be between 0 and 100, not 140.",
        ),
        (
            with(&format!("priority: 1000, {WHEN}, {SET}")),
            "priority must be between 0 and 100, not 1000.",
        ),
        (
            with(&format!("priority: high, {WHEN}, {SET}")),
            "priority must be a whole number from 0 up, not high.",
        ),
        (
            with(&format!("priority: -5, {WHEN}, {SET}")),
            "priority must be a whole number from 0 up, not -5.",
        ),
        (with(SET), "The profile has no condition in “when”."),
        (
            when("{ outputs: { connected-all: [] } }"),
            "connected-all is empty. It needs at least one entry.",
        ),
        (
            when("{ outputs: { connected-any: [] } }"),
            "connected-any is empty. It needs at least one entry.",
        ),
        (
            when("{ outputs: { count-at-least: two } }"),
            "count-at-least must be a whole number from 0 up, not two.",
        ),
        (
            time("{ from: \"18:00\", to: \"19:00\" }"),
            "days is empty. It needs at least one entry.",
        ),
        (
            time("{ days: [monday], from: \"18:00\", to: \"19:00\" }"),
            "days can have only mon, tue, wed, thu, fri, sat and sun, not monday.",
        ),
        (
            time("{ days: [mon], from: \"25:00\", to: \"19:00\" }"),
            "from must be a time between 00:00 and 23:59, not 25:00.",
        ),
        (
            time("{ days: [mon], from: \"18:00\" }"),
            "The time has no to.",
        ),
        (
            time("{ days: [mon], from: \"18:00\", to: \"18:00\" }"),
            "from and to must be different times.",
        ),
        (
            when("{ focused-app: { field: title, pattern: zoom } }"),
            "Tessera cannot read the value of focused-app.",
        ),
        (
            when("{ weather: rain }"),
            "Tessera does not know the field weather.",
        ),
        (
            set("{ window-margin-size: wide }"),
            "window-margin-size must be a whole number from 0 up, not wide.",
        ),
        (
            set("{ window-max-count: 4294967296 }"),
            "window-max-count must be between 0 and 4294967295, not 4294967296.",
        ),
        (
            set("{ layouts: [] }"),
            "layouts is empty. It needs at least one entry.",
        ),
        (
            set("{ window-margins: 3 }"),
            "Tessera cannot read the value of window-margins.",
        ),
        (
            set("{ rules-enabled: [mail], rules-disabled: [mail] }"),
            "The rule mail is in both rules-enabled and rules-disabled.",
        ),
        (
            set("{ theme: dark }"),
            "Profile desk sets theme, which a profile cannot change, so the profile was not used.",
        ),
    ]
}

fn only_fault(entry: &str) -> ConfigDiagnostic {
    let (_, mut found) = TempConfig::with(&format!("profiles:\n  - {entry}\n")).load();
    assert_eq!(found.len(), 1, "{entry}: {found:?}");
    found.remove(0)
}

#[test]
fn each_fault_says_its_field_its_value_and_the_limit() {
    let english = Localizer::with_locale("en");
    for (entry, expected) in faults() {
        assert_eq!(only_fault(&entry).text(&english), expected, "{entry}");
    }
}

#[test]
fn the_second_profile_of_a_name_says_that_the_name_is_taken() {
    let entry = format!("  - {{ name: desk, {WHEN}, {SET} }}\n");
    let (_, found) = TempConfig::with(&format!("profiles:\n{entry}{entry}")).load();
    let said: Vec<_> = found
        .iter()
        .map(|fault| fault.text(&Localizer::with_locale("en")))
        .collect();
    assert_eq!(said, ["Another profile before this one has the same name."]);
}

#[test]
fn each_fault_is_worded_in_every_language() {
    for (entry, english) in faults() {
        let fault = only_fault(&entry);
        for locale in shipped_locales() {
            let text = fault.text(&Localizer::with_locale(locale));
            assert!(
                !text.contains(&fault.code) && !text.contains('$'),
                "{locale}: {text}"
            );
            assert_eq!(text == english, locale == "en", "{locale}: {text}");
        }
    }
}

/// A value of the file can hold the name of a person or a network.
#[test]
fn a_log_line_of_a_fault_leaves_the_value_out() {
    let english = Localizer::with_locale("en");
    for entry in [
        format!("{{ name: desk, {WHEN}, set: {{ window-margin-size: secret }} }}"),
        format!("{{ name: desk, priority: secret, {WHEN}, {SET} }}"),
        format!(
            "{{ name: desk, when: {{ time: {{ days: [secret], from: \"18:00\", to: \"19:00\" }} }}, {SET} }}"
        ),
        format!(
            "{{ name: desk, when: {{ time: {{ days: [mon], from: secret, to: \"19:00\" }} }}, {SET} }}"
        ),
    ] {
        let fault = only_fault(&entry);
        assert!(fault.text(&english).contains("secret"), "{entry}");
        let logged = fault.for_log();
        assert!(!logged.text(&english).contains("secret"), "{logged:?}");
        assert!(!logged.detail.contains("secret"), "{logged:?}");
    }
}
