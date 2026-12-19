// SPDX-License-Identifier: GPL-3.0-or-later
//! What this crate's Qt test binaries share of the the live-session harness guard: the
//! `TESSERA_REQUIRE_TOOLS` parser. Safe code only: `tessera-ui-qt` forbids `unsafe`.

/// Whether CI requires `tool` through `TESSERA_REQUIRE_TOOLS`: a missing tool must fail the test,
/// never skip it. The one parser of that variable for the test binaries that share this file.
pub fn tool_required(tool: &str) -> bool {
    tool_listed(std::env::var("TESSERA_REQUIRE_TOOLS").ok().as_deref(), tool)
}

/// Whether `list` (the value of `TESSERA_REQUIRE_TOOLS`: comma-separated tools, or `all`) names `tool`.
fn tool_listed(list: Option<&str>, tool: &str) -> bool {
    list.is_some_and(|list| {
        list.split(',')
            .map(str::trim)
            .any(|t| t == "all" || t == tool)
    })
}
