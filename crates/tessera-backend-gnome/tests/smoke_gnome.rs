// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the shipped `extension.js` in a real headless GNOME Shell of the `gnome-wayland` live
//! session. The Shell restarts replace the compositor, so they stay their own binaries
//! (`smoke_gnome_restart`, `smoke_gnome_driver_restart`).

#[path = "support/mod.rs"]
mod support;
#[path = "support/test_env.rs"]
mod test_env;

#[path = "smoke_gnome/wayland_drag_live.rs"]
mod wayland_drag_live;
#[path = "smoke_gnome/wayland_hotkeys_live.rs"]
mod wayland_hotkeys_live;
#[path = "smoke_gnome/wayland_live.rs"]
mod wayland_live;
#[path = "smoke_gnome/wayland_restart_identity_live.rs"]
mod wayland_restart_identity_live;
#[path = "smoke_gnome/wayland_window_workspace_live.rs"]
mod wayland_window_workspace_live;
#[path = "smoke_gnome/wayland_workspaces_live.rs"]
mod wayland_workspaces_live;

use std::sync::{Mutex, MutexGuard, PoisonError};

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Serialises every test of this binary on the shared Shell, whose extension admits one
/// controller; a failed test must not stop the others.
fn exclusive() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}
