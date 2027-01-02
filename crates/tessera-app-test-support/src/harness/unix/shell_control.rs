// SPDX-License-Identifier: GPL-3.0-or-later
//! A `ShellControl` that records the steps asked of the Shell and fails the ones it is told to.

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use std::path::Path;

use tessera_backend_gnome::GnomeExtension;
use tessera_backend_gnome::extension::{
    Installed, ShellControl, ShellError, inspect_with_home, install_files_with_home,
};

/// The extension under `data_home`, driven by `shell` (the peers file is written for `data_home`).
pub fn extension(data_home: &Path, shell: &RecordingShell) -> GnomeExtension {
    GnomeExtension::new(
        data_home.to_owned(),
        data_home.to_owned(),
        Box::new(shell.clone()),
    )
}

pub fn inspect(data_home: &Path) -> Installed {
    inspect_with_home(data_home, data_home)
}

pub fn install_files(data_home: &Path) -> std::io::Result<()> {
    install_files_with_home(data_home, data_home)
}

/// Clones share the recorded `calls`, so a test keeps one while the integration owns another.
#[derive(Clone, Default)]
pub struct RecordingShell {
    pub calls: Arc<Mutex<Vec<&'static str>>>,
    pub enable_error: Option<&'static str>,
    pub forget_error: Option<&'static str>,
    /// `disabled-extensions` still names the extension after every attempt.
    pub forget_unsettled: bool,
    /// When the session started; `None` when nobody can tell.
    pub session: Arc<Mutex<Option<SystemTime>>>,
    /// GNOME's list does not name the extension.
    pub off: bool,
    /// The user has turned off all extensions of GNOME.
    pub all_off: bool,
}

impl RecordingShell {
    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().unwrap().clone()
    }

    fn step(
        &self,
        name: &'static str,
        program: &'static str,
        error: Option<&str>,
    ) -> Result<(), ShellError> {
        self.calls.lock().unwrap().push(name);
        error.map_or(Ok(()), |output| {
            Err(ShellError::Failed {
                program,
                output: output.to_owned(),
            })
        })
    }
}

impl ShellControl for RecordingShell {
    fn started(&self) -> Option<SystemTime> {
        *self.session.lock().unwrap()
    }
    fn turned_on(&self) -> bool {
        !(self.off || self.all_off)
    }
    fn all_off(&self) -> bool {
        self.all_off
    }
    fn enable(&self) -> Result<(), ShellError> {
        self.step("enable", "gnome-extensions", self.enable_error)
    }
    fn disable(&self) -> Result<(), ShellError> {
        self.step("disable", "gnome-extensions", None)
    }
    fn forget_disabled(&self) -> Result<(), ShellError> {
        if self.forget_unsettled {
            self.calls.lock().unwrap().push("forget");
            return Err(ShellError::NotSettled {
                uuid: tessera_backend_gnome::protocol::EXTENSION_UUID,
                attempts: 40,
            });
        }
        self.step("forget", "gsettings", self.forget_error)
    }
}
