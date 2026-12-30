// SPDX-License-Identifier: GPL-3.0-or-later
//! How a hand-written configuration spells its scalars.
//!
//! A user edits `tessera.yml` by hand, so numbers and booleans arrive in every spelling YAML
//! allows. These cases hold what the YAML parser accepts today, so a parser upgrade that
//! tightens or loosens a spelling fails here instead of in a user's configuration.

use tessera_config::{ConfigError, RawValue};
use tessera_core::layout::LayoutId;

use crate::support::{TempConfig, load_text};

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

#[test]
fn a_typed_switch_reads_the_meaning_of_each_boolean_word() {
    for (word, expected) in [
        ("yes", true),
        ("y", true),
        ("on", true),
        ("!!bool \"yes\"", true),
        ("no", false),
        ("n", false),
        ("off", false),
    ] {
        // `floating-is-blacklist` is on by default and `window-margins` is off, so one of the two
        // moves away from its default for every word.
        let config = load_text(&format!(
            "window-margins: {word}\nfloating-is-blacklist: {word}\n"
        ))
        .unwrap_or_else(|error| panic!("{word}: {error}"));

        assert_eq!(config.window_margins, expected, "{word}");
        assert_eq!(config.floating_is_blacklist, expected, "{word}");
    }
}

#[test]
fn a_layout_name_spelled_like_another_type_keeps_its_text() {
    let config = load_text("layouts: [tall, yes, off, 8, 1_0, 8.0, \"8\"]\n").unwrap();

    assert_eq!(config.layouts, [LayoutId::Tall]);
    assert_eq!(
        config.unknown_layouts,
        ["yes", "off", "8", "1_0", "8.0", "8"]
    );
}

#[test]
fn only_the_key_of_a_shortcut_is_read_as_text() {
    let config = load_text(
        "toggle-float: {future: [key, yes], nested: {key: yes}, mod: mod1, key: on}\nx-note: {key: off}\n",
    )
    .unwrap();

    let mapping = |key: &str| match &config.extra[key] {
        RawValue::Mapping(fields) => fields.clone(),
        other => panic!("{key} is a mapping: {other:?}"),
    };
    let binding = mapping("toggle-float");
    assert_eq!(binding["key"], RawValue::String("on".into()));
    assert_eq!(
        binding["nested"],
        RawValue::Mapping([("key".to_owned(), RawValue::Bool(true))].into())
    );
    assert_eq!(
        binding["future"],
        RawValue::Sequence(vec![RawValue::String("key".into()), RawValue::Bool(true)])
    );
    assert_eq!(mapping("x-note")["key"], RawValue::Bool(false));
}

#[test]
fn an_alias_does_not_unpair_the_shortcut_keys_after_it() {
    for yaml in [
        "x-mod: &m mod1\ntoggle-float: {mod: *m, key: on}\n",
        "x-mod: &m mod1\nx-also: *m\ntoggle-float: {mod: mod1, key: on}\n",
        // An alias as a mapping key: the list after it is not the binding.
        "x-a: &a seq\nx-b: *a\nc: toggle-float\n*a : [key, zzz]\ntoggle-float: {key: on}\n",
    ] {
        let config = load_text(yaml).unwrap();
        let RawValue::Mapping(binding) = &config.extra["toggle-float"] else {
            panic!("{yaml}: the binding is a mapping");
        };
        assert_eq!(binding["key"], RawValue::String("on".into()), "{yaml}");
    }
}

#[test]
fn an_aliased_shortcut_key_is_never_read_from_the_next_field_name() {
    let config = load_text("x-key: &k on\ntoggle-float: {key: *k, n: 1}\n").unwrap();
    let RawValue::Mapping(binding) = &config.extra["toggle-float"] else {
        panic!("the binding is a mapping");
    };
    assert_ne!(binding["key"], RawValue::String("n".into()));
}

#[test]
fn an_alias_and_a_merge_read_as_the_values_they_name() {
    let config = load_text(
        "x-size: &size 12\nx-base: &base {window-margins: yes}\nwindow-margin-size: *size\n<<: *base\n",
    )
    .unwrap();

    assert_eq!(config.window_margin_size, 12);
    assert!(config.window_margins);
}

#[test]
fn a_key_written_twice_is_refused() {
    for yaml in [
        "window-margins: true\nwindow-margins: false\n",
        "floating:\n  - id: a\n    id: b\n",
        "future: 1\nfuture: 2\n",
    ] {
        let result = load_text(yaml);

        assert!(
            matches!(result, Err(ConfigError::Parse { .. })),
            "{yaml}: {result:?}"
        );
    }
}

#[test]
fn each_load_reads_the_text_the_file_holds_now() {
    let first_text =
        "window-margin-size: 8\ntoggle-float: {mod: mod1, key: no}\nlayouts: [tall]\nfuture: old\n";
    let file = TempConfig::with(first_text);
    let first = file.load();

    file.write(
        "window-margin-size: 12\ntoggle-float: {mod: mod1, key: yes}\nlayouts: [on]\nfuture: new\n",
    );
    let (second, _) = file.load();
    assert_eq!(second.window_margin_size, 12);
    assert_eq!(second.unknown_layouts, ["on"]);
    assert_eq!(second.extra["future"], RawValue::String("new".into()));
    let RawValue::Mapping(binding) = &second.extra["toggle-float"] else {
        panic!("the binding is a mapping: {:?}", second.extra);
    };
    assert_eq!(binding["key"], RawValue::String("yes".into()));

    file.write("window-margins: true\nwindow-margin-size: broken\n");
    let broken = file.try_load();
    assert!(
        matches!(broken, Err(ConfigError::Parse { line: Some(2), .. })),
        "{broken:?}"
    );

    file.write(first_text);
    assert_eq!(file.load(), first);
}
