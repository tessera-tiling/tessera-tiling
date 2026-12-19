// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[cfg(target_os = "linux")]
#[path = "kde_and_x11/kwin_script_absent_daemon.rs"]
mod kwin_script_absent_daemon;
