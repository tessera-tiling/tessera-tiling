// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera-gui` — the GUI executable: the same GUI start as `tessera`, without a console.
//!
//! On Windows it is linked for the GUI subsystem, so the Start Menu shortcut, the `Run` value
//! and a relaunch open no console window. With no console, standard error leads nowhere: a
//! failure is shown by [`tessera_app::platform::present_fatal`] (a dialog) and the log file.
//! Console commands (`--help`, `--version`, `debug`, `service`, `mcp`) are refused here; they
//! run in `tessera`.

// Ignored by every target but Windows, so no platform `cfg` is needed here.
#![windows_subsystem = "windows"]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
use std::process::ExitCode;

fn main() -> ExitCode {
    tessera_app::run_gui_exe(tessera_app::Extensions::none())
}
