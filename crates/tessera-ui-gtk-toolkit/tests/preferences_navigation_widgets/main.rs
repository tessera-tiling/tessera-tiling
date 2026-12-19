// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget-level checks of the preferences navigation shell; GTK builds only on Linux.
#![cfg(target_os = "linux")]

#[path = "../support/mod.rs"]
mod support;

mod linux;
