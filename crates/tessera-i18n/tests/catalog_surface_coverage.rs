// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog surface coverage across all shipped locales.
//!
//! Ensures every shipped locale defines the exact same set of message ids as
//! the `en` catalog, so a new message id (such as an `AppError` id) missing in
//! any locale fails immediately.

use std::collections::BTreeSet;

use fluent_syntax::{ast, parser};
use tessera_i18n::{manifest, shipped_locales};

fn message_ids_for(locale: &str) -> BTreeSet<String> {
    let source =
        manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} catalog is shipped"));
    let resource = parser::parse(source).expect("valid Fluent catalog");
    resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => Some(message.id.name.to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn every_shipped_locale_covers_every_english_catalog_id() {
    let locales = shipped_locales();
    assert!(
        locales.contains(&"en"),
        "shipped_locales() must include the baseline 'en' locale"
    );

    let en_ids = message_ids_for("en");
    assert!(
        !en_ids.is_empty(),
        "baseline 'en' catalog must not be empty"
    );

    for locale in locales {
        if locale == "en" {
            continue;
        }
        let locale_ids = message_ids_for(locale);
        let missing: Vec<&str> = en_ids.difference(&locale_ids).map(String::as_str).collect();
        let extra: Vec<&str> = locale_ids.difference(&en_ids).map(String::as_str).collect();

        assert!(
            missing.is_empty() && extra.is_empty(),
            "catalog id mismatch for locale '{locale}': missing={missing:?}, extra={extra:?}"
        );
    }
}

#[test]
fn generated_messages_cover_reference_catalog() {
    let generated: BTreeSet<_> = tessera_i18n::ids::ALL
        .iter()
        .map(|message| message.as_str().to_owned())
        .collect();
    assert_eq!(generated, message_ids_for("en"));
}
