// SPDX-License-Identifier: GPL-3.0-or-later
//! The main pane stored with a workspace's area is read back by the next
//! session. (A session that stores nothing leaves the file byte for byte as it
//! was: `comment_preservation.rs`.)

use tessera_config::WorkspaceLayoutEntry;
use tessera_core::layout::LayoutId;

use super::saved_by_a_session;

const FILE: &str = "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n";

#[test]
fn a_main_pane_stored_with_the_area_is_read_back_by_the_next_session() {
    let saved = saved_by_a_session(FILE, |config| {
        let entry = WorkspaceLayoutEntry {
            layout: LayoutId::Tall,
            main_pane_ratio: Some(0.7),
            main_pane_count: Some(2),
            custom: None,
        };
        assert!(config.set_workspace_layout_entry(0, entry).unwrap());
    });

    let (reloaded, diagnostics) = saved.reloaded();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let entry = &reloaded.workspace_layout_entries()[&0];
    assert_eq!(entry.main_pane_ratio, Some(0.7));
    assert_eq!(entry.main_pane_count, Some(2));
}
