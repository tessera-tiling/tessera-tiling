// SPDX-License-Identifier: GPL-3.0-or-later
//! Locale negotiation: the language a `Localizer` is built for and what it reports.

use tessera_i18n::{
    LocaleSources, Localizer, catalog_loads_on_this_thread, language_name, manifest,
    requested_locale_from, shipped_locales,
};

/// `TESSERA_LANG=auto` is the preference's own word for "not set" (any case,
/// blanks around it), so the constructor reads it as unset.
#[test]
fn tessera_lang_auto_is_the_same_as_unset() {
    for auto in ["auto", "AUTO", " Auto "] {
        assert_eq!(
            requested_locale_from(LocaleSources {
                tessera_lang: Some(auto),
                language: None,
                system: &["pt_BR.UTF-8".into()]
            }),
            "pt-BR",
            "TESSERA_LANG={auto:?}"
        );
    }
}

/// Every shipped catalog names its own language in `language-name`, so the
/// language selector lists each locale by its autonym and shipping a language
/// stays a matter of adding its catalog directory.
/// The crate source directory at test runtime.
///
/// Nextest archive replay remaps the runtime `CARGO_MANIFEST_DIR` to the
/// guest checkout; a direct binary invocation falls back to the build-time
/// path.
fn crate_dir() -> std::path::PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf())
}

#[test]
fn every_shipped_locale_names_itself() {
    let root = crate_dir().join("i18n");
    let mut autonyms = std::collections::BTreeSet::new();

    for locale in shipped_locales() {
        let catalog = std::fs::read_to_string(root.join(locale).join("tessera.ftl"))
            .unwrap_or_else(|error| panic!("read the {locale} catalog: {error}"));
        assert!(
            manifest::message_ids(&catalog).contains("language-name"),
            "the {locale} catalog does not name its own language"
        );

        let autonym = language_name(locale);
        assert!(
            !autonym.trim().is_empty() && autonym != "language-name",
            "{locale}: {autonym:?}"
        );
        assert!(
            autonyms.insert(autonym.clone()),
            "{locale} shows the autonym {autonym:?} of another locale"
        );
    }

    assert_eq!(language_name("en"), "English");
    assert_eq!(language_name("pt-BR"), "Português (Brasil)");
}

/// The language selector names every shipped locale on each render: once a
/// locale was named, naming it again loads no catalog.
#[test]
fn naming_a_language_again_loads_no_catalog() {
    let name_all = || {
        shipped_locales()
            .into_iter()
            .map(language_name)
            .collect::<Vec<_>>()
    };
    let first = name_all();
    let loads = catalog_loads_on_this_thread();

    assert_eq!(name_all(), first);
    assert_eq!(language_name("pt_BR"), language_name("pt-BR"));
    assert_eq!(
        catalog_loads_on_this_thread(),
        loads,
        "a catalog was loaded again"
    );
}

#[test]
fn locale_negotiation_respects_precedence() {
    let pt = requested_locale_from(LocaleSources {
        tessera_lang: Some("pt-BR"),
        language: None,
        system: &["en".into()],
    });
    assert_eq!(pt, "pt-BR");

    let en = requested_locale_from(LocaleSources {
        tessera_lang: Some("en"),
        language: None,
        system: &["pt-BR".into()],
    });
    assert_eq!(en, "en");

    let deferred = requested_locale_from(LocaleSources {
        tessera_lang: Some(""),
        language: None,
        system: &["pt-BR".into()],
    });
    assert_eq!(deferred, "pt-BR");
}

#[test]
fn locale_negotiation_ranks_the_system_list_in_order() {
    let first = requested_locale_from(LocaleSources {
        tessera_lang: None,
        language: None,
        system: &["fr".into(), "es".into(), "it".into()],
    });
    assert_eq!(first, "fr");

    let second = requested_locale_from(LocaleSources {
        tessera_lang: None,
        language: None,
        system: &["es".into(), "it".into()],
    });
    assert_eq!(second, "es");

    let last = requested_locale_from(LocaleSources {
        tessera_lang: None,
        language: None,
        system: &["it".into()],
    });
    assert_eq!(last, "it");
}

#[test]
fn locale_negotiation_follows_tessera_lang() {
    assert_eq!(
        requested_locale_from(LocaleSources {
            tessera_lang: Some("pt-BR"),
            language: None,
            system: &["fr".into()]
        }),
        "pt-BR"
    );
}

#[test]
fn locale_reports_the_normalized_tag() {
    assert_eq!(Localizer::with_locale("pt-PT").locale(), "pt-BR");
    assert_eq!(Localizer::with_locale("pt_BR.UTF-8").locale(), "pt-BR");
    assert_eq!(Localizer::with_locale("zh_SG.UTF-8").locale(), "zh-CN");
    assert_eq!(Localizer::with_locale("xx").locale(), "en");
    assert_eq!(Localizer::with_locale("").locale(), "en");
}
