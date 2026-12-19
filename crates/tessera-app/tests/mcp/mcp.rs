// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::duplicate_mod)]
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[allow(unused_imports)]
#[cfg(target_os = "linux")]
use tessera_app_test_support::harness::running;
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

#[cfg(target_os = "linux")]
#[path = "mcp/daemon_notifier.rs"]
mod daemon_notifier;
