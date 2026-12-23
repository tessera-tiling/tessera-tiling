// SPDX-License-Identifier: GPL-3.0-or-later
//! The input the editor validates: the bounds of a numeric field and the shape of the
//! window rule list.

use tessera_i18n::Localizer;
use tessera_ui::{NumericField, parse_numeric, parse_rule_list};

#[test]
fn numeric_validation_bounds_and_range_checks() {
    let localizer = Localizer::with_locale("en");

    for field in NumericField::ALL {
        let (min, max) = field.bounds();

        // Exactly min and max must be accepted
        assert_eq!(
            parse_numeric(field, &min.to_string()),
            Ok(min),
            "{field:?} min bound"
        );
        assert_eq!(
            parse_numeric(field, &max.to_string()),
            Ok(max),
            "{field:?} max bound"
        );

        // Surrounding whitespace is trimmed.
        assert_eq!(
            parse_numeric(field, &format!(" {min} ")),
            Ok(min),
            "{field:?} trimmed min bound"
        );

        // Above max must be rejected
        let above_max = (max as u64 + 1).to_string();
        let err = parse_numeric(field, &above_max)
            .expect_err(&format!("{field:?} should reject above max {above_max}"));
        assert_eq!(err.text(&localizer), field.error().text(&localizer));

        // Below min (if min > 0) must be rejected
        if min > 0 {
            let below_min = (min - 1).to_string();
            let err = parse_numeric(field, &below_min)
                .expect_err(&format!("{field:?} should reject below min {below_min}"));
            assert_eq!(err.text(&localizer), field.error().text(&localizer));
        }
    }
}

/// The rejection of a number names the range the field accepts, read from the same bounds the
/// parser checks: a value above the maximum is never told it is inside the range.
#[test]
fn a_rejected_number_names_the_range_of_its_field() {
    let localizer = Localizer::with_locale("en");
    for field in NumericField::ALL {
        let (min, max) = field.bounds();
        let text = parse_numeric(field, &(u64::from(max) + 1).to_string())
            .expect_err("above the maximum")
            .text(&localizer);
        assert!(
            text.contains(&min.to_string()) && text.contains(&max.to_string()),
            "{field:?} accepts {min} to {max}, its rejection says {text:?}"
        );
    }
    let text = parse_numeric(NumericField::SmallWindowThreshold, "5000")
        .expect_err("5000 is above the small window maximum")
        .text(&localizer);
    assert!(
        text.contains("4096") && !text.contains("4294967295"),
        "the small window rejection names 4096: {text:?}"
    );
}

#[test]
fn numeric_validation_rejects_floats_and_non_integers() {
    let localizer = Localizer::with_locale("en");

    let float_and_invalid_inputs = [
        "1.0",
        "0.5",
        "12.34",
        ".5",
        "50.",
        "-1",
        "-0",
        "+5",
        "1e3",
        "NaN",
        "infinity",
        "4294967296",
        "12px",
        "zero",
        "",
        "   ",
        "99999999999999999999999999999999",
    ];

    for field in NumericField::ALL {
        for &input in &float_and_invalid_inputs {
            let res = parse_numeric(field, input);
            assert!(
                res.is_err(),
                "{field:?} must reject float/invalid input {input:?}"
            );
            assert_eq!(
                res.unwrap_err().text(&localizer),
                field.error().text(&localizer),
                "error message for {field:?} {input:?}"
            );
        }
    }
}

#[test]
fn window_rule_list_validation_and_float_rules() {
    let en_localizer = Localizer::with_locale("en");
    let pt_localizer = Localizer::with_locale("pt-BR");

    // Valid rules: empty, single item, multiple items with trimming
    assert_eq!(parse_rule_list(""), Ok(Vec::<String>::new()));
    assert_eq!(parse_rule_list("   "), Ok(Vec::<String>::new()));
    assert_eq!(parse_rule_list("firefox"), Ok(vec!["firefox".to_owned()]));
    assert_eq!(parse_rule_list(" firefox "), Ok(vec!["firefox".to_owned()]));
    assert_eq!(
        parse_rule_list("firefox, gimp, xfce4-terminal"),
        Ok(vec![
            "firefox".to_owned(),
            "gimp".to_owned(),
            "xfce4-terminal".to_owned()
        ])
    );
    assert_eq!(
        parse_rule_list("  firefox  ,   gimp   "),
        Ok(vec!["firefox".to_owned(), "gimp".to_owned()])
    );

    // Invalid rules: empty entries between commas, leading comma, trailing comma
    let invalid_rules = [
        ",",
        ",,",
        "firefox,",
        ",firefox",
        "firefox,,gimp",
        "firefox,   ,gimp",
        "  ,  firefox",
        "firefox  ,  ",
    ];

    for invalid in invalid_rules {
        let en_err = parse_rule_list(invalid)
            .expect_err(&format!("rule {invalid:?} must be rejected in en"));
        assert_eq!(
            en_err.text(&en_localizer),
            en_localizer.text("error-ui-window-rule-invalid")
        );

        let pt_err = parse_rule_list(invalid)
            .expect_err(&format!("rule {invalid:?} must be rejected in pt-BR"));
        assert_eq!(
            pt_err.text(&pt_localizer),
            pt_localizer.text("error-ui-window-rule-invalid")
        );
    }
}
