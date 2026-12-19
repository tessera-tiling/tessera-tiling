// SPDX-License-Identifier: GPL-3.0-or-later
//! The built `tessera` binary, run with every configuration and language input redirected into a
//! temporary directory.

use std::path::Path;
use std::process::Command;

/// `binary` (the `tessera` executable under test) with `locale` as its language and `temp_dir` as its home: it never reads or writes
/// the user's real configuration and never inherits a `RUST_LOG` that would add diagnostic lines
/// to the output under test.
pub fn isolated_command(binary: &str, locale: &str, temp_dir: &Path) -> Command {
    let mut cmd = Command::new(binary);
    cmd.env("TESSERA_LANG", locale)
        .env("LC_ALL", locale)
        .env("LANG", locale)
        .env("HOME", temp_dir)
        .env("APPDATA", temp_dir.join("appdata"))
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
