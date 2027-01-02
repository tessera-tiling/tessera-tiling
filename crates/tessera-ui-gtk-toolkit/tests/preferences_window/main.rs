// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The GTK preferences window as a whole: its chrome, actions, pages, banners, reload and
//! keyboard behaviour. One test target, one `mod` per area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;
#[path = "../support/test_env.rs"]
mod test_env;

mod about_health_strip;
mod actions;
mod described_after_mount;
mod dialog_default;
mod dialog_fit_430;
mod drawn_source;
mod error_banner_behavior;
mod input_method_after_destroy;
mod integration_group;
mod min_width_longest_locale;
mod mouse_unreachable;
mod preferences_about_refresh;
mod preferences_chrome;
mod preferences_error_banner;
mod preferences_escape;
mod preferences_escape_close;
mod preferences_escape_window;
mod preferences_frame_dialog;
mod preferences_scheme_switch;
mod preferences_toast_edge;
mod preferences_window_stacking;
mod radio_help_inset;
mod reload;
mod restore_foot;
mod row_padding;
mod row_titles;
mod rows_conform;
mod scoped_guards;
mod section_heading;
mod sheet_chrome;
mod shortcut_row_titles;
mod shortcuts_search_width;
mod style_look_parity;
mod text_role_sizes;
mod xfce_core_surfaces;
mod xfce_narrow_chrome;
mod xfce_rules_shortcuts_parity;
mod xfce_shortcuts_tabs;
mod xfce_theme_roles;
