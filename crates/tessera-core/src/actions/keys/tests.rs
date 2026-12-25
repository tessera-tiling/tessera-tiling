// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the key names.

use super::*;

#[test]
fn every_spelling_of_page_up_names_the_same_key() {
    for spelling in ["page_up", "pageup", "prior", "Prior", " PageUp "] {
        assert_eq!(neutral_key(spelling), "page_up", "{spelling:?}");
        assert_eq!(
            accelerator_key(spelling).as_deref(),
            Some("Page_Up"),
            "{spelling:?}"
        );
    }
}

#[test]
fn neutral_key_folds_aliases_case_and_punctuation() {
    for (input, want) in [
        ("Enter", "return"),
        ("RETURN", "return"),
        (" esc ", "escape"),
        ("next", "page_down"),
        (" , ", "comma"),
        (".", "period"),
        ("-", "minus"),
        ("=", "equal"),
        ("[", "bracketleft"),
        ("]", "bracketright"),
        (";", "semicolon"),
        ("Quote", "apostrophe"),
        ("/", "slash"),
        ("\\", "backslash"),
        ("`", "grave"),
        ("BackSpace", "backspace"),
        ("F5", "f5"),
        ("A", "a"),
        ("nonsense", "nonsense"),
        ("", ""),
    ] {
        assert_eq!(neutral_key(input), want, "{input:?}");
    }
}

#[test]
fn the_accelerator_spelling_names_the_key_its_neutral_name_does() {
    for spelling in named_key_spellings() {
        let accelerator = accelerator_key(spelling).expect(spelling);
        assert_eq!(
            neutral_key(&accelerator),
            neutral_key(spelling),
            "{spelling}"
        );
        assert_eq!(
            accelerator_key(&spelling.to_ascii_uppercase()),
            Some(accelerator.clone()),
            "{spelling}"
        );
        assert_eq!(accelerator_key(&accelerator), Some(accelerator));
    }
}

#[test]
fn named_key_spellings_list_the_words_and_no_single_character() {
    let spellings: Vec<_> = named_key_spellings().collect();
    for word in ["enter", "return", "prior", "pageup", "page_up", "quote"] {
        assert!(spellings.contains(&word), "{word}");
    }
    assert!(spellings.iter().all(|spelling| spelling.len() > 1));
}

#[test]
fn accelerator_key_accepts_single_characters_and_function_keys_only_in_range() {
    assert_eq!(accelerator_key(" J ").as_deref(), Some("J"));
    assert_eq!(accelerator_key("f35").as_deref(), Some("F35"));
    assert_eq!(accelerator_key("f1").as_deref(), Some("F1"));
    assert_eq!(accelerator_key("f36"), None);
    assert_eq!(accelerator_key("f0"), None);
    assert_eq!(accelerator_key("nonsense"), None);
}

#[test]
fn a_key_types_text_when_it_prints_a_character() {
    for key in ["space", "comma", "=", "bracketleft", "a", "7", "semicolon"] {
        assert!(types_text(key), "{key}");
    }
    for key in ["Return", "tab", "Page_Up", "left", "F5"] {
        assert!(!types_text(key), "{key}");
    }
}

#[test]
fn a_key_has_the_character_it_types_whatever_its_spelling() {
    for (key, want) in [
        ("slash", Some('/')),
        ("/", Some('/')),
        ("J", Some('j')),
        ("7", Some('7')),
        ("Ç", Some('ç')),
        ("space", None),
        ("Return", None),
        ("F5", None),
        ("", None),
    ] {
        assert_eq!(character_of(key), want, "{key:?}");
    }
}

#[test]
fn non_text_keys_are_the_named_keys_that_print_nothing() {
    let mut names: Vec<_> = non_text_keys().collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "backspace",
            "delete",
            "down",
            "end",
            "escape",
            "home",
            "insert",
            "left",
            "page_down",
            "page_up",
            "return",
            "right",
            "tab",
            "up"
        ]
    );
    assert!(names.iter().all(|name| !types_text(name)));
}

#[test]
fn modifier_aliases_resolve_to_one_modifier_in_any_case() {
    for (alias, want) in [
        ("shift", BaseModifier::Shift),
        ("control", BaseModifier::Control),
        ("Ctrl", BaseModifier::Control),
        ("option", BaseModifier::Alt),
        ("ALT", BaseModifier::Alt),
        ("command", BaseModifier::Super),
        ("super", BaseModifier::Super),
    ] {
        assert_eq!(BaseModifier::from_alias(alias), Some(want), "{alias}");
    }
    assert_eq!(BaseModifier::from_alias("meta"), None);
    assert_eq!(BaseModifier::from_alias("mod1"), None);
    assert_eq!(BaseModifier::from_alias(""), None);
}

#[test]
fn the_configuration_names_the_base_modifiers() {
    let names = [
        BaseModifier::Shift,
        BaseModifier::Control,
        BaseModifier::Alt,
        BaseModifier::Super,
    ]
    .map(BaseModifier::name);
    assert_eq!(names, ["shift", "control", "option", "command"]);
    for name in names {
        assert!(BaseModifier::from_alias(name).is_some(), "{name}");
    }
}
