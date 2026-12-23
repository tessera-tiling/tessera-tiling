// SPDX-License-Identifier: GPL-3.0-or-later
//! Serialize changes to the live profile's script switch across test binaries.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

const KEY: &str = "tessera-kwin-waylandEnabled";
const ABSENT: &str = "absent";

pub struct ScriptSetting {
    file: PathBuf,
    saved: PathBuf,
    live: bool,
    _lock: File,
}

impl ScriptSetting {
    pub fn live(dir: &Path) -> Self {
        Self::acquire(dir, true).expect("save the live KWin script setting")
    }

    /// Exercise the file operations without contacting a running compositor.
    pub fn offline(dir: &Path) -> Self {
        Self::acquire(dir, false).expect("save the isolated KWin script setting")
    }

    fn acquire(dir: &Path, live: bool) -> io::Result<Self> {
        assert!(dir.is_absolute());
        let lock = File::create(dir.join(".tessera-kwin.lock"))?;
        lock.lock()?;
        let file = dir.join("kwinrc");
        let saved = dir.join(".tessera-kwin.saved");
        if saved.try_exists()? {
            restore(&file, &saved, live)?;
        }
        let value = read(&file)?;
        // Publish the recovery record before allowing any writes to kwinrc.
        let pending = saved.with_extension("pending");
        fs::write(&pending, value)?;
        fs::rename(pending, &saved)?;
        Ok(Self {
            file,
            saved,
            live,
            _lock: lock,
        })
    }

    pub fn set(&self, enabled: bool) {
        write(&self.file, if enabled { "true" } else { "false" })
            .expect("change the KWin script setting");
    }
}

impl Drop for ScriptSetting {
    fn drop(&mut self) {
        if let Err(error) = restore(&self.file, &self.saved, self.live) {
            if std::thread::panicking() {
                eprintln!("KWin setting recovery pending: {error}");
            } else {
                panic!("KWin setting recovery pending: {error}");
            }
        }
    }
}

fn restore(file: &Path, saved: &Path, live: bool) -> io::Result<()> {
    // Even a failed write may have changed the file. Always request a live reload,
    // and keep the recovery record until both operations have succeeded.
    let written = fs::read_to_string(saved).and_then(|value| write(file, &value));
    if live
        && !Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                "/KWin",
                "--method",
                "org.kde.KWin.reconfigure",
            ])
            .status()?
            .success()
    {
        return Err(io::Error::other("KWin reconfigure failed"));
    }
    written?;
    fs::remove_file(saved)
}

// Read just the local group. Inherited defaults cannot tell us whether to delete the key.
fn read(file: &Path) -> io::Result<&'static str> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(ABSENT),
        Err(e) => return Err(e),
    };
    let mut plugins = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            plugins = line == "[Plugins]";
        } else if plugins
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == KEY
        {
            return match value.trim() {
                "true" => Ok("true"),
                "false" => Ok("false"),
                _ => Err(io::Error::other("unexpected KWin script value")),
            };
        }
    }
    Ok(ABSENT)
}

fn write(file: &Path, value: &str) -> io::Result<()> {
    let arg = match value {
        "true" | "false" => value,
        ABSENT => "--delete",
        _ => return Err(io::Error::other("invalid saved KWin setting")),
    };
    let status = Command::new("kwriteconfig6")
        .arg("--file")
        .arg(file)
        .args(["--group", "Plugins", "--key", KEY, arg])
        .status()?;
    if !status.success() || read(file)? != value {
        return Err(io::Error::other("KWin script setting did not persist"));
    }
    Ok(())
}
