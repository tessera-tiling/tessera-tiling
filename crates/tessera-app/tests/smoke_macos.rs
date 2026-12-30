// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! Tier 4: the preferences page against real virtual displays on a macOS desktop (needs
//! `TESSERA_DISPLAY_LIVE=1` and `TESSERA_VDISPLAY_BIN`). Every test is `#[ignore]`d.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[path = "smoke_macos/macos_monitor_hotplug_live.rs"]
mod macos_monitor_hotplug_live;
