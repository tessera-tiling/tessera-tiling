// SPDX-License-Identifier: GPL-3.0-or-later
//! Prototype text parity across the ten shipped locales.
//!
//! The prototype id list ([`PROTOTYPE_IDS`]) names the strings the approved
//! prototype owns. This test fails when any shipped locale lacks one of them,
//! naming the locale and the id. It complements the bidirectional id-set
//! parity test (`catalog_surface_coverage.rs`) by also failing when a
//! prototype id is dropped from the English catalog (and so from every
//! locale).

mod common;

use common::PROTOTYPE_IDS;
use tessera_i18n::{manifest, shipped_locales};

#[test]
fn every_prototype_id_is_defined_in_every_shipped_locale() {
    let locales = shipped_locales();
    for expected in [
        "de", "en", "es", "fr", "it", "ja", "ko", "pt-BR", "ru", "zh-CN",
    ] {
        assert!(
            locales.contains(&expected),
            "shipped_locales() must ship '{expected}'"
        );
    }

    for locale in locales {
        let ids = manifest::message_ids(
            manifest::catalog_source(locale)
                .unwrap_or_else(|| panic!("{locale} catalog is shipped")),
        );
        for id in PROTOTYPE_IDS {
            assert!(
                ids.contains(*id),
                "locale '{locale}' lacks prototype id '{id}'"
            );
        }
    }
}
