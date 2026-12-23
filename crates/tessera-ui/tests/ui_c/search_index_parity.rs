// SPDX-License-Identifier: GPL-3.0-or-later
//! The search index covers every section in every locale. Moved from the Linux-only GTK binary.

use std::collections::BTreeSet;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::{SectionId, build_search_index};

/// The index is non-empty in every section and locale, holds the same keys in
/// every locale, and finds each control by its own label.
#[test]
fn search_index_covers_every_section_in_every_locale() {
    let mut keys_by_locale = Vec::new();
    for locale in shipped_locales() {
        let index = build_search_index(&Localizer::with_locale(locale));
        assert!(!index.entries().is_empty(), "{locale}: index is empty");
        for section in SectionId::all().iter().copied() {
            assert!(
                !index.entries_for(section).is_empty(),
                "{locale}: {section:?} has no searchable control"
            );
        }
        for entry in index.entries() {
            assert!(!entry.label.trim().is_empty(), "{locale}: {}", entry.key);
            // Against the entry alone: the eight-result cap may list earlier rows first.
            assert!(
                !tessera_ui::SearchIndex::new(vec![entry.clone()])
                    .search(&entry.label)
                    .is_empty(),
                "{locale}: {:?} does not find {}",
                entry.label,
                entry.key
            );
        }
        keys_by_locale.push((
            locale,
            index
                .entries()
                .iter()
                .map(|entry| entry.key.clone())
                .collect::<BTreeSet<_>>(),
        ));
    }
    let (first_locale, first) = &keys_by_locale[0];
    for (locale, keys) in &keys_by_locale[1..] {
        assert_eq!(keys, first, "{locale} and {first_locale} index other keys");
    }
}
