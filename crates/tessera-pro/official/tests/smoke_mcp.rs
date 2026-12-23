// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]
//! Tier 4: the MCP server of the official build through a real X display (`x11` live session). Every test is `#[ignore]`d and guarded by the live-session harness.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

#[cfg(target_os = "linux")]
#[path = "smoke_mcp/mcp_xvfb_smoke.rs"]
mod mcp_xvfb_smoke;
