// SPDX-License-Identifier: GPL-3.0-or-later
//! Only macOS has a Dock, so only a text that macOS alone shows names it.

use tessera_i18n::{manifest, shipped_locales};

/// The Dock as the shipped languages write it.
const DOCK: [&str; 2] = ["Dock", "程序坞"];

/// Whether only macOS shows the text `id`, or no system does: a synonym is a word a search takes.
fn may_name_the_dock(id: &str) -> bool {
    id.contains("macos")
        || id == "ui-mouse-native-tiling-warning"
        || id.starts_with("ui-search-synonym-")
}

#[test]
fn only_texts_of_macos_name_the_dock() {
    for locale in shipped_locales() {
        let source = manifest::catalog_source(locale)
            .unwrap_or_else(|| panic!("{locale} catalog is shipped"));
        let mut id = "";
        for line in source.lines().filter(|line| !line.starts_with('#')) {
            // A line that starts a message; the other lines of its text are indented.
            if !line.starts_with(' ')
                && let Some((name, _)) = line.split_once(" =")
            {
                id = name;
            }
            assert!(
                may_name_the_dock(id) || !DOCK.iter().any(|dock| line.contains(dock)),
                "{locale}: {id} names the Dock: {line}"
            );
        }
    }
}
