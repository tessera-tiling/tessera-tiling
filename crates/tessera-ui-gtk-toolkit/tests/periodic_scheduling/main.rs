// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The periodic scheduling test runs alone: with the wake trigger or the tray clipboard test in
//! one process it hangs, so this is its own binary ("one test per binary").
//!
//! the `x11-bare` live session runs `cargo test -p tessera-ui-gtk-toolkit --test periodic_scheduling`.

#[path = "../support/mod.rs"]
mod support;

#[path = "../support/plain_application.rs"]
mod plain_application;

mod periodic_scheduling;
