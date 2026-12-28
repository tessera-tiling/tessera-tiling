// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Areas and windows page of the GTK preferences window: layouts, previews, monitors and areas.
//! One test target, one `mod` per area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_areas -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;
#[path = "../support/test_env.rs"]
mod test_env;

mod artwork_conformance;
mod cards;
mod drag;
mod fixture;
mod keyboard_flow;
mod layout_preview_geometry;
mod moves;
mod obey_align_area;
mod preferences_areas_monitors;
mod rows;
mod segments;
mod selection_bar;
mod window_list_ink;
