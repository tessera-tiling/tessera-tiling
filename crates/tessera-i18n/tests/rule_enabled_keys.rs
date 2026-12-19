// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-rule switch texts exist in every shipped language.

use tessera_i18n::{FluentArgs, Localizer, shipped_locales};

const SWITCH_KEYS: [&str; 4] = [
    "ui-rules-card-disabled",
    "ui-rules-enabled-for",
    "ui-rules-disabled-for",
    "ui-rule-enabled",
];

#[test]
fn every_locale_carries_the_rule_switch_texts() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for key in SWITCH_KEYS {
            let mut args = FluentArgs::new();
            args.set("app", "AppName");
            let text = localizer.text_with(key, &args);
            assert_ne!(text, key, "{locale} lacks {key}");
            assert!(!text.trim().is_empty(), "{locale}: {key} is empty");
        }
        let mut args = FluentArgs::new();
        args.set("app", "AppName");
        assert!(
            localizer
                .text_with("ui-rules-enabled-for", &args)
                .contains("AppName"),
            "{locale}: the accessible name drops the application"
        );
    }
}
