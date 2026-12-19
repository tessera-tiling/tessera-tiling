// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog discovery for `tessera-i18n`.
//!
//! The catalog tree is the source of truth for the shipped locales: adding a
//! language is a matter of adding its catalog directory, with no Rust change.

use std::path::{Path, PathBuf};

use tessera_i18n::shipped_locales;

/// The catalog directory of this crate, as laid out by the i18n decision.
fn catalog_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n")
}

#[test]
fn the_shipped_locales_come_from_the_catalog_tree() {
    let locales = shipped_locales();

    assert!(locales.contains(&"en"), "the fallback locale is shipped");
    assert!(
        locales.contains(&"pt-BR"),
        "the Portuguese catalog is shipped"
    );

    for locale in locales {
        assert!(
            catalog_root().join(locale).join("tessera.ftl").is_file(),
            "shipped locale {locale} has no catalog directory"
        );
    }
}

#[test]
fn a_language_without_a_catalog_directory_is_not_shipped() {
    let locales = shipped_locales();

    assert!(!locales.is_empty());
    assert!(!locales.contains(&"xx"));
}
