// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared check of the page tests: every text a page declares is in every shipped catalog.

use std::collections::BTreeMap;

use tessera_i18n::{FluentArgs, Localizer, shipped_locales};

/// The ids a page declares, with the named arguments each one takes (`true`: a count).
pub type TextIds = BTreeMap<String, Vec<(&'static str, bool)>>;

/// Resolves every id of `ids` in every shipped locale: a missing id comes back as itself and a
/// missing catalog entry as an empty text, and both fail.
pub fn assert_every_text_is_in_every_shipped_catalog(ids: &TextIds) {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (id, names) in ids {
            let mut args = FluentArgs::new();
            for (name, is_count) in names {
                if *is_count {
                    args.set(*name, 2_i64);
                } else {
                    args.set(*name, "x");
                }
            }
            let shown = localizer.text_with(id, &args);
            assert!(
                !shown.is_empty() && shown != *id,
                "{locale} lacks {id}: {shown:?}"
            );
        }
    }
}
