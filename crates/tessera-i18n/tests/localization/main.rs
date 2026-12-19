// SPDX-License-Identifier: GPL-3.0-or-later
//! Locale negotiation and catalog coverage for `tessera-i18n`.

use fluent::FluentArgs;
use tessera_i18n::{Localizer, manifest, shipped_locales};

mod formatting;
mod negotiation;

/// The embedded catalog of `locale`.
fn embedded_catalog(locale: &str) -> &'static str {
    manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} has no embedded catalog"))
}

/// The English ids, after checking every shipped catalog defines exactly them.
fn keys() -> std::collections::BTreeSet<String> {
    let en = manifest::message_ids(embedded_catalog("en"));
    for locale in shipped_locales() {
        let ids = manifest::message_ids(embedded_catalog(locale));
        let en_missing: Vec<_> = ids.difference(&en).collect();
        let locale_missing: Vec<_> = en.difference(&ids).collect();
        assert!(
            en_missing.is_empty(),
            "{locale} keys missing from en: {en_missing:?}"
        );
        assert!(
            locale_missing.is_empty(),
            "keys missing from {locale}: {locale_missing:?}"
        );
    }
    en
}

#[test]
fn cli_help_renders_real_line_breaks_in_every_locale() {
    for locale in shipped_locales() {
        let help = Localizer::with_locale(locale).text("cli-help");
        assert!(!help.contains("\\n"), "{locale}: literal \\n in {help:?}");
        let lines: Vec<_> = help.lines().collect();
        assert!(lines.len() >= 12, "{locale}: help not multiline: {help:?}");
        assert_eq!(lines[1], "", "{locale}: blank line after usage");
        assert!(
            lines[3].starts_with("  -h, --help"),
            "{locale}: {:?}",
            lines[3]
        );
    }
}
#[test]
fn non_en_catalogs_translate_cli_help_headers() {
    let en_help = Localizer::with_locale("en").text("cli-help");
    let en_lines: Vec<&str> = en_help.lines().collect();
    let en_usage_prefix = "Usage:";
    let en_options = en_lines[2].trim(); // "Options:"
    let en_commands = en_lines[10].trim(); // "Commands:"

    assert_eq!(en_options, "Options:");
    assert_eq!(en_commands, "Commands:");

    for locale in shipped_locales() {
        if locale == "en" {
            continue;
        }
        let help = Localizer::with_locale(locale).text("cli-help");
        let lines: Vec<&str> = help.lines().collect();

        let usage_line = lines[0].trim();
        assert!(
            !usage_line.starts_with(en_usage_prefix),
            "{locale}: cli-help usage line still starts with English '{en_usage_prefix}': {usage_line:?}"
        );

        let options_line = lines[2].trim();
        assert_ne!(
            options_line, en_options,
            "{locale}: cli-help options header repeats English '{en_options}'"
        );

        let commands_line = lines[10].trim();
        assert!(
            !commands_line.starts_with("Commands"),
            "{locale}: cli-help commands header repeats English 'Commands': {commands_line:?}"
        );
    }
}

#[test]
fn fluent_parser_extracts_multiline_message_id() {
    let ids = manifest::message_ids(
        "multi-line = First line\n    second line\n    not-an-id = still message text\n",
    );
    assert_eq!(ids, ["multi-line"].into_iter().map(str::to_owned).collect());
}

#[test]
fn fluent_parser_extracts_multiline_messages_with_multiple_equals_signs() {
    let sample = "\
single-line = Simple value
multi-line-formula = Line 1
    equation = a + b = c
    nested = x = y = z
another-message = Trailing text
";
    let ids = manifest::message_ids(sample);
    let expected: std::collections::BTreeSet<String> =
        ["single-line", "multi-line-formula", "another-message"]
            .into_iter()
            .map(str::to_owned)
            .collect();

    assert_eq!(ids, expected);
    assert!(!ids.contains("equation"));
    assert!(!ids.contains("nested"));
}

#[test]
fn shortcut_collision_interpolates_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);

        let mut occupied_args = FluentArgs::new();
        occupied_args.set("chord", "Alt+Return");
        occupied_args.set("command", "xfce4-terminal");
        let occupied =
            localizer.text_with("log-warning-shortcut-collision-occupied", &occupied_args);
        assert!(
            occupied.contains("Alt+Return") && occupied.contains("xfce4-terminal"),
            "occupied collision did not interpolate in {locale}: {occupied}"
        );
        assert!(
            !occupied.contains("{$"),
            "unresolved placeable for occupied collision in {locale}: {occupied}"
        );

        let mut duplicate_args = FluentArgs::new();
        duplicate_args.set("chord", "Super+Space");
        let duplicate =
            localizer.text_with("log-warning-shortcut-collision-duplicate", &duplicate_args);
        assert!(
            duplicate.contains("Super+Space"),
            "duplicate collision did not interpolate in {locale}: {duplicate}"
        );
        assert!(
            !duplicate.contains("{$"),
            "unresolved placeable for duplicate collision in {locale}: {duplicate}"
        );
    }
}

#[test]
fn hud_overflow_applied_interpolates_window_and_policy_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let mut args = FluentArgs::new();
        args.set("window", "Terminal");
        args.set("policy", "float");
        let text = localizer.text_with("hud-overflow-applied", &args);
        assert!(
            text.contains("Terminal") && text.contains("float"),
            "hud-overflow-applied did not interpolate window and policy in {locale}: {text}"
        );
        assert!(
            !text.contains("{$"),
            "unresolved placeable for hud-overflow-applied in {locale}: {text}"
        );
    }
}
