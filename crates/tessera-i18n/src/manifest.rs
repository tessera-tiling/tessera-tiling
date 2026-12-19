// SPDX-License-Identifier: GPL-3.0-or-later
//! Fluent catalog manifest and message ID parsing.
//!
//! Provides parsing of Fluent catalog files into message ID sets and validation
//! of static UI message ID lists against the canonical catalog manifest.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::LazyLock;

use fluent_syntax::parser;

/// The embedded catalog of `locale`, or `None` when this build ships none.
///
/// The catalogs come from the tree that [`crate::shipped_locales`] lists, so a
/// new catalog directory needs no change here.
pub fn catalog_source(locale: &str) -> Option<&'static str> {
    let file = super::Localizations::get(&format!("{locale}/{}", super::CATALOG_FILE))?;
    match file.data {
        Cow::Borrowed(bytes) => std::str::from_utf8(bytes).ok(),
        // rust-embed borrows embedded bytes, so an owned copy never reaches here.
        Cow::Owned(_) => None,
    }
}

/// Extracts all top-level message identifiers from a Fluent catalog source string.
///
/// Continuation lines in multiline messages (even if containing `=`) are properly
/// ignored by the Fluent AST parser and not mistaken for message keys.
pub fn message_ids(ftl: &str) -> BTreeSet<String> {
    let resource = parser::parse(ftl).expect("valid Fluent catalog");
    resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            fluent_syntax::ast::Entry::Message(message) => Some(message.id.name.to_owned()),
            _ => None,
        })
        .collect()
}

/// The set of all message identifiers defined in the default English catalog,
/// parsed on first use.
pub fn catalog_ids() -> &'static BTreeSet<String> {
    static IDS: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        message_ids(catalog_source("en").expect("the English catalog is embedded"))
    });
    &IDS
}

/// Every catalog id, interned so callers can keep the `'static` references
/// their existing lists used.
///
/// Each id is leaked exactly once for the life of the process, mirroring the
/// locale list in the crate root; the leak is bounded by the catalog size
/// and does not grow with requests.
fn interned_catalog_ids() -> &'static [&'static str] {
    static IDS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
        catalog_ids()
            .iter()
            .map(|id| Box::leak(id.clone().into_boxed_str()) as &'static str)
            .collect()
    });
    &IDS
}

/// Every catalog id starting with `prefix`, sorted, as `'static` references.
///
/// This is how a presentation crate derives its id manifest from the catalog
/// instead of repeating the ids in a hand-written list that drifts behind.
pub fn catalog_ids_with_prefix(prefix: &str) -> Vec<&'static str> {
    interned_catalog_ids()
        .iter()
        .copied()
        .filter(|id| id.starts_with(prefix))
        .collect()
}

/// Validates that all given IDs exist in the catalog manifest.
///
/// Returns `Ok(())` if every ID is present, or `Err(missing)` with the list of missing IDs.
pub fn validate_ids<'a>(ids: &[&'a str]) -> Result<(), Vec<&'a str>> {
    let manifest = catalog_ids();
    let missing: Vec<&'a str> = ids
        .iter()
        .copied()
        .filter(|id| !manifest.contains(*id))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}
