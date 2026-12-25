// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Section navigation and accessibility of the GTK preferences window.
//! One test target, one `mod` per area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_navigation -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;
#[path = "../support/test_env.rs"]
mod test_env;

mod a11y_headings_and_labelled_by;
mod a11y_keyboard_navigation_sections;
mod a11y_nav_label_truncation;
mod a11y_nav_rows_single_focus_stop;
mod nav_badge;
mod nav_banner;
mod nav_group_header_shows_without_critical;
mod nav_search_parity;
mod page_switch_scroll;
mod pages_open_without_critical;
mod preferences_hidpi_navigation;
mod preferences_nav_hint;
mod preferences_navigation_release;
mod preferences_navigation_settings;
mod preferences_sidebar_width;
mod responsive_widths_hierarchy;
