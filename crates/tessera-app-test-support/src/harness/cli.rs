// SPDX-License-Identifier: GPL-3.0-or-later
//! The built `tessera` binary, run with every configuration and language input redirected into a
//! temporary directory.

use std::path::Path;
use std::process::Command;

/// Resolves the executable path under test for CLI tests: uses NEXTEST_BIN_EXE_tessera if supplied
/// by Nextest, otherwise falls back to the runtime CARGO_BIN_EXE_tessera environment variable.
pub fn cli_test_binary() -> std::path::PathBuf {
    std::env::var_os("NEXTEST_BIN_EXE_tessera")
        .or_else(|| std::env::var_os("CARGO_BIN_EXE_tessera"))
        .map(std::path::PathBuf::from)
        .expect("NEXTEST_BIN_EXE_tessera or CARGO_BIN_EXE_tessera must be set by the test runner")
}

/// `binary` (the `tessera` executable under test) with `locale` as its language and `temp_dir` as its home: it never reads or writes
/// the user's real configuration and never inherits a `RUST_LOG` that would add diagnostic lines
/// to the output under test.
pub fn isolated_command(
    binary: impl AsRef<std::ffi::OsStr>,
    locale: &str,
    temp_dir: &Path,
) -> Command {
    let mut cmd = Command::new(binary);
    cmd.env("TESSERA_LANG", locale)
        .env("LC_ALL", locale)
        .env("LANG", locale)
        .env("HOME", temp_dir)
        .env("USERPROFILE", temp_dir)
        .env("APPDATA", temp_dir.join("appdata"))
        .env("LOCALAPPDATA", temp_dir.join("localappdata"))
        .env("XDG_CONFIG_HOME", temp_dir.join("config"))
        .env("XDG_DATA_HOME", temp_dir.join("data"))
        .env("XDG_STATE_HOME", temp_dir.join("state"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("RUST_LOG")
        .env_remove("LANGUAGE")
        .env_remove("LC_MESSAGES");
    cmd
}
