// SPDX-License-Identifier: GPL-3.0-or-later
//! Message formatting: lookups, plurals and the variables every message names.

use fluent::FluentArgs;
use tessera_i18n::{Localizer, manifest, shipped_locales, workspace_name};

use super::{embedded_catalog, keys};

#[test]
fn every_key_exists_in_every_shipped_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);

        assert_eq!(localizer.locale(), locale);

        // `text_with` because some messages need arguments, which `text`
        // refuses; the check is about presence, not formatting.
        for key in keys() {
            let text = localizer.text_with(&key, &FluentArgs::new());

            assert_ne!(text, key, "missing id {key} in locale {locale}");
            assert!(
                !text.trim().is_empty(),
                "empty text for id {key} in locale {locale}"
            );
        }
    }
}

#[test]
fn locales_differ_for_a_sample_of_keys() {
    let english = Localizer::with_locale("en");
    for locale in shipped_locales()
        .into_iter()
        .filter(|locale| *locale != "en")
    {
        let translated = Localizer::with_locale(locale);
        let differing = keys()
            .iter()
            .filter(|key| {
                english.text_with(key, &FluentArgs::new())
                    != translated.text_with(key, &FluentArgs::new())
            })
            .count();

        assert!(
            differing >= 3,
            "only {differing} ids differ between en and {locale}"
        );
    }
}

#[test]
fn workspace_names_are_localized_with_the_workspace_number() {
    assert_eq!(
        workspace_name(&Localizer::with_locale("en"), 3),
        "Workspace 3"
    );
    assert_eq!(
        workspace_name(&Localizer::with_locale("pt-BR"), 3),
        "Área de trabalho 3"
    );
}

#[test]
fn unknown_key_returns_the_key_itself() {
    let localizer = Localizer::with_locale("pt-BR");

    assert_eq!(
        localizer.text("error-layout-unknown-key"),
        "error-layout-unknown-key"
    );
    assert_eq!(
        localizer.text_with("error-layout-unknown-key", &FluentArgs::new()),
        "error-layout-unknown-key"
    );
}

#[test]
fn formatting_without_placeables_matches_plain_lookup() {
    let localizer = Localizer::with_locale("en");

    assert_eq!(
        localizer.text_with("error-layout-empty-area", &FluentArgs::new()),
        localizer.text("error-layout-empty-area")
    );
}

#[test]
fn command_ids_interpolate_all_required_arguments_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (id, name, value) in [
            ("ui-command-custom", "number", "7"),
            ("ui-command-throw-space", "number", "7"),
            ("ui-command-focus-screen", "number", "7"),
            ("ui-command-throw-screen", "number", "7"),
            ("ui-command-select-layout", "layout", "BSP"),
        ] {
            let mut args = FluentArgs::new();
            args.set(name, value);
            let text = localizer.text_with(id, &args);
            assert!(
                text.contains(value),
                "{id} did not interpolate {name} in {locale}: {text}"
            );
            assert!(
                !text.contains("{$"),
                "unresolved placeable for {id} in {locale}: {text}"
            );
        }
    }
}

/// The four "use <layout>" commands of the Shortcuts page are named in every
/// shipped catalog; pt-BR carries its own text.
#[test]
fn layout_selection_commands_are_named_in_every_locale() {
    let ids = [
        ("ui-command-select-tall-layout", "Usar Principal à esquerda"),
        ("ui-command-select-wide-layout", "Usar Principal acima"),
        ("ui-command-select-maximized-layout", "Usar Maximizada"),
        ("ui-command-select-column-layout", "Usar Colunas"),
    ];
    for locale in shipped_locales() {
        let catalog = embedded_catalog(locale);
        for (id, _) in ids {
            assert!(
                catalog.contains(&format!("\n{id} = ")),
                "{locale} lacks {id}"
            );
        }
    }
    let localizer = Localizer::with_locale("pt-BR");
    for (id, text) in ids {
        assert_eq!(localizer.text(id), text);
    }
}

/// CLDR puts 0 in the `one` category for Portuguese, so a count of 0 needs
/// its own `[0]` variant there: it must read as plural, like 2, and unlike 1.
/// English already reads 0 as plural.
#[test]
fn zero_reads_as_plural_and_one_as_singular_in_every_locale() {
    // Other arguments are letters so the count is the only digit in the text.
    let form = |locale: &str, id: &str, name: &str, count: u32| {
        let mut args = FluentArgs::new();
        args.set("window", "w");
        args.set("named", "false");
        args.set("app", "");
        args.set("exhausted", "true");
        args.set("requested", "r");
        args.set("observed", "o");
        args.set("expected", "e");
        args.set(name, count);
        Localizer::with_locale(locale)
            .text_with(id, &args)
            .replace(&count.to_string(), "")
    };
    let ids = [
        ("attempts", "ui-debug-divergence-frame-mismatch"),
        ("attempts", "ui-debug-divergence-still-mapped"),
        ("attempts", "ui-debug-divergence-wrong-workspace"),
        ("count", "ui-decorations-refused-client-side"),
        ("count", "ui-decorations-refused-fullscreen"),
        ("count", "ui-decorations-refused-shaped"),
        ("count", "ui-decorations-refused-window-type"),
    ];
    for (name, id) in ids {
        for locale in ["en", "pt-BR"] {
            let zero = form(locale, id, name, 0);
            let one = form(locale, id, name, 1);
            let two = form(locale, id, name, 2);
            assert_eq!(zero, two, "{locale} {id}: 0 reads as plural");
            assert_ne!(one, two, "{locale} {id}: 1 reads as singular");
        }
    }
}

/// Every message formats without a Fluent resolver error once it gets the
/// variables it names, and every locale names the same ones. Code formats a
/// message either through `text` (no arguments, which debug builds refuse for
/// a message with variables) or through `text_with` with the variables the
/// English message names, so this is every way a shipped message is formatted.
#[test]
fn every_message_formats_with_the_variables_it_names_in_every_locale() {
    use fluent::resolver::errors::{ReferenceKind, ResolverError};
    use fluent::{FluentBundle, FluentError, FluentResource};
    use std::collections::{BTreeMap, BTreeSet};

    let mut variables_by_locale = Vec::new();
    for locale in shipped_locales() {
        let ftl = embedded_catalog(locale);
        let language: i18n_embed::unic_langid::LanguageIdentifier =
            locale.parse().expect("a valid language tag");
        let resource = FluentResource::try_new(ftl.to_owned()).expect("the catalog parses");
        let mut bundle = FluentBundle::new(vec![language]);
        bundle.add_resource(resource).expect("no duplicate ids");

        let mut needs = BTreeMap::new();
        for id in manifest::message_ids(ftl) {
            let pattern = bundle
                .get_message(&id)
                .and_then(|message| message.value())
                .unwrap_or_else(|| panic!("{locale} `{id}` has no value"));
            let mut errors = Vec::new();
            bundle.format_pattern(pattern, None, &mut errors);
            let mut names = BTreeSet::new();
            for error in errors {
                match error {
                    FluentError::ResolverError(ResolverError::Reference(
                        ReferenceKind::Variable { id: name },
                    )) => {
                        names.insert(name);
                    }
                    other => panic!("{locale} `{id}` fails to format: {other:?}"),
                }
            }

            let mut args = FluentArgs::new();
            for name in &names {
                args.set(name.clone(), 1);
            }
            let mut errors = Vec::new();
            bundle.format_pattern(pattern, Some(&args), &mut errors);
            assert!(
                errors.is_empty(),
                "{locale} `{id}` with {names:?}: {errors:?}"
            );
            needs.insert(id, names);
        }
        variables_by_locale.push((locale, needs));
    }

    let (_, en) = variables_by_locale
        .iter()
        .find(|(locale, _)| *locale == "en")
        .expect("en is shipped");
    for (locale, needs) in &variables_by_locale {
        for (id, names) in en {
            assert_eq!(
                needs.get(id),
                Some(names),
                "`{id}` names other variables in {locale}"
            );
        }
    }
}

/// `text` refuses a message that needs arguments, so a call site that forgets
/// them fails its tests instead of logging a resolver error at run time.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "needs arguments")]
fn text_refuses_a_message_that_needs_arguments() {
    Localizer::with_locale("en").text("ui-tooltip-pick-by-click");
}

/// The layout in use names the workspace and the monitor it serves, in every locale.
#[test]
fn the_layout_in_use_names_the_workspace_and_the_monitor() {
    for locale in shipped_locales() {
        let text = Localizer::with_locale(locale).text_with_pairs(
            "ui-areas-layout-in-use-for-on",
            &[("area", "7".to_owned()), ("monitor", "DP-1".to_owned())],
        );
        assert!(
            text.contains('7') && text.contains("DP-1"),
            "{locale}: {text}"
        );
    }
}
