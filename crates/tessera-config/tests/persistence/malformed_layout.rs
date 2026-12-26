// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout the configuration cannot remember because the file holds a malformed
//! value is refused, never mistaken for "nothing changed": every layout setter
//! names the key holding the value, and the value stays in the file as the
//! user wrote it after the session saves.

use tessera_config::{MalformedExtension, WorkspaceLayoutEntry};
use tessera_core::layout::LayoutId;

use super::saved_by_a_session;

const WORKSPACE_FILE: &str =
    "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\ntessera-workspace-layouts: wide\n";
const OUTPUT_FILE: &str = "layouts:\n  - tall\n  - wide\ntessera-output-layouts: column\n";

const LAYOUT_CHANGES: [LayoutId; 3] = [LayoutId::Wide, LayoutId::Tall, LayoutId::Wide];

#[test]
fn a_malformed_workspace_layouts_value_refuses_every_layout_change_and_stays_in_the_file() {
    let refused = Err(MalformedExtension {
        key: "tessera-workspace-layouts",
    });

    let saved = saved_by_a_session(WORKSPACE_FILE, |config| {
        for layout in LAYOUT_CHANGES {
            assert_eq!(config.set_workspace_layout(0, layout), refused);
            assert_eq!(
                config.set_workspace_layout_entry(0, WorkspaceLayoutEntry::plain(layout)),
                refused
            );
        }
    });

    assert_eq!(saved.text(), WORKSPACE_FILE);
}

#[test]
fn a_malformed_output_layouts_value_refuses_every_layout_change_and_stays_in_the_file() {
    let refused = Err(MalformedExtension {
        key: "tessera-output-layouts",
    });

    let saved = saved_by_a_session(OUTPUT_FILE, |config| {
        for layout in LAYOUT_CHANGES {
            assert_eq!(config.set_output_layout("DP-1", layout, None), refused);
        }
    });

    assert_eq!(saved.text(), OUTPUT_FILE);
}
