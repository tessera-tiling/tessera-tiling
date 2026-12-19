// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The accessibility behaviour of the GTK preferences window: accessible names, roles, the AT-SPI
//! tree, the focus of the real flows and the announcements each action makes. One test target,
//! one `mod` per area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;
#[allow(clippy::duplicate_mod)]
#[path = "../support/test_env.rs"]
mod test_env;

mod a11y_click_picker_focus;
mod a11y_explicit_accessible_names;
mod a11y_feedback_retry;
mod a11y_focus_handed_off_a_removed_region;
mod a11y_focus_kept_when_a_control_disables;
mod a11y_roles_and_names_audit;
mod a11y_sidebar_scroll;
mod atspi_tree_probe;
mod preferences_a11y_keyboard;
