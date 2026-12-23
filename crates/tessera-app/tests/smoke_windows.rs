// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "windows")]
//! Tier 4: the real `tessera` binary on an interactive Windows desktop. Every test is `#[ignore]`d and guarded by the live-session harness.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[path = "../../windows_live.rs"]
mod windows_live;

#[path = "smoke_windows/windows_drag_retile_live.rs"]
mod windows_drag_retile_live;
#[path = "smoke_windows/windows_multi_output_live.rs"]
mod windows_multi_output_live;

#[path = "smoke_windows/windows_first_start_live.rs"]
mod windows_first_start_live;

#[path = "smoke_windows/windows_notice_live.rs"]
mod windows_notice_live;
