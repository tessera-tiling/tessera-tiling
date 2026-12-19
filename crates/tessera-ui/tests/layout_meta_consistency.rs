// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI layout tables derive from the core `LAYOUT_META` table.

use std::collections::HashSet;

use tessera_core::layout::{LAYOUT_META, LayoutId};
use tessera_ui::preferences::{LAYOUT_ENTRIES, layout_preview_slug};
use tessera_ui::tray;

#[test]
fn ui_entries_cover_every_layout_and_follow_the_preview_slug() {
    let ids: HashSet<LayoutId> = LAYOUT_ENTRIES.iter().map(|entry| entry.id).collect();
    assert_eq!(ids.len(), LAYOUT_META.len());

    for entry in LAYOUT_ENTRIES {
        let slug = layout_preview_slug(entry.id);
        assert_eq!(entry.action, format!("layout-{slug}"));
        assert_eq!(entry.message.as_str(), format!("ui-layout-{slug}"));
        assert_eq!(tray::layout_message(entry.id), entry.message);
    }
}

#[test]
fn layout_entry_matches_layout_id_discriminant_order() {
    for (idx, &id) in LayoutId::ALL.iter().enumerate() {
        assert_eq!(id as usize, idx);
        assert_eq!(tessera_ui::preferences::layout_entry(id).id, id);
    }
}
