// SPDX-License-Identifier: GPL-3.0-or-later
//! The accelerator syntax of the shortcut preferences.

use tessera_core::actions::chord::{
    ChordError, InvalidAccelerator, ModifierGroup, PrimaryModifier, accelerator_error,
    parse_shortcut_accelerator,
};
use tessera_core::actions::keys::BaseModifier;

#[test]
fn a_shift_only_chord_over_a_printable_key_is_refused() {
    assert_eq!(
        parse_shortcut_accelerator("<Shift>a", PrimaryModifier::Control),
        Err(InvalidAccelerator)
    );
}

#[test]
fn a_shift_only_chord_over_a_non_printable_key_is_accepted() {
    assert_eq!(
        parse_shortcut_accelerator("<Shift>F5", PrimaryModifier::Control),
        Ok(("F5".to_owned(), vec!["shift".to_owned()]))
    );
}

#[test]
fn primary_resolves_to_the_modifier_the_caller_names() {
    assert_eq!(
        parse_shortcut_accelerator("<Primary>j", PrimaryModifier::Command),
        Ok(("j".to_owned(), vec!["command".to_owned()]))
    );
    assert_eq!(
        parse_shortcut_accelerator("<Primary>j", PrimaryModifier::Control),
        Ok(("j".to_owned(), vec!["control".to_owned()]))
    );
}

#[test]
fn malformed_accelerators_are_refused() {
    for accelerator in [
        "",
        "j",
        "<Control>",
        "<Control",
        "<Hyper>j",
        "<Control><Control>j",
        "<Control>j k",
        "<Control>nonsense",
        "<Control>>j",
    ] {
        assert_eq!(
            parse_shortcut_accelerator(accelerator, PrimaryModifier::Control),
            Err(InvalidAccelerator),
            "{accelerator:?}"
        );
    }
}

#[test]
fn mod1_and_mod4_stand_for_alt_and_super() {
    assert_eq!(ModifierGroup::Mod1.base(), Some(BaseModifier::Alt));
    assert_eq!(ModifierGroup::Mod4.base(), Some(BaseModifier::Super));
    assert_eq!(ModifierGroup::Mod2.base(), None);
    assert_eq!(
        parse_shortcut_accelerator("<Mod1><Meta>k", PrimaryModifier::Control),
        Ok((
            "k".to_owned(),
            vec!["option".to_owned(), "command".to_owned()]
        ))
    );
}

#[test]
fn a_refused_accelerator_names_the_failing_token() {
    let error = |text| accelerator_error(text, PrimaryModifier::Control);
    assert_eq!(
        error("<Hyper>j"),
        ChordError::UnknownModifier("hyper".into())
    );
    assert_eq!(error("<Mod2>j"), ChordError::UnknownModifier("mod2".into()));
    assert_eq!(
        error("<Control"),
        ChordError::UnknownModifier("<Control".into())
    );
    assert_eq!(
        error("<Control><Primary>j"),
        ChordError::DuplicateModifier("control".into())
    );
    assert_eq!(error("<Control>"), ChordError::UnknownKey(String::new()));
    assert_eq!(
        error("<Control>nonsense"),
        ChordError::UnknownKey("nonsense".into())
    );
}
