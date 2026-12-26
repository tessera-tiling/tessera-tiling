// SPDX-License-Identifier: GPL-3.0-or-later
//! What the rules say about a window: the verdict, its cause, the default note and effect help.

use tessera_i18n::{FluentArgs, Localizer};
use tessera_ui::preferences::{LengthUnit, SessionTerms, length_unit_message_on};

use crate::rules_state::rules::{model_of, rules_over, window};

#[test]
fn the_verdict_says_what_happens_and_why() {
    let localizer = Localizer::with_locale("en");
    let (rules, _) = rules_over(model_of(&[("firefox", &[])]), Vec::new());

    let parts = rules.verdict_parts(&window("firefox", None));
    let exception = rules.exception_rows().remove(0);
    assert_eq!(parts[0].what, localizer.text("ui-rules-verdict-float"));
    assert_eq!(
        parts[0].why,
        localizer.text_with_pairs(
            "ui-rules-cause-rule",
            &[("rule", rules.rule_label(&exception))]
        )
    );
    assert_eq!(
        parts[1].what,
        localizer.text("ui-rules-verdict-area-current")
    );
    assert_eq!(parts[1].why, localizer.text("ui-rules-cause-area-none"));
}

#[test]
fn the_default_note_counts_the_exceptions() {
    let localizer = Localizer::with_locale("en");
    let (rules, _) = rules_over(model_of(&[("firefox", &[]), ("mail", &[])]), Vec::new());
    let mut args = FluentArgs::new();
    args.set("count", rules.exception_rows().len());

    args.set("effect", localizer.text("ui-rules-effect-float"));
    assert_eq!(
        rules.default_flips_text(true),
        localizer.text_with("ui-rules-default-flips", &args)
    );
    args.set("effect", localizer.text("ui-rules-effect-tile"));
    assert_eq!(
        rules.default_flips_text(false),
        localizer.text_with("ui-rules-default-flips", &args)
    );
}

#[test]
fn a_window_smaller_than_the_limit_floats_by_its_size() {
    let localizer = Localizer::with_locale("en");
    let mut model = model_of(&[]);
    model.floating.float_small_windows = true;
    model.floating.small_window_threshold = 500;
    model.general.terms.length_unit = LengthUnit::Points;
    let (rules, _) = rules_over(model, Vec::new());

    let mut small = window("firefox", None);
    small.size = Some((100, 100));
    assert!(rules.window_is_small(&small));
    let unit = localizer.text(
        length_unit_message_on(SessionTerms {
            length_unit: LengthUnit::Points,
            ..Default::default()
        })
        .as_str(),
    );
    assert_eq!(
        rules.verdict_parts(&small)[0].why,
        localizer.text_with_pairs(
            "ui-rules-cause-small",
            &[("size", "500".to_owned()), ("unit", unit)]
        )
    );

    let mut large = window("firefox", None);
    large.size = Some((900, 900));
    assert!(!rules.window_is_small(&large));
    assert_eq!(
        rules.verdict_parts(&large)[0].why,
        localizer.text("ui-rules-cause-default")
    );
}

#[test]
fn the_effect_help_follows_the_default_of_the_page() {
    let localizer = Localizer::with_locale("en");
    let (rules, _) = rules_over(model_of(&[]), Vec::new());
    assert_eq!(
        rules.effect_help(),
        localizer.text("ui-rule-editor-effect-float-help")
    );

    let mut model = model_of(&[]);
    model.floating.is_blacklist = false;
    let (rules, _) = rules_over(model, Vec::new());
    assert_eq!(
        rules.effect_help(),
        localizer.text("ui-rule-editor-effect-tile-help")
    );
}
