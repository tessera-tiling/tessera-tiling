// SPDX-License-Identifier: GPL-3.0-or-later
//! Message-id, variable and translation parity between `en` and every catalog.

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::{ast, parser};
use tessera_i18n::manifest::{self, catalog_ids};

use super::borrowed_text::borrowed_text_keys;
use super::common::{naming_violation, variables_by_id};
use super::{SHARED_TEXT_KEYS, text_by_id, translations};

#[test]
fn a_placeholder_swapped_between_value_and_attribute_is_detected() {
    let english = "ui-sample = Value { $first }\n    .label = Label { $second }\n";
    let portuguese = "ui-sample = Value { $second }\n    .label = Label { $first }\n";

    assert_ne!(
        variables_by_id(english),
        variables_by_id(portuguese),
        "a placeholder moved between a value and an attribute must break parity"
    );
}

#[test]
fn every_locale_has_every_english_message_with_identical_variables() {
    let english =
        variables_by_id(manifest::catalog_source("en").expect("English catalog is shipped"));
    for locale in translations() {
        let translated = variables_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        assert_eq!(
            translated, english,
            "{locale} message ids or Fluent variables differ from en"
        );
    }
}
fn extract_catalog_keys_and_values(source: &str) -> BTreeMap<String, bool> {
    let resource = parser::parse(source).expect("valid Fluent catalog");
    resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => {
                let has_value = message
                    .value
                    .as_ref()
                    .is_some_and(|pattern| !pattern.elements.is_empty());
                let has_attrs = !message.attributes.is_empty();
                Some((message.id.name.to_owned(), has_value || has_attrs))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn every_message_is_actually_translated() {
    let english = text_by_id(manifest::catalog_source("en").expect("English catalog is shipped"));
    for locale in translations() {
        let translated = text_by_id(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        let borrowed = borrowed_text_keys(locale);

        let untranslated: Vec<_> = english
            .iter()
            .filter(|(id, en_text)| {
                translated.get(*id) == Some(*en_text)
                    && !SHARED_TEXT_KEYS.contains(&id.as_str())
                    && !borrowed.contains(&id.as_str())
            })
            .map(|(id, _)| id.clone())
            .collect();

        assert!(
            untranslated.is_empty(),
            "{locale} messages that repeat the English text instead of translating it: {untranslated:?}"
        );
    }
}

#[test]
fn exact_bidirectional_parity_between_en_and_every_catalog() {
    let en_catalog = extract_catalog_keys_and_values(
        manifest::catalog_source("en").expect("English catalog is shipped"),
    );
    let en_keys: BTreeSet<_> = en_catalog.keys().cloned().collect();
    for (key, has_content) in &en_catalog {
        assert!(
            *has_content,
            "key '{key}' in en has an empty message value without attributes"
        );
    }

    for locale in translations() {
        let catalog = extract_catalog_keys_and_values(
            manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} is shipped")),
        );
        let keys: BTreeSet<_> = catalog.keys().cloned().collect();

        let missing: Vec<_> = en_keys.difference(&keys).cloned().collect();
        let extra: Vec<_> = keys.difference(&en_keys).cloned().collect();
        assert!(
            missing.is_empty(),
            "keys present in en but missing in the {locale} catalog: {missing:?}"
        );
        assert!(
            extra.is_empty(),
            "keys present in {locale} but missing in the en catalog: {extra:?}"
        );

        for (key, has_content) in &catalog {
            assert!(
                *has_content,
                "key '{key}' in {locale} has an empty message value without attributes"
            );
        }
    }
}

#[test]
fn every_catalog_id_follows_the_naming_rule() {
    let violations: Vec<String> = catalog_ids()
        .iter()
        .filter_map(|id| naming_violation(id).map(|why| format!("{id}: {why}")))
        .collect();
    assert!(violations.is_empty(), "{violations:#?}");
}
