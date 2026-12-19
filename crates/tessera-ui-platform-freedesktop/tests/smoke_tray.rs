// SPDX-License-Identifier: GPL-3.0-or-later
//! StatusNotifierItem integration on the isolated `dbus-no-watcher` session.
#![cfg(target_os = "linux")]

#[path = "support/fake_watcher.rs"]
mod fake_watcher;
#[path = "support/test_env.rs"]
mod test_env;
#[path = "support/watcher_lock.rs"]
mod watcher_lock;

#[path = "smoke_tray/resilience.rs"]
mod resilience;
#[path = "smoke_tray/service.rs"]
mod service;
#[path = "smoke_tray/sni.rs"]
mod sni;
