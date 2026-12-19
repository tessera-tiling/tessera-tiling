// SPDX-License-Identifier: GPL-3.0-or-later
//! The KWin script package under the user's data directory: where it lives, how it is written,
//! compared with the shipped copy and removed.
//!
//! Only the commands that act on the user's request call [`IntegrationInstaller`]; normal
//! startup reads the script through [`crate::integrity`] and never writes it.

use std::path::{Path, PathBuf};

use tessera_backend::IntegrationKind;
use tessera_backend::integration::{
    InstallReport, IntegrationInstaller, IntegrationProbe, IntegrationState, RemoveReport,
};

use crate::integrity::{ScriptInstall, inspect_installed, installed_main_js};
use crate::package;
use crate::protocol::SCRIPT_PLUGIN_ID;

/// The KWin script as the composition root installs, probes and removes it, under `data_home`
/// (`$XDG_DATA_HOME`).
pub struct KwinScript {
    data_home: PathBuf,
}

impl KwinScript {
    pub const fn new(data_home: PathBuf) -> Self {
        Self { data_home }
    }

    /// The script package directory: `kwin/scripts/<id>/`.
    fn dir(&self) -> PathBuf {
        script_dir(&self.data_home)
    }
}

fn script_dir(data_home: &Path) -> PathBuf {
    data_home.join("kwin/scripts").join(SCRIPT_PLUGIN_ID)
}

impl IntegrationProbe for KwinScript {
    fn kind(&self) -> IntegrationKind {
        IntegrationKind::CompositorScript
    }

    fn identifier(&self) -> &'static str {
        SCRIPT_PLUGIN_ID
    }

    fn location(&self) -> PathBuf {
        self.dir()
    }

    fn state(&self) -> IntegrationState {
        match inspect_installed(&installed_main_js(&self.data_home), package::main_js()) {
            ScriptInstall::Matches => IntegrationState::Current,
            ScriptInstall::Missing => IntegrationState::Absent,
            ScriptInstall::Drifted { .. } => IntegrationState::Drifted,
            ScriptInstall::Unreadable { detail } => IntegrationState::Unreadable(detail),
        }
    }
}

impl IntegrationInstaller for KwinScript {
    /// Writes the shipped `metadata.json` and `main.js`, replacing earlier copies, then reads
    /// them back: the install counts only when the bytes on disk are the shipped ones. KWin
    /// loads a script when the session starts, so there is nothing to enable here.
    fn install(&self) -> std::io::Result<InstallReport> {
        let main_js = installed_main_js(&self.data_home);
        if let Some(parent) = main_js.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(self.dir().join("metadata.json"), package::metadata_json())?;
        std::fs::write(main_js, package::main_js())?;
        if self.state() != IntegrationState::Current {
            return Err(std::io::Error::other(self.dir().display().to_string()));
        }
        Ok(InstallReport {
            enable_failure: None,
        })
    }

    /// Removes the whole script package directory; an absent directory is already gone.
    fn remove(&self) -> std::io::Result<RemoveReport> {
        match std::fs::remove_dir_all(self.dir()) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(RemoveReport {
            cleanup_failures: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_writes_the_shipped_script_and_remove_takes_it_away() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        assert_eq!(script.state(), IntegrationState::Absent);

        script.install().expect("installs");
        assert_eq!(script.state(), IntegrationState::Current);
        assert_eq!(
            std::fs::read(installed_main_js(home.path())).unwrap(),
            package::main_js()
        );
        assert!(script.location().join("metadata.json").is_file());

        script.remove().expect("removes");
        assert_eq!(script.state(), IntegrationState::Absent);
        assert!(!script.location().exists());
        script
            .remove()
            .expect("an absent script is already removed");
    }

    #[test]
    fn an_edited_script_is_drift() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        script.install().expect("installs");
        std::fs::write(installed_main_js(home.path()), b"// edited").unwrap();
        assert_eq!(script.state(), IntegrationState::Drifted);
    }
}
