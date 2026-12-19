// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure grouping of inspected windows by application, for `debug apps`.
//!
//! No I/O and no window-system knowledge: an adapter hands over the facts it
//! read, every backend gets the same grouping.

use std::collections::BTreeMap;

/// Application name used for windows that publish no application class.
pub const UNKNOWN_APP: &str = "<unknown>";

/// One application (windows sharing an application name) as `tessera debug apps` reports it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDebugInfo {
    /// Stable application key, lowercased; empty when unknown.
    pub id: String,
    /// Display name: the application name, or [`UNKNOWN_APP`].
    pub name: String,
    /// Number of windows in the group; equals `windows.len`.
    pub window_count: usize,
    /// Window ids of the group, in inspection order.
    pub windows: Vec<u64>,
}

/// Groups `(window id, application key, display name)` entries by application
/// key, ordered by that key. The group shows the display name of its first
/// entry; adapters without a localized name pass the key twice.
pub fn group_apps<'a>(
    entries: impl IntoIterator<Item = (u64, &'a str, &'a str)>,
) -> Vec<AppDebugInfo> {
    let mut groups: BTreeMap<&str, (&str, Vec<u64>)> = BTreeMap::new();
    for (id, key, name) in entries {
        groups
            .entry(key)
            .or_insert_with(|| (name, Vec::new()))
            .1
            .push(id);
    }
    groups
        .into_iter()
        .map(|(key, (name, windows))| AppDebugInfo {
            id: key.to_lowercase(),
            name: if name.is_empty() {
                UNKNOWN_APP.to_owned()
            } else {
                name.to_owned()
            },
            window_count: windows.len(),
            windows,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_key_in_key_order_with_first_display_name() {
        let apps = group_apps([
            (3, "Zed", "Zed"),
            (1, "Files", "Dateien"),
            (2, "Files", "Files"),
            (4, "", ""),
        ]);
        assert_eq!(
            apps,
            vec![
                AppDebugInfo {
                    id: String::new(),
                    name: UNKNOWN_APP.to_owned(),
                    window_count: 1,
                    windows: vec![4],
                },
                AppDebugInfo {
                    id: "files".to_owned(),
                    name: "Dateien".to_owned(),
                    window_count: 2,
                    windows: vec![1, 2],
                },
                AppDebugInfo {
                    id: "zed".to_owned(),
                    name: "Zed".to_owned(),
                    window_count: 1,
                    windows: vec![3],
                },
            ]
        );
        assert!(group_apps([]).is_empty());
    }
}
