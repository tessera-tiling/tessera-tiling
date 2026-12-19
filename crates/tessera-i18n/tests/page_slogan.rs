// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts, Shortcuts and Mouse pages carry a functional header
//! description and no slogan.
//!
//! The owner decision (2026-12-03) keeps the description line that matches the
//! prototype `header(title, desc)` and forbids a marketing slogan under the
//! title. This catalog-level half proves, for every shipped locale: the three
//! pages keep their description id, no catalog id is a slogan or subtitle, and
//! the retired Portuguese slogan "Organização sob medida." stays absent. The
//! page-tree half lives in `tessera-ui/tests/page_header_no_slogan.rs`.

use std::collections::BTreeSet;

use tessera_i18n::{manifest, shipped_locales};

/// Ids whose name marks a slogan or subtitle line under a page title.
fn is_slogan_id(id: &str) -> bool {
    ["slogan", "subtitle", "tagline", "strapline"]
        .iter()
        .any(|marker| id.contains(marker))
}

#[test]
fn no_locale_holds_a_page_slogan_and_the_pt_br_slogan_stays_absent() {
    let expected = [
        ("layouts", "ui-header-desc-layouts"),
        ("shortcuts", "ui-header-desc-shortcuts"),
        ("mouse", "ui-header-desc-mouse"),
    ];

    for locale in shipped_locales() {
        let source = manifest::catalog_source(locale)
            .unwrap_or_else(|| panic!("{locale} catalog is shipped"));
        let ids = manifest::message_ids(source);

        for (page, description_id) in expected {
            assert!(
                ids.contains(description_id),
                "{locale} lacks the functional header description of the {page} page ({description_id})"
            );
        }

        let slogans: BTreeSet<&str> = ids
            .iter()
            .map(String::as_str)
            .filter(|id| is_slogan_id(id))
            .collect();
        assert!(slogans.is_empty(), "{locale} holds slogan ids: {slogans:?}");

        assert!(
            !source.contains("Organização sob medida."),
            "{locale} holds the retired slogan \"Organização sob medida.\""
        );
    }
}
