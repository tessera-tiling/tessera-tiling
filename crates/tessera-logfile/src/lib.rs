// SPDX-License-Identifier: GPL-3.0-or-later
//! A size-rotated log file for a process whose standard error nobody reads.
//!
//! On macOS the app opened from the Finder or as a login item has `/dev/null`
//! as standard error, so every `tracing` line is lost. [`LogTee::open`] writes
//! each line to standard error and to the file the caller names,
//! keeping `KEEP` older files of at most `MAX_BYTES` each. The file is
//! opened on the first line, so a process that logs nothing leaves none.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![forbid(unsafe_code)]

use std::fs::{self, File};
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// Size at which the active file moves to `<name>.log.1`.
const MAX_BYTES: u64 = 1024 * 1024;

/// Number of rotated files kept next to the active one.
const KEEP: usize = 3;

fn owner_only_log_options() -> std::fs::OpenOptions {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    // The log names the user's files and windows: owner-only.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

/// An append-only file that rotates by size; the file opens on first write.
#[derive(Debug)]
struct RotatingLog {
    path: PathBuf,
    max_bytes: u64,
    keep: usize,
    file: Option<File>,
    written: u64,
}

impl RotatingLog {
    fn new(path: PathBuf, max_bytes: u64, keep: usize) -> Self {
        Self {
            path,
            max_bytes,
            keep,
            file: None,
            written: 0,
        }
    }

    fn rotated(&self, index: usize) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(format!(".{index}"));
        PathBuf::from(name)
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file = None;
        if self.keep == 0 {
            fs::remove_file(&self.path)?;
        } else {
            let _ = fs::remove_file(self.rotated(self.keep));
            for index in (1..self.keep).rev() {
                let _ = fs::rename(self.rotated(index), self.rotated(index + 1));
            }
            fs::rename(&self.path, self.rotated(1))?;
        }
        self.written = 0;
        Ok(())
    }

    fn open(&mut self) -> io::Result<&mut File> {
        if self.file.is_none() {
            if let Some(dir) = self.path.parent() {
                fs::create_dir_all(dir)?;
            }
            let file = owner_only_log_options().open(&self.path)?;
            self.written = file.metadata()?.len();
            self.file = Some(file);
        }
        Ok(self.file.as_mut().expect("opened above"))
    }
}

impl Write for RotatingLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.open()?;
        if self.written > 0 && self.written + buf.len() as u64 > self.max_bytes {
            self.rotate()?;
        }
        let file = self.open()?;
        file.write_all(buf)?;
        self.written += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

/// Standard error plus a `RotatingLog`; cheap to clone, one writer per event.
#[derive(Clone, Debug)]
pub struct LogTee(Arc<Mutex<RotatingLog>>);

impl LogTee {
    /// The tee over `path`, or `None` where it would add nothing: without a path
    /// (the platform keeps no log file) or when standard error is a terminal (a
    /// developer's shell already shows it).
    pub fn open(path: Option<PathBuf>) -> Option<Self> {
        if io::stderr().is_terminal() {
            return None;
        }
        Some(Self(Arc::new(Mutex::new(RotatingLog::new(
            path?, MAX_BYTES, KEEP,
        )))))
    }
}

impl Write for LogTee {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // The file is best effort: a full disk must not stop the stderr copy.
        let _ = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write(buf);
        io::stderr().write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .flush();
        io::stderr().flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tessera-logfile-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[cfg(unix)]
    #[test]
    fn a_new_log_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("mode");
        let path = dir.join("l.log");
        RotatingLog::new(path.clone(), 100, 2)
            .write_all(b"line\n")
            .unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_logged_leaves_no_file() {
        let dir = scratch("lazy");
        let _log = RotatingLog::new(dir.join("a/b.log"), 10, 2);
        assert!(!dir.exists());
    }

    #[test]
    fn rotation_keeps_the_newest_files_only() {
        let dir = scratch("rotate");
        let path = dir.join("l.log");
        let mut log = RotatingLog::new(path.clone(), 10, 2);
        for line in ["aaaaaaaa\n", "bbbbbbbb\n", "cccccccc\n", "dddddddd\n"] {
            log.write_all(line.as_bytes()).unwrap();
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "dddddddd\n");
        assert_eq!(
            fs::read_to_string(dir.join("l.log.1")).unwrap(),
            "cccccccc\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("l.log.2")).unwrap(),
            "bbbbbbbb\n"
        );
        assert!(!dir.join("l.log.3").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_existing_file_counts_toward_the_limit() {
        let dir = scratch("resume");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("l.log");
        fs::write(&path, "123456789\n").unwrap();
        let mut log = RotatingLog::new(path.clone(), 10, 1);
        log.write_all(b"x\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "x\n");
        assert_eq!(
            fs::read_to_string(dir.join("l.log.1")).unwrap(),
            "123456789\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
