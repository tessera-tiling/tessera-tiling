// SPDX-License-Identifier: GPL-3.0-or-later
//! Cross-process lock serializing tests that claim `org.kde.StatusNotifierWatcher`.

use std::fs::{File, OpenOptions};

/// Holds an exclusive advisory lock on a shared file in the temp directory.
///
/// The OS releases the lock when the handle drops or the process dies, so a
/// live holder is never displaced and a crashed holder never blocks others.
pub struct WatcherLock {
    _file: File,
}

impl WatcherLock {
    /// Requires the private tray test bus, then blocks until the lock is held.
    pub fn acquire_for(test: &str) -> Self {
        use super::test_env;
        if !test_env::require_profile(test, &["dbus-no-watcher", "dbus", "all"]) {
            std::process::exit(test_env::EXIT_UNRUN);
        }
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none_or(|address| address.is_empty()) {
            test_env::unrun(
                test,
                "D-Bus",
                "the live-session harness did not set a bus address",
            );
        }
        Self::lock()
    }

    fn lock() -> Self {
        let path = std::env::temp_dir().join("tessera_test_watcher_resilience.lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .expect("open watcher lock file");
        file.lock().expect("lock watcher lock file");
        Self { _file: file }
    }
}
