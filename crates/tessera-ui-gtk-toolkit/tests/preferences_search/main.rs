// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Search and shortcuts of the GTK preferences window: the results, their accessible names, the
//! keyboard handover and the Escape key, in every shipped locale. One test target, one `mod` per
//! area.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_search -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;
#[path = "../support/test_env.rs"]
mod test_env;

mod a11y_search_escape;
mod a11y_search_result_names;
mod search_and_shortcuts;
mod search_keyboard;
