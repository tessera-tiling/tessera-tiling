// SPDX-License-Identifier: GPL-3.0-or-later
//! How a hand-written configuration spells its scalars.
//!
//! A user edits `tessera.yml` by hand, so numbers and booleans arrive in every spelling YAML
//! allows. These cases hold what the YAML parser accepts today, so a parser upgrade that
//! tightens or loosens a spelling fails here instead of in a user's configuration.

use crate::support::load_text;

#[test]
fn an_integer_setting_reads_these_spellings() {
    for (spelling, expected) in [
        ("8", 8),
        ("!!int \"8\"", 8),
        ("8.0", 8),
        ("0x10", 16),
        ("0X10", 16),
        ("1_0", 10),
        ("+8", 8),
    ] {
        let config = load_text(&format!("window-margin-size: {spelling}\n"))
            .unwrap_or_else(|error| panic!("{spelling}: {error}"));

        assert_eq!(config.window_margin_size, expected, "{spelling}");
    }
}

#[test]
fn a_quoted_number_is_text_and_an_integer_setting_refuses_it() {
    for spelling in ["\"8\"", "'8'"] {
        let result = load_text(&format!("window-margin-size: {spelling}\n"));

        assert!(result.is_err(), "{spelling} loaded as {result:?}");
    }
}

#[test]
fn a_boolean_setting_reads_the_yaml_1_1_words() {
    for word in ["true", "True", "yes", "on", "off"] {
        let result = load_text(&format!("mouse-follows-focus: {word}\n"));

        assert!(result.is_ok(), "{word}: {result:?}");
    }
}

#[test]
fn a_text_or_null_value_is_refused_for_a_typed_setting() {
    for yaml in [
        "mouse-follows-focus: \"true\"\n",
        "window-resize-step: \"5.0\"\n",
        "window-margins: ~\n",
    ] {
        assert!(load_text(yaml).is_err(), "{yaml}");
    }
}

#[test]
fn collections_and_tagged_text_still_load() {
    for yaml in [
        "layouts: [tall, wide]\n",
        "layouts: !!seq [tall]\n",
        "language: !!str ja\n",
    ] {
        let result = load_text(yaml);

        assert!(result.is_ok(), "{yaml}: {result:?}");
    }
}
