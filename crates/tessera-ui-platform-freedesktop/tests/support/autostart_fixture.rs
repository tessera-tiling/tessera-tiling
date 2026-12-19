// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake service manager and the shipped files the autostart tests run against.
#![allow(dead_code)] // each test crate that includes this file uses a subset

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

pub use tessera_ui_linux_test_support::freedesktop::{FakeServiceManager, SHIPPED};
use tessera_ui_platform_freedesktop::autostart::{AutostartPaths, XdgSystemdAutostart};

pub static AUTOSTART_ENTRY: LazyLock<String> =
    LazyLock::new(|| SHIPPED.autostart_entry_name.to_string());
pub static MENU_ENTRY: LazyLock<String> = LazyLock::new(|| SHIPPED.menu_entry_name.to_string());

/// A data directory that holds nothing: the compiled-in [`SHIPPED`] files are used.
pub const NO_DATA_DIR: &str = "/nonexistent/share/tessera";

/// The paths of an autostart operation on `unit` for `executable`, with no shipped data
/// directory and no system-wide autostart directory.
pub fn paths(unit: &Path, executable: &Path) -> AutostartPaths {
    AutostartPaths {
        unit: unit.to_path_buf(),
        executable: executable.to_path_buf(),
        data_dir: PathBuf::from(NO_DATA_DIR),
        system_config_dirs: Vec::new(),
    }
}

/// The provider the controller uses, backed by `manager`.
pub fn provider<'a>(
    unit: &Path,
    exe: &Path,
    manager: &'a FakeServiceManager,
) -> XdgSystemdAutostart<&'a FakeServiceManager> {
    XdgSystemdAutostart::new(
        paths(unit, exe),
        (*SHIPPED).clone(),
        manager,
        Arc::new(|error| error.to_string()),
    )
}
