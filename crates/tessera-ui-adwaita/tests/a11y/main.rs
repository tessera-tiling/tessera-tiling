// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The accessibility behaviour of the libadwaita preferences window: the accessible name of
//! every control, the roles the tree reports, the focus order of the real flows and the AT-SPI
//! announcements each action makes. One test target, one `mod` per area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y -- --test-threads=1`.
//!
//! Every test of the target shares one process, and GTK binds to the thread that first
//! initializes it: a test runs its GTK work through `support::synced` (directly or through
//! `each_look`), never on the test thread, so a second thread never asks GTK to start again.

#[path = "../support/a11y.rs"]
mod support;

mod accessible_names;
mod announced_outcomes;
mod atspi_relations;
mod atspi_tree_probe;
mod debug_focusables_named;
mod focus_real_flows;
mod keyboard_navigation;
mod partial_move_keyboard;
mod roles_and_names_audit;
mod search_focus_anchors;
mod search_results_tab_order;
mod selected_row_focus_ring;
mod shortcut_announcements;
mod validation_preserves_edit;
mod welcome_focus;
