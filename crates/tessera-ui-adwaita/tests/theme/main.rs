// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The colour scheme of the libadwaita window: the light and dark XFCE themes, the scheme that
//! switches live, the contrast of the selected row and the portal `color-scheme` source.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test theme -- --test-threads=1`.

#[path = "../support/theme.rs"]
mod support;

mod accent_live;
mod color_scheme;
mod conflict_badge_contrast;
mod dark_theme_foreground;
mod high_contrast_live;
mod light_dark;
mod painted_controls;
mod portal_color_scheme;
mod scheme_switch_live;
mod search_bar_light;
mod secondary_text_follows_window_fg;
mod selected_row_contrast;
