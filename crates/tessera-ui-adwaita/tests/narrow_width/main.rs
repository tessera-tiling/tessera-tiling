// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The libadwaita preferences window at the narrow widths, in every shipped catalog: one test
//! target, one fixture (`fixture::open_at`) for the window each module opens.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width -- --test-threads=1`.

#[path = "../narrow_width/room.rs"]
mod room;
#[path = "../support/narrow_width.rs"]
mod support;
use support::test_env;

mod about_copy_button;
mod combo_value_narrow_height;
mod dark_page_margins;
mod fixture;
mod header_title_narrow;
mod language_combo_value;
mod open_without_ring;
mod row_dropdown_weight;
mod row_gap;
