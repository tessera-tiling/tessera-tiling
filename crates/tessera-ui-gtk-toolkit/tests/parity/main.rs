// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! UI parity inventory for the GTK providers: what the window built from the
//! neutral model shows in every compiled look and shipped locale.
//!
//! The neutral model declares the sections once (`SECTIONS`); these files prove
//! that the window has every section, every searchable control, one working
//! command per section and a visible, localized rejection that keeps the
//! window and the confirmed state.
//!
//! Run under the virtual display: the `x11` live session runs `cargo test -p
//! tessera-ui-gtk --test parity -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

mod controls;
mod controls_table;
mod dispatch;
mod edits;
mod kinds;
mod session;
mod table_checks;
