// SPDX-License-Identifier: Elastic-2.0
//! `tessera-gui` — the official GUI executable: the core with the Pro extension, without a
//! console.

// Ignored by every target but Windows, so no platform `cfg` is needed here.
#![windows_subsystem = "windows"]
use std::process::ExitCode;

fn main() -> ExitCode {
    tessera_app::platform::use_session_folders();
    tessera_pro::mcp::install_runtime_dir();
    tessera_pro::use_platform_credential_store();
    tessera_app::run_gui_exe(tessera_pro::extensions())
}
