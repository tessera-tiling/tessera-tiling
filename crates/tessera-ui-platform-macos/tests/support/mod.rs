// SPDX-License-Identifier: GPL-3.0-or-later
//! A faulty filesystem for the LaunchAgent backend: real I/O with injected failures.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_ui::autostart::AutostartError;
use tessera_ui_platform_macos::autostart::agent::{LaunchAgentFs, StdLaunchAgentFs};

/// Content a corrupted write leaves on disk instead of what was asked.
pub const CORRUPT_CONTENTS: &str = "corrupted by the faulty fs";

/// Reads, writes and removes through the real filesystem unless told to fail.
#[derive(Debug, Default)]
pub struct FaultyFs {
    real: StdLaunchAgentFs,
    permission_denied: bool,
    corrupt_next_write: AtomicBool,
}

impl FaultyFs {
    /// Every operation fails with `PermissionDenied`.
    pub fn permission_denied() -> Self {
        Self {
            permission_denied: true,
            ..Self::default()
        }
    }

    /// The next write succeeds but leaves [`CORRUPT_CONTENTS`] on disk.
    pub fn corrupt_next_write(&self) {
        self.corrupt_next_write.store(true, Ordering::SeqCst);
    }

    fn check_access(&self, path: &Path) -> Result<(), AutostartError> {
        if self.permission_denied {
            return Err(AutostartError::PermissionDenied(path.display().to_string()));
        }
        Ok(())
    }
}

impl LaunchAgentFs for FaultyFs {
    fn write_atomic(&self, path: &Path, contents: &str) -> Result<(), AutostartError> {
        self.check_access(path)?;
        let contents = if self.corrupt_next_write.swap(false, Ordering::SeqCst) {
            CORRUPT_CONTENTS
        } else {
            contents
        };
        self.real.write_atomic(path, contents)
    }

    fn remove(&self, path: &Path) -> Result<(), AutostartError> {
        self.check_access(path)?;
        self.real.remove(path)
    }

    fn read(&self, path: &Path) -> Result<Option<String>, AutostartError> {
        self.check_access(path)?;
        self.real.read(path)
    }
}
