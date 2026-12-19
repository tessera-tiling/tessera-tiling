// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The workspace layouts as the session keeps them: the per-workspace
//! preference, what reaches the configuration file, and the Layouts tab's
//! workspace controls across a restart.

use tessera_app_test_support::harness as common;
mod fixture;
mod flag;
mod persistence;
mod preferences;
mod preferences_persistence;
