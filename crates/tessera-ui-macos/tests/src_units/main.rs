// SPDX-License-Identifier: GPL-3.0-or-later
//! Behaviour of the crate's modules through its public API, split out of `src/`.

mod crate_root;
mod hud;
#[cfg(target_os = "macos")]
#[path = "../areas/monitor_width.rs"]
mod monitor_width;
mod shortcuts;
