// SPDX-License-Identifier: GPL-3.0-or-later
//! The configuration texts the workspace-layout tests start from, and the
//! readers of what the session wrote to the file.

use tessera_config::load_config;
use tessera_core::layout::LayoutId;

use crate::workspace_layouts::common::Fixture;

pub(crate) const PER_WORKSPACE: &str =
    "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n";
pub(crate) const SHARED_CYCLE: &str = "layouts:\n  - tall\n  - wide\n  - grid\n";

/// The layouts the file stores per workspace, as `load_config` reads them.
pub(crate) fn stored_layouts(fx: &Fixture) -> std::collections::BTreeMap<u32, LayoutId> {
    load_config(&fx.config).unwrap().0.workspace_layouts()
}

/// The ratio written for the active workspace.
pub(crate) fn saved_ratio(config: &std::path::Path) -> Option<f64> {
    let (saved, _) = load_config(config).unwrap();
    saved
        .workspace_layout_entries()
        .get(&0)
        .and_then(|entry| entry.main_pane_ratio)
}

pub(crate) use crate::workspace_layouts::common::per_output_layouts;
