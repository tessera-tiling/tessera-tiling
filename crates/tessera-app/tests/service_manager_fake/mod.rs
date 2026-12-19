// SPDX-License-Identifier: GPL-3.0-or-later
//! The autostart paths the service integration tests share; every binary that compiles this uses it.

use std::path::Path;

use tessera_ui_platform_freedesktop::autostart::AutostartPaths;

/// The paths of an autostart operation on `unit` for `executable`: the data this build ships,
/// and no system-wide autostart directory.
pub fn paths(unit: &Path, executable: &Path) -> AutostartPaths {
    AutostartPaths {
        unit: unit.to_path_buf(),
        executable: executable.to_path_buf(),
        data_dir: tessera_app::bundled_data_dir(),
        system_config_dirs: Vec::new(),
    }
}
