// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The libadwaita look beside the plain GTK look: the widget inventory both draw, the paintable
//! snapshots they agree on, and the debug and HUD parity in every shipped locale.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test parity -- --test-threads=1`.

#[path = "../narrow_width/room.rs"]
mod room;
#[path = "../support/parity.rs"]
mod support;

mod app_glyph;
mod artwork_conformance;
mod gtk_looks_paintable_snapshots;
mod hud_locale_and_debug;
mod hud_probe;
mod obey_core;
mod paintable_snapshots;
mod peer_factory;
mod probe;
mod rows_conform;
mod search_and_shortcuts;
mod symbol_raster;
mod ui_inventory;
mod widget_looks;
