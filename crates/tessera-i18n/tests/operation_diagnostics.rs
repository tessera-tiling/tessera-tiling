// SPDX-License-Identifier: GPL-3.0-or-later
use fluent_syntax::{ast, parser};
use tessera_i18n::{Localizer, manifest, shipped_locales};

mod common;

use common::expression_variables as collect_variables;

const OPERATION_DIAGNOSTIC_IDS: &[&str] = &[
    "error-app-backend-capability-unavailable",
    "error-app-backend-missing-operation",
    "error-app-unsupported-permission-required",
    "error-app-unsupported-no-public-workspace-api",
    "error-app-unsupported-no-public-maximize-api",
    "error-app-operation-permission-required",
    "error-app-operation-request-failed",
    "error-app-operation-confirmation-timeout",
    "error-app-operation-incomplete-observation",
    "error-app-operation-superseded",
    "error-app-operation-external-change",
    "error-app-operation-decorations-refused",
    "error-app-operation-window-fullscreen",
    "error-app-operation-window-fixed",
    "error-app-operation-extension-disabled",
    "error-app-operation-stale-epoch",
    "error-app-operation-window-not-found",
    "error-app-operation-workspace-not-found",
    "log-warning-events-session-invalidated",
];

fn message_details(
    ftl: &str,
) -> std::collections::BTreeMap<String, (String, std::collections::BTreeSet<String>)> {
    parser::parse(ftl)
        .expect("valid Fluent catalog")
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => {
                let mut variables = std::collections::BTreeSet::new();
                let mut text = String::new();
                if let Some(value) = &message.value {
                    for element in &value.elements {
                        match element {
                            ast::PatternElement::TextElement { value } => text.push_str(value),
                            ast::PatternElement::Placeable { expression } => {
                                collect_variables(expression, &mut variables);
                                text.push_str("{placeable}");
                            }
                        }
                    }
                }
                for attribute in &message.attributes {
                    for element in &attribute.value.elements {
                        match element {
                            ast::PatternElement::TextElement { value } => {
                                text.push('\n');
                                text.push_str(value);
                            }
                            ast::PatternElement::Placeable { expression } => {
                                collect_variables(expression, &mut variables);
                            }
                        }
                    }
                }
                Some((message.id.name.to_owned(), (text, variables)))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn operation_diagnostic_messages_exist_and_are_translated_in_every_shipped_locale() {
    let locales = shipped_locales();
    assert!(locales.contains(&"en") && locales.contains(&"pt-BR"));
    let english = message_details(manifest::catalog_source("en").expect("English catalog"));
    let portuguese =
        message_details(manifest::catalog_source("pt-BR").expect("Portuguese catalog"));

    let english_localizer = Localizer::with_locale("en");
    for locale in locales {
        let source = manifest::catalog_source(locale).expect("shipped catalog source");
        let messages = message_details(source);
        let localizer = Localizer::with_locale(locale);
        for &id in OPERATION_DIAGNOSTIC_IDS {
            let (text, variables) = messages
                .get(id)
                .unwrap_or_else(|| panic!("{locale} lacks {id}"));
            let (_, english_variables) = english
                .get(id)
                .unwrap_or_else(|| panic!("English catalog lacks {id}"));
            assert!(!text.trim().is_empty(), "{locale} has empty message {id}");
            let resolved = localizer.text(id);
            assert_ne!(resolved, id, "{locale} resolves {id} as missing");
            assert!(
                !resolved.trim().is_empty(),
                "{locale} resolves {id} to empty text"
            );
            assert_eq!(
                variables, english_variables,
                "{locale} names different variables in {id}"
            );
            // The catalog check above only proves the text is written down;
            // this proves the Localizer serves it instead of the English
            // fallback a missing translation would silently resolve to.
            if locale != "en" {
                assert_ne!(
                    resolved,
                    english_localizer.text(id),
                    "{locale} resolves {id} to the English text"
                );
            }
        }
    }

    for &id in OPERATION_DIAGNOSTIC_IDS {
        let (english_text, _) = english.get(id).unwrap_or_else(|| panic!("en lacks {id}"));
        let (portuguese_text, _) = portuguese
            .get(id)
            .unwrap_or_else(|| panic!("pt-BR lacks {id}"));
        assert_ne!(
            english_text, portuguese_text,
            "{id} has identical English and Portuguese text"
        );
    }
}

#[test]
fn operation_diagnostic_ids_follow_the_naming_rule() {
    for &id in OPERATION_DIAGNOSTIC_IDS {
        common::assert_id_naming(id);
    }
}
