// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The GTK runtime without a window of its own: the startup failure and the icon.
//! One test target, one `mod` per area.
//!
//! the `x11-bare` live session runs `cargo test -p tessera-ui-gtk-toolkit --test runtime_headless -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

#[path = "../support/plain_application.rs"]
mod plain_application;

mod app_icon;
mod icon_asset;
mod startup_failure;
mod wake_eof;
