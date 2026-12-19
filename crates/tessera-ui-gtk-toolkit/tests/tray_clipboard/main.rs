// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The tray clipboard test runs alone: with the periodic scheduling test in one process the
//! copy callback never arrives, so this is its own binary ("one test per binary").
//!
//! the `x11-bare` live session runs `cargo test -p tessera-ui-gtk --test tray_clipboard`.

#[path = "../support/mod.rs"]
mod support;

mod tray_clipboard;
