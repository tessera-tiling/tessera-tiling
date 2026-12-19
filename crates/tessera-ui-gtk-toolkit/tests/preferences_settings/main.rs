// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Measures of rows on the preferences pages.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_settings -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;
#[path = "../support/test_env.rs"]
mod test_env;

mod greybird_theme_roles;
mod idioma_row;
mod xfce_controls;
mod xfce_value_field;
