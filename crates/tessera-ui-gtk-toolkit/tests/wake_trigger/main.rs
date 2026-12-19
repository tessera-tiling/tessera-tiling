// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The wake trigger test runs alone: it drains the default GLib main context and counts what it
//! dispatches, so it cannot share a process with a test that attaches a source to that
//! context, this is its own binary ("one test per binary").
//!
//! the `x11-bare` live session runs `cargo test -p tessera-ui-gtk-toolkit --test wake_trigger`.

#[path = "../support/plain_application.rs"]
mod plain_application;

mod wake_trigger;
