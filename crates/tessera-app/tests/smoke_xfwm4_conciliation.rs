// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the conciliation reproductions on xfwm4 (`x11` live session). Its own binary: a failed run leaves windows behind that
//! would break the other xfwm4 smokes of the same process.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/conc_live_repro.rs"]
mod conc_live_repro;
