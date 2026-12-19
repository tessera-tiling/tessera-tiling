// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed message id, and the ids the code hands to the catalogs.
//!
//! The ids come from the code and from the embedded catalogs, never from a
//! scan of the sources. The typed API takes an id only when the shipped
//! catalogs define it, so the ids the application may name are the catalog
//! ids. The mappings of the crate itself are read from the functions that
//! hand them out.

mod common;

use std::collections::BTreeSet;

use common::variables_by_id;
use fluent::FluentArgs;
use fluent_syntax::{ast, parser};
use tessera_core::layout::LayoutError;
use tessera_i18n::{
    Localizer, Message, MessageIdError, UI_QT_QML_ENGINE_NOT_RUNNING, layout_error_id, manifest,
    shipped_locales,
};

/// The catalog ids the crate hands out for a layout failure.
fn layout_error_ids() -> Vec<&'static str> {
    [
        LayoutError::EmptyArea,
        LayoutError::InvalidMainPaneCount,
        LayoutError::InvalidMainPaneRatio,
        LayoutError::DegenerateGeometry,
        LayoutError::FloorsExceedArea,
    ]
    .iter()
    .map(layout_error_id)
    .collect()
}

/// The catalog ids the crate reads for itself: the language name and the
/// workspace name.
fn crate_own_ids() -> Vec<&'static str> {
    vec!["language-name", "ui-workspace-name"]
}

/// The catalog ids the crate hands out for a provider runtime that is not
/// running.
fn provider_runtime_ids() -> Vec<&'static str> {
    vec![UI_QT_QML_ENGINE_NOT_RUNNING]
}

/// Every id the code hands to the catalogs.
fn code_referenced_ids() -> Vec<&'static str> {
    layout_error_ids()
        .into_iter()
        .chain(crate_own_ids())
        .chain(provider_runtime_ids())
        .collect()
}

/// The ids a catalog defines with a text.
fn ids_with_a_text(source: &str) -> BTreeSet<String> {
    let resource = parser::parse(source).expect("valid Fluent catalog");
    resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => message
                .value
                .filter(|pattern| !pattern.elements.is_empty())
                .map(|_| message.id.name.to_owned()),
            _ => None,
        })
        .collect()
}

/// One localizer per shipped locale, with the ids its catalog defines with a
/// text.
fn localizers() -> Vec<(String, Localizer, BTreeSet<String>)> {
    shipped_locales()
        .iter()
        .map(|locale| {
            let source = manifest::catalog_source(locale)
                .unwrap_or_else(|| panic!("{locale} is a shipped locale"));
            (
                locale.to_string(),
                Localizer::with_locale(locale),
                ids_with_a_text(source),
            )
        })
        .collect()
}

/// The text the localizer resolves for `message`.
///
/// A message with variables needs arguments, so the test fills each one of
/// them with a number. A message without variables is read with
/// [`Localizer::text`], which returns the id itself when no catalog holds it.
fn resolved_text(
    localizer: &Localizer,
    message: &Message,
    variables: Option<&BTreeSet<String>>,
) -> String {
    let Some(names) = variables.filter(|names| !names.is_empty()) else {
        return localizer.text(message.as_str());
    };
    let mut args = FluentArgs::new();
    for name in names {
        args.set(name.as_str(), 1i32);
    }
    localizer.text_with(message.as_str(), &args)
}

/// The plain words the catalog gives `id`, read from the catalog's own pattern and not
/// through the localizer, so a resolution can be compared with its source.
fn catalog_text(source: &str, id: &str) -> String {
    let resource = parser::parse(source).expect("valid Fluent catalog");
    resource
        .body
        .into_iter()
        .find_map(|entry| match entry {
            ast::Entry::Message(message) if message.id.name == id => message.value.map(|pattern| {
                pattern
                    .elements
                    .iter()
                    .map(|element| match element {
                        ast::PatternElement::TextElement { value } => value.to_string(),
                        _ => String::new(),
                    })
                    .collect()
            }),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the catalog defines {id} with a text"))
}

#[test]
fn the_typed_api_refuses_a_dotted_id() {
    assert_eq!(Message::new("ui.tray-state"), Err(MessageIdError::Dotted));
    assert_eq!(Message::new(""), Err(MessageIdError::Empty));
    assert_eq!(Message::new("tray-state"), Err(MessageIdError::UnknownArea));
    assert_eq!(
        Message::new("ui-Tray-State"),
        Err(MessageIdError::InvalidCharacter)
    );
    assert_eq!(
        Message::new("ui-tray-state-that-no-catalog-holds"),
        Err(MessageIdError::Unknown)
    );
    assert!(Message::new("ui-tray-state-on").is_ok());
}

/// The QML engine failure renders each catalog's own words in both of the code's own
/// locales: the C++ side reports the id, and the Rust side resolves it here.
#[test]
fn qml_engine_failure_message_resolves_in_english_and_german() {
    for locale in ["en", "de"] {
        let source = manifest::catalog_source(locale).expect("embedded catalog");
        let resolved = Localizer::with_locale(locale).text(UI_QT_QML_ENGINE_NOT_RUNNING);
        assert_eq!(
            resolved,
            catalog_text(source, UI_QT_QML_ENGINE_NOT_RUNNING),
            "{locale} resolves the failure to its own catalog words"
        );
        assert_ne!(
            resolved, UI_QT_QML_ENGINE_NOT_RUNNING,
            "{locale} resolves it to its id"
        );
    }
}

#[test]
fn every_id_the_code_hands_out_resolves_in_every_shipped_catalog() {
    let english = manifest::catalog_source("en").expect("the English catalog is embedded");
    let variables = variables_by_id(english);
    let localizers = localizers();

    for id in code_referenced_ids() {
        let message =
            Message::new(id).unwrap_or_else(|error| panic!("the code hands out {id}: {error:?}"));
        for (locale, localizer, resolved) in &localizers {
            assert!(
                resolved.contains(id),
                "{locale} does not resolve {id} with a text"
            );
            let text = resolved_text(localizer, &message, variables.get(id));
            assert_ne!(text, id, "{locale} resolves {id} to its own id");
        }
    }
}

#[test]
fn every_id_the_application_may_name_resolves_in_every_shipped_catalog() {
    let english = manifest::catalog_source("en").expect("the English catalog is embedded");
    let variables = variables_by_id(english);
    let localizers = localizers();

    for id in manifest::catalog_ids() {
        let message = Message::new(id.as_str())
            .unwrap_or_else(|error| panic!("the catalog holds {id}: {error:?}"));
        for (locale, localizer, resolved) in &localizers {
            assert!(
                resolved.contains(id),
                "{locale} does not resolve {id} with a text"
            );
            let text = resolved_text(localizer, &message, variables.get(id.as_str()));
            assert_ne!(text, id.as_str(), "{locale} resolves {id} to its own id");
        }
    }
}
