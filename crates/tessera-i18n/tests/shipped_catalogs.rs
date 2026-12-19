// SPDX-License-Identifier: GPL-3.0-or-later
//! Shipped catalogs are embedded faithfully.

use std::path::Path;

use tessera_i18n::{manifest, shipped_locales};

/// The embedded catalog of `locale`, as the binary carries it.
fn catalog_text(locale: &str) -> &'static str {
    manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} has no embedded catalog"))
}

#[test]
fn every_embedded_catalog_matches_its_source_file() {
    for locale in shipped_locales() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("i18n")
            .join(locale)
            .join("tessera.ftl");
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(
            catalog_text(locale),
            source,
            "the embedded {locale} catalog is not the source file"
        );
    }
}
