// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) fn english() -> Localizer {
    Localizer::with_locale("en")
}

pub(crate) fn portuguese() -> Localizer {
    Localizer::with_locale("pt-BR")
}

pub(crate) fn ranked(index: &SearchIndex, query: &str) -> Vec<String> {
    index
        .search(query)
        .into_iter()
        .map(|hit| hit.entry.key)
        .collect()
}
