// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless coverage for the preferences navigation shell and its local search.
//!
//! The sidebar, the search field, and the six section bodies are GTK widgets,
//! so building them needs a display. Everything they decide — which sections
//! exist, what the search matches, which control a hit belongs to, and where a
//! selection lands — lives in plain functions that run here without GTK.

use std::collections::BTreeSet;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::PreferenceTab;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{
    NavGroup, SECTIONS, SearchEntry, SearchIndex, SearchMatch, SectionAnchors, SectionId,
    build_search_index, navigation_result_label,
};

mod navigation_sections;
mod search_entries;
mod search_ranking_and_folding;
mod support;

use support::*;
