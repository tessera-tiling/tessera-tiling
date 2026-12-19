// SPDX-License-Identifier: GPL-3.0-or-later
//! The language chain: `TESSERA_LANG`, the `language` preference, the operating
//! system's languages (an injected list), then English.

use tessera_i18n::{LocaleEnv, LocaleSources, requested_locale_from};

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|tag| (*tag).to_owned()).collect()
}

fn locale(tessera_lang: Option<&str>, language: Option<&str>, system: &[&str]) -> &'static str {
    requested_locale_from(LocaleSources {
        tessera_lang,
        language,
        system: &tags(system),
    })
}

#[test]
fn the_system_list_answers_with_its_first_shipped_language() {
    assert_eq!(locale(None, None, &["xx-YY", "pt-BR", "de"]), "pt-BR");
    assert_eq!(locale(None, None, &["pt_BR.UTF-8"]), "pt-BR");
}

#[test]
fn a_multi_valued_language_variable_is_read_in_order() {
    assert_eq!(locale(None, None, &["xx", "pt-BR", "de", "en-US"]), "pt-BR");
    assert_eq!(locale(None, None, &["de", "pt-BR"]), "de");
}

#[test]
fn the_preference_outranks_the_system() {
    assert_eq!(locale(None, Some("de"), &["pt-BR"]), "de");
    assert_eq!(locale(None, Some("auto"), &["pt-BR"]), "pt-BR");
    assert_eq!(locale(None, Some("xx"), &["pt-BR"]), "pt-BR");
}

#[test]
fn tessera_lang_outranks_everything() {
    assert_eq!(locale(Some("fr"), Some("de"), &["pt-BR"]), "fr");
    assert_eq!(locale(Some("xx"), Some("de"), &["pt-BR"]), "en");
    assert_eq!(locale(Some("auto"), None, &["pt-BR"]), "pt-BR");
    assert_eq!(locale(Some("  "), None, &["pt-BR"]), "pt-BR");
}

#[test]
fn no_link_that_answers_is_english() {
    assert_eq!(locale(None, None, &[]), "en");
    assert_eq!(locale(None, None, &["C", "xx"]), "en");
}

/// The system list alone: tag shapes, collapse onto the shipped languages, and
/// the first entry this build ships decides. `xx` is unassigned in ISO 639-1,
/// so no catalog will ever ship it.
#[test]
fn the_system_list_negotiates_every_tag_shape() {
    let cases: &[(&[&str], &str)] = &[
        (&[], "en"),
        (&[""], "en"),
        (&["", "", ""], "en"),
        (&["   ", "\t", "\n  "], "en"),
        // POSIX locale strings.
        (&["pt_BR"], "pt-BR"),
        (&["pt_BR.UTF-8"], "pt-BR"),
        (&["pt_BR.utf8"], "pt-BR"),
        (&["pt_BR.ISO-8859-1"], "pt-BR"),
        (&["pt_PT.UTF-8"], "pt-BR"),
        (&["pt_AO.utf8"], "pt-BR"),
        (&["pt_MZ"], "pt-BR"),
        (&["pt"], "pt-BR"),
        // BCP-47 variants.
        (&["pt-BR"], "pt-BR"),
        (&["pt-br"], "pt-BR"),
        (&["pt-PT"], "pt-BR"),
        (&["pt-AO"], "pt-BR"),
        // Modifiers.
        (&["pt_BR@euro"], "pt-BR"),
        (&["pt_BR@modifier"], "pt-BR"),
        (&["pt_BR.UTF-8@modifier"], "pt-BR"),
        (&["pt_PT@latin"], "pt-BR"),
        // Case-insensitivity.
        (&["PT_BR.UTF-8"], "pt-BR"),
        (&["pT_br"], "pt-BR"),
        (&["PT"], "pt-BR"),
        (&["Pt-Br"], "pt-BR"),
        // Whitespace-padded values.
        (&["  pt_BR.UTF-8  "], "pt-BR"),
        (&["\tpt_PT\n"], "pt-BR"),
        // English, `C`, and languages without a catalog answer English.
        (&["en_US.UTF-8"], "en"),
        (&["en_GB.iso88591"], "en"),
        (&["en"], "en"),
        (&["C"], "en"),
        (&["C.UTF-8"], "en"),
        (&["POSIX"], "en"),
        (&["xx_XX.UTF-8"], "en"),
        (&["xx"], "en"),
        (&["invalid_locale_string"], "en"),
        (&[".UTF-8"], "en"),
        (&["@modifier"], "en"),
        // Every other shipped language answers its own catalog.
        (&["fr_FR.UTF-8"], "fr"),
        (&["es_ES@euro"], "es"),
        (&["de_DE.UTF-8"], "de"),
        (&["de_AT.UTF-8"], "de"),
        (&["ja_JP.UTF-8"], "ja"),
        (&["zh_CN.GB2312"], "zh-CN"),
        // The first entry decides; a blank one defers to the next.
        (&["pt_BR.UTF-8", "en_US.UTF-8", "fr_FR.UTF-8"], "pt-BR"),
        (&["pt_BR.UTF-8", "en_US.UTF-8", "en_US.UTF-8"], "pt-BR"),
        (&["en_US.UTF-8", "pt_BR.UTF-8", "pt_BR.UTF-8"], "en"),
        (&["pt_BR.UTF-8", "en_US.UTF-8"], "pt-BR"),
        (&["en_US.UTF-8", "pt_BR.UTF-8"], "en"),
        (&["", "pt_BR.UTF-8"], "pt-BR"),
        (&["", "pt_PT.UTF-8"], "pt-BR"),
        (&["", "pt_BR.UTF-8", "en_US.UTF-8"], "pt-BR"),
        (&["   ", "en_US.UTF-8", "pt_BR.UTF-8"], "en"),
        (&["", "", "pt_BR.UTF-8"], "pt-BR"),
        (&["\t", "  ", "en_US.UTF-8"], "en"),
    ];

    for (system, expected) in cases {
        assert_eq!(locale(None, None, system), *expected, "system={system:?}");
    }
}

/// `TESSERA_LANG` outranks the preference, which outranks the system list; a
/// blank or `auto` value is no link, and an unshipped explicit one answers
/// English without falling through.
#[test]
fn the_chain_is_tessera_lang_then_the_preference_then_the_system() {
    const PT: &str = "pt_BR.UTF-8";
    const EN: &str = "en_US.UTF-8";
    type Case = (
        Option<&'static str>,
        Option<&'static str>,
        &'static [&'static str],
        &'static str,
    );
    let cases: &[Case] = &[
        // `TESSERA_LANG` over the system list.
        (Some("pt-BR"), None, &[EN, EN, EN], "pt-BR"),
        (Some("pt_BR.UTF-8"), None, &[EN, EN, EN], "pt-BR"),
        (Some("pt"), None, &[EN, EN, EN], "pt-BR"),
        (Some("pt-PT"), None, &[EN, EN, EN], "pt-BR"),
        (Some("en"), None, &[PT, PT, PT], "en"),
        (Some("en_GB.UTF-8"), None, &[PT, PT, PT], "en"),
        (Some("C"), None, &[PT, PT, PT], "en"),
        // An unshipped `TESSERA_LANG` answers English; it never falls through.
        (Some("xx_XX.UTF-8"), None, &[PT, PT, PT], "en"),
        (Some("xx"), None, &[PT, PT, PT], "en"),
        (Some("unsupported-lang"), None, &[PT], "en"),
        // Blank `TESSERA_LANG` defers to the system list, which skips blanks.
        (Some(""), None, &[PT, EN, EN], "pt-BR"),
        (Some("   "), None, &[PT, EN, EN], "pt-BR"),
        (Some(""), None, &["", PT, EN], "pt-BR"),
        (None, None, &["   ", PT, EN], "pt-BR"),
        (Some(""), None, &["", "", PT], "pt-BR"),
        (None, None, &["  ", PT], "pt-BR"),
        (Some(""), None, &["", "", ""], "en"),
        (Some("  "), None, &["  ", "  ", "  "], "en"),
        // `TESSERA_LANG` over the preference over the system list.
        (Some("en"), Some("pt-BR"), &[PT, PT, PT], "en"),
        (Some("pt"), Some("en"), &[EN, EN, EN], "pt-BR"),
        (None, Some("pt-BR"), &[EN, EN, EN], "pt-BR"),
        (Some("  "), Some("en"), &[PT, PT, PT], "en"),
        (None, Some("pt-BR"), &[EN], "pt-BR"),
        // The preference collapses like every other link.
        (None, Some("pt-PT"), &[EN, EN, EN], "pt-BR"),
        (None, Some("en_GB"), &[PT, PT, PT], "en"),
        (Some("xx_XX.UTF-8"), Some("pt-BR"), &[PT, PT, PT], "en"),
        // `TESSERA_LANG=auto` is the preference's word for "not set".
        (Some("auto"), Some("pt-BR"), &[EN, EN, EN], "pt-BR"),
        (Some("AUTO"), Some("pt-BR"), &[EN, EN, EN], "pt-BR"),
        (Some(" Auto "), Some("pt-BR"), &[EN, EN, EN], "pt-BR"),
        (Some("auto"), None, &[PT, EN], "pt-BR"),
        (Some("AUTO"), None, &[PT, EN], "pt-BR"),
        (Some(" Auto "), None, &[PT, EN], "pt-BR"),
        // Only the word itself: `automatic` is an unshipped language.
        (Some("automatic"), Some("pt-BR"), &[PT, PT, PT], "en"),
    ];
    for (tessera_lang, preference, system, expected) in cases {
        assert_eq!(
            locale(*tessera_lang, *preference, system),
            *expected,
            "TESSERA_LANG={tessera_lang:?}, preference={preference:?}, system={system:?}"
        );
    }
}

/// `auto`, the default preference, adds nothing to the chain: it decides
/// exactly as without a preference.
#[test]
fn an_auto_preference_leaves_the_chain_as_it_was() {
    let cases: &[(Option<&str>, &[&str], &str)] = &[
        (Some("pt-BR"), &["en_US.UTF-8"], "pt-BR"),
        (None, &["pt_BR.UTF-8", "en_US.UTF-8"], "pt-BR"),
        (None, &["en_US.UTF-8", "pt_BR.UTF-8"], "en"),
        (None, &["pt_BR.UTF-8"], "pt-BR"),
        (None, &["xx_XX.UTF-8"], "en"),
        (None, &[], "en"),
    ];
    for (tessera_lang, system, expected) in cases {
        for preference in [None, Some("auto"), Some("Auto")] {
            assert_eq!(
                locale(*tessera_lang, preference, system),
                *expected,
                "preference={preference:?} TESSERA_LANG={tessera_lang:?} system={system:?}"
            );
        }
    }
}

/// The links of the chain are named, in the documented order: a source left
/// out is unset, and each named one outranks every one after it.
#[test]
fn locale_sources_name_every_link_in_precedence_order() {
    assert_eq!(requested_locale_from(LocaleSources::default()), "en");
    let pt = Some("pt_BR.UTF-8");
    let en = Some("en_US.UTF-8");
    let all_pt = LocaleSources {
        tessera_lang: pt,
        language: pt,
        system: &["pt_BR.UTF-8".into()],
    };
    // Setting one link to English wins only over the links below it.
    let english_at = [
        LocaleSources {
            tessera_lang: en,
            ..all_pt
        },
        LocaleSources {
            language: en,
            tessera_lang: None,
            ..all_pt
        },
        LocaleSources {
            system: &["en_US.UTF-8".into(), "pt_BR.UTF-8".into()],
            tessera_lang: None,
            language: None,
        },
        LocaleSources {
            system: &["en_US.UTF-8".into()],
            ..LocaleSources::default()
        },
    ];
    for sources in english_at {
        assert_eq!(requested_locale_from(sources), "en", "{sources:?}");
    }
}

/// Resolved the way the app does: env reader, then chain.
#[test]
fn env_variables_resolve_override_then_preference_then_system_list_then_english() {
    fn resolve(vars: &[(&str, &str)], language: Option<&str>) -> &'static str {
        let env = LocaleEnv::from_vars(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        });
        requested_locale_from(env.sources(language))
    }
    let all = [
        ("TESSERA_LANG", "de"),
        ("LC_ALL", "fr_FR.UTF-8"),
        ("LC_MESSAGES", "es_ES.UTF-8"),
        ("LANG", "it_IT.UTF-8"),
    ];
    // TESSERA_LANG beats the language preference and every system variable.
    assert_eq!(resolve(&all, Some("ja")), "de");
    // Without TESSERA_LANG the language preference beats LC_ALL.
    assert_eq!(resolve(&all[1..], Some("ja")), "ja");
    // Without the preference LC_ALL beats LC_MESSAGES and LANG.
    assert_eq!(resolve(&all[1..], None), "fr");
    // Without LC_ALL, LC_MESSAGES beats LANG.
    assert_eq!(resolve(&all[2..], None), "es");
    // Only LANG left.
    assert_eq!(resolve(&all[3..], None), "it");
    // Nothing set falls back to English.
    assert_eq!(resolve(&[], None), "en");
    // `auto` and blank values pass the request on.
    assert_eq!(
        resolve(
            &[("TESSERA_LANG", "auto"), ("LANG", "de_DE.UTF-8")],
            Some("auto")
        ),
        "de"
    );
    assert_eq!(
        resolve(&[("TESSERA_LANG", "  "), ("LANG", "fr_FR")], None),
        "fr"
    );
}

#[test]
fn the_links_read_tessera_lang_and_the_posix_variables_in_order() {
    let variables = [
        ("TESSERA_LANG", "de"),
        ("LANG", "en_US.UTF-8"),
        ("LC_ALL", "xx_YY"),
        ("LC_MESSAGES", "pt_BR.UTF-8"),
    ];
    let links = LocaleEnv::from_vars(|name| {
        variables
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    });
    assert_eq!(links.tessera_lang(), Some("de"));
    assert_eq!(
        links.sources(None).system,
        ["xx_YY", "pt_BR.UTF-8", "en_US.UTF-8"]
    );
    assert_eq!(LocaleEnv::from_vars(|_| None), LocaleEnv::new(None, &[]));
}

#[test]
fn the_system_list_given_to_the_links_replaces_the_posix_variables() {
    let links = LocaleEnv::from_vars(|name| (name == "LANG").then(|| "de".to_owned()))
        .with_system_languages(&tags(&["xx-YY", "pt-BR"]));
    assert_eq!(requested_locale_from(links.sources(None)), "pt-BR");
    assert_eq!(LocaleEnv::new(Some("de"), &[]).tessera_lang(), Some("de"));
}
