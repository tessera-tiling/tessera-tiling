// SPDX-License-Identifier: GPL-3.0-or-later
//! The state words the Windows About folds append to their accessible name exist in every
//! shipped locale, and differ from each other.

use tessera_i18n::{manifest, shipped_locales};

#[test]
fn the_fold_state_messages_exist_and_differ_in_every_shipped_locale() {
    for locale in shipped_locales() {
        let source = manifest::catalog_source(locale)
            .unwrap_or_else(|| panic!("{locale} has no embedded catalog"));
        let ids = manifest::message_ids(source);
        let value = |id: &str| {
            assert!(ids.contains(id), "{locale}: {id}");
            source
                .lines()
                .find_map(|line| line.strip_prefix(id)?.strip_prefix(" = "))
                .unwrap_or_else(|| panic!("{locale}: no value for {id}"))
                .to_string()
        };
        let (expanded, collapsed) = (
            value("ui-about-fold-expanded"),
            value("ui-about-fold-collapsed"),
        );
        assert!(!expanded.is_empty(), "{locale}");
        assert_ne!(expanded, collapsed, "{locale}");
    }
}
