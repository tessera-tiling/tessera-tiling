// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Shortcuts page of the GTK preferences window, realized from the core's tree: the anchors
//! the search lands on, the base combinations that open on their toggle, and the recorder, the one
//! control whose keys stay in the peer until they are a chord and leave as one change.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_shortcuts -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

mod page;
