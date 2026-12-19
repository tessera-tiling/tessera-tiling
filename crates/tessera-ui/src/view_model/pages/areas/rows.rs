// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;

use super::AreaWindow;
use crate::preferences::OpenWindowRow;

/// The windows the page lists, and the letter the thumbnail of their card
/// draws for each of them.
pub(super) fn windows_of(
    rows: &[OpenWindowRow],
) -> (
    Vec<AreaWindow>,
    BTreeMap<tessera_core::layout::WindowId, String>,
) {
    let mut windows = Vec::new();
    let mut initials = BTreeMap::new();
    for row in rows {
        let Some(placement) = row.placement else {
            continue;
        };
        initials.insert(placement.window, initial_of(row));
        windows.push(AreaWindow {
            window: placement.window,
            app: row.app.clone(),
            app_name: row.known_name().to_owned(),
            title: row.title.clone(),
            area: placement.area,
            state: placement.state,
            main_pane: placement.main_pane,
            sticky: placement.sticky,
            scratchpad: placement.scratchpad,
            zoomed: placement.zoomed,
            output: placement.output,
        });
    }
    (windows, initials)
}

/// The letter the thumbnail of a card draws for a window: the first letter of
/// the name the user knows the application by, [`NO_INITIAL`] when it has none.
pub(super) fn initial_of(row: &OpenWindowRow) -> String {
    row.known_name().chars().next().map_or_else(
        || NO_INITIAL.to_owned(),
        |first| first.to_uppercase().collect(),
    )
}

/// The letter of a window whose application has no name and no id.
pub(super) const NO_INITIAL: &str = "?";

pub(super) fn matches_query(window: &AreaWindow, needle: &str) -> bool {
    needle.is_empty()
        || window.app.to_lowercase().contains(needle)
        || window
            .title
            .as_deref()
            .is_some_and(|title| title.to_lowercase().contains(needle))
}
