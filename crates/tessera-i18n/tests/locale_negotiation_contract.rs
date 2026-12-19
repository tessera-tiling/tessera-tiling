// SPDX-License-Identifier: GPL-3.0-or-later
//! Startup locale negotiation: the `TESSERA_LANG` override, its rejection, `auto`
//! and the English fallback, as pure functions of the injected sources.

use tessera_i18n::{FALLBACK_LOCALE, LocaleSources, chosen_locale, resolve_locale};

/// Pins the override table: the shipped locale an override picks and
/// whether it is rejected. Set through `tessera_lang` only, so the test
/// reads no process environment.
#[test]
fn the_override_table_maps_posix_tags_onto_shipped_locales() {
    let cases = [
        ("pt_BR.UTF-8", "pt-BR", None),
        ("pt", "pt-BR", None),
        ("en_US.UTF-8", "en", None),
        ("C", "en", None),
        ("POSIX", "en", None),
        ("es_MX", "es", None),
        ("zh_CN.UTF-8", "zh-CN", None),
        ("xx_XX", "en", Some("xx_XX")),
        ("", "en", None),
    ];
    for (raw, locale, rejected) in cases {
        let choice = resolve_locale(LocaleSources {
            tessera_lang: Some(raw),
            language: None,
            system: &[],
        });
        assert_eq!(
            (choice.locale, choice.rejected_override.as_deref()),
            (locale, rejected),
            "TESSERA_LANG={raw:?}"
        );
    }
}

/// `auto` counts as unset, so the environment decides.
#[test]
fn an_auto_override_defers_to_the_environment() {
    let choice = resolve_locale(LocaleSources {
        tessera_lang: Some("auto"),
        language: None,
        system: &["pt_BR.UTF-8".to_owned()],
    });
    assert_eq!(choice.locale, "pt-BR");
    assert_eq!(choice.rejected_override, None);
}

#[test]
fn a_rejected_override_never_falls_through_to_the_environment() {
    let choice = resolve_locale(LocaleSources {
        tessera_lang: Some(" xx "),
        language: Some("pt-BR"),
        system: &["pt_BR.UTF-8".to_owned()],
    });
    assert_eq!(choice.locale, FALLBACK_LOCALE);
    assert_eq!(choice.rejected_override.as_deref(), Some("xx"));
}

#[test]
fn nothing_set_falls_back_to_english() {
    let choice = resolve_locale(LocaleSources::default());
    assert_eq!(choice.locale, FALLBACK_LOCALE);
    assert_eq!(choice.rejected_override, None);
}

/// Only an explicit choice counts; the system languages never do.
#[test]
fn the_chosen_locale_is_tessera_lang_then_the_preference() {
    let cases = [
        (None, Some("pt-BR"), Some("pt-BR")),
        (Some("zh_CN.UTF-8"), None, Some("zh-CN")),
        (Some("de"), Some("pt-BR"), Some("de")),
        (Some("auto"), Some("pt-BR"), Some("pt-BR")),
        (Some("xx"), None, Some("en")),
        (Some(" "), None, None),
        (None, None, None),
    ];
    for (tessera_lang, preference, chosen) in cases {
        assert_eq!(
            chosen_locale(tessera_lang, preference),
            chosen,
            "TESSERA_LANG={tessera_lang:?}, preference={preference:?}"
        );
    }
}
