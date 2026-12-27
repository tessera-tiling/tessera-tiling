// SPDX-License-Identifier: GPL-3.0-or-later
//! The anchors of the Shortcuts page, the names a search and a provider's native controls
//! answer to. The tree the page builds names the rows with them; a library looks one up
//! instead of repeating the prefixes.

use crate::preferences::sections::ShortcutFilter;
use crate::toolkit::id::NodeId;

/// The anchor of the search field of the page.
pub const SEARCH_ANCHOR: &str = "shortcuts.command";

/// The anchor of the heading of the base combinations: it is not a shortcut row, so the
/// filter and the count of shortcuts leave it out.
pub const BASES_ANCHOR: &str = "shortcuts.modifier-group";

/// The anchor prefix of a shortcut row (`shortcuts.<action id>`).
pub const SHORTCUT_PREFIX: &str = "shortcuts.";

/// The search anchor of a shortcut row of the command `command`.
pub fn command_anchor(command: &str) -> String {
    format!("{SHORTCUT_PREFIX}{command}")
}

/// The command a shortcut row anchor names; `None` for an anchor that is not one.
pub fn anchor_command(anchor: &str) -> Option<&str> {
    anchor.strip_prefix(SHORTCUT_PREFIX)
}

/// Whether the row anchored at `anchor` is a shortcut row, recorded with a key capture
/// instead of typed (the heading of the base combinations is not).
pub fn is_shortcut_anchor(anchor: &str) -> bool {
    anchor.starts_with(SHORTCUT_PREFIX)
        && anchor != BASES_ANCHOR
        && !anchor.starts_with(&format!("{BASES_ANCHOR}."))
}

/// The search anchor of the box of the modifier `key` of the base combination `number`
/// (`shortcuts.modifier-group.2.control`).
pub fn base_key_anchor(number: u8, key: &str) -> String {
    format!("{BASES_ANCHOR}.{number}.{key}")
}

/// The key boxes in the page's base-combination order.
pub fn base_key_anchors(page: &NodeId) -> impl Iterator<Item = (String, NodeId)> + '_ {
    (1..=crate::preferences::BASE_GROUP_COUNT).flat_map(move |number| {
        tessera_i18n::BASE_KEYS
            .into_iter()
            .map(move |(key, _)| (base_key_anchor(number, key), base_key_id(page, number, key)))
    })
}

/// The name of the chip that selects `filter` on the page.
pub const fn filter_key(filter: ShortcutFilter) -> &'static str {
    match filter {
        ShortcutFilter::Primary => "primary",
        ShortcutFilter::All => "all",
        ShortcutFilter::Conflicts => "conflicts",
        ShortcutFilter::Subject(crate::preferences::sections::ShortcutSubject::Layouts) => {
            "layouts"
        }
        ShortcutFilter::Subject(crate::preferences::sections::ShortcutSubject::Windows) => {
            "windows"
        }
        ShortcutFilter::Subject(crate::preferences::sections::ShortcutSubject::Monitors) => {
            "monitors"
        }
        ShortcutFilter::Subject(crate::preferences::sections::ShortcutSubject::Areas) => "areas",
        ShortcutFilter::Subject(crate::preferences::sections::ShortcutSubject::Session) => {
            "session"
        }
    }
}

/// The search anchor of the chip that selects `filter`.
pub fn chip_anchor(filter: ShortcutFilter) -> String {
    format!("shortcuts.filter.choice.{}", filter_key(filter))
}

/// The anchor of the filter chip `id` inside the page under `page`, as the tree builds it.
pub fn chip_id(page: &NodeId, id: &str) -> NodeId {
    filter_row_id(page).child("filters").keyed("chip", id)
}

/// The line that holds the search field and the filter chips of the page under `page`.
pub fn filter_row_id(page: &NodeId) -> NodeId {
    page.child("filter-row")
}

/// The anchor of the search field of the page under `page`, as the tree builds it.
pub fn search_id(page: &NodeId) -> NodeId {
    filter_row_id(page).child("search")
}

/// The anchor of the toggle that opens the base combinations of the page under `page`, as
/// the tree builds it.
pub fn bases_toggle_id(page: &NodeId) -> NodeId {
    page.child("bases").child("toggle")
}

/// The anchor of the box of the modifier `key` of the base combination `number` of the page
/// under `page`, as the tree builds it.
pub fn base_key_id(page: &NodeId, number: u8, key: &str) -> NodeId {
    page.child("bases")
        .keyed("group", number.to_string())
        .child("keys")
        .keyed("key", key)
}

/// The anchor of the row of `command` of the page under `page`, as the tree builds it.
pub fn row_id(page: &NodeId, command: &str) -> NodeId {
    page.child("list").keyed("row", command)
}

/// The recorder of `command` of the page under `page`, as the tree builds it: in the line of
/// controls at the end of the row.
pub fn recorder_id(page: &NodeId, command: &str) -> NodeId {
    row_id(page, command).child("controls").child("recorder")
}
