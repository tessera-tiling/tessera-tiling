// SPDX-License-Identifier: GPL-3.0-or-later
//! The `window-decorations` policy: with `hide-tiled`, tiled
//! windows lose their title bar and border and floating windows keep theirs;
//! turning the preference off, or a clean shutdown, gives every window its
//! decorations back; a new session recovers the windows a crashed one left
//! undecorated.
//!
//! The fake window manager keeps, per window, whether its decorations are
//! hidden (the memento a real adapter keeps on the window) and publishes the
//! frame extents that follow: zero while hidden. It records every call to the
//! decorations facet, so the tests also prove how often the session asks.
//!
//! Covers, one module per topic:
//! - `hide_tiled`: the policy itself and the preferences that report it.
//! - `settle`: the settle time and the frame that is slow to come back.
//! - `recovery`: bare windows that leave the tiling, and the crash recovery.
//! - `retry`: refusals, failures and the backoff before a window is asked again.
//! - `window_types`: windows the policy leaves alone.
//! - `shutdown`: the exit giving every decoration and frame back.
//! - `minimized_fullscreen`: windows that are away.
//! - `deadlines`: the session deadlines the decoration jobs hold.
//!
//! The fake window manager is in `fake`, the session around it in `fixture`.

#![cfg(target_os = "linux")]

use tessera_app_test_support::harness as common;
mod deadlines;
mod fake;
mod fixture;
mod hide_tiled;
mod minimized_fullscreen;
mod recovery;
mod retry;
mod settle;
mod shutdown;
mod window_types;
