// SPDX-License-Identifier: GPL-3.0-or-later
//! Locale negotiation: the language a `Localizer` is built for and what it reports.

use tessera_i18n::{
    Localizer, catalog_loads_on_this_thread, language_name, manifest, shipped_locales,
};

/// `TESSERA_LANG=auto` is the preference's own word for "not set" (any case,
/// blanks around it), so the constructor reads it as unset.
#[test]
fn tessera_lang_auto_is_the_same_as_unset() {
    for auto in ["auto", "AUTO", " Auto "] {
        assert_eq!(
            Localizer::from_locale_inputs(Some(auto), &["pt_BR.UTF-8".into()]).locale(),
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
fn localizer_from_locale_inputs_builds_localizer_matching_precedence() {
    let pt = Localizer::from_locale_inputs(Some("pt-BR"), &["en".into()]);
    assert_eq!(pt.locale(), "pt-BR");

    let en = Localizer::from_locale_inputs(Some("en"), &["pt-BR".into()]);
    assert_eq!(en.locale(), "en");

    let deferred = Localizer::from_locale_inputs(Some(""), &["pt-BR".into()]);
    assert_eq!(deferred.locale(), "pt-BR");
}

#[test]
fn localizer_from_locale_inputs_ranks_the_system_list_in_order() {
    let first = Localizer::from_locale_inputs(None, &["fr".into(), "es".into(), "it".into()]);
    assert_eq!(first.locale(), "fr");

    let second = Localizer::from_locale_inputs(None, &["es".into(), "it".into()]);
    assert_eq!(second.locale(), "es");

    let last = Localizer::from_locale_inputs(None, &["it".into()]);
    assert_eq!(last.locale(), "it");
}

#[test]
fn localizer_from_locale_inputs_follows_tessera_lang() {
    assert_eq!(
        Localizer::from_locale_inputs(Some("pt-BR"), &["fr".into()]).locale(),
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
