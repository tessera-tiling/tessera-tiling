// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the shipped script and the picker against the headless `kwin_wayland --virtual` of the
//! `kwin-wayland` live session. `wayland_restart` replaces that compositor, so it stays its own
//! binary (`smoke_kwin_restart`).

#[path = "smoke_kwin/kwin_live.rs"]
mod kwin_live;
#[path = "smoke_kwin/lost_bus_live.rs"]
mod lost_bus_live;
#[path = "support/origin.rs"]
mod origin;
#[path = "support/test_env.rs"]
mod test_env;

#[path = "smoke_kwin/wayland_daemon_restart.rs"]
mod wayland_daemon_restart;
#[path = "smoke_kwin/wayland_live.rs"]
mod wayland_live;
#[path = "smoke_kwin/window_pick_live.rs"]
mod window_pick_live;
#[path = "smoke_kwin/workspace_enumeration_live.rs"]
mod workspace_enumeration_live;
