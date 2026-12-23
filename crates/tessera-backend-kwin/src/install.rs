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

trait Control {
    fn unload(&self) -> Result<(), String>;
    /// Writes the setting that turns the script on.
    fn enable(&self) -> Result<(), String>;
    /// Makes KWin read its settings and start the scripts they turn on.
    fn reload(&self) -> Result<(), String>;
    fn disable(&self) -> Result<(), String>;
}

struct Plasma;

fn command(name: &str, args: &[&str]) -> Result<(), String> {
    let result = std::process::Command::new(name)
        .args(args)
        .output()
        .map_err(|e| format!("{name}: {e}"))?;
    if result.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{name}: {} {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        ))
    }
}

fn config(value: &str) -> Result<(), String> {
    command(
        "kwriteconfig6",
        &[
            "--file",
            "kwinrc",
            "--group",
            "Plugins",
            "--key",
            &format!("{SCRIPT_PLUGIN_ID}Enabled"),
            value,
        ],
    )
}

impl Control for Plasma {
    fn unload(&self) -> Result<(), String> {
        command(
            "dbus-send",
            &[
                "--session",
                "--print-reply",
                "--dest=org.kde.KWin",
                "/Scripting",
                "org.kde.kwin.Scripting.unloadScript",
                &format!("string:{SCRIPT_PLUGIN_ID}"),
            ],
        )
    }
    fn enable(&self) -> Result<(), String> {
        config("true")
    }
    fn reload(&self) -> Result<(), String> {
        command(
            "dbus-send",
            &[
                "--session",
                "--print-reply",
                "--dest=org.kde.KWin",
                "/KWin",
                "org.kde.KWin.reconfigure",
            ],
        )
    }
    fn disable(&self) -> Result<(), String> {
        config("--delete")
    }
}

impl IntegrationInstaller for KwinScript {
    fn install(&self) -> std::io::Result<InstallReport> {
        self.install_using(&Plasma)
    }
    fn remove(&self) -> std::io::Result<RemoveReport> {
        self.remove_using(&Plasma)
    }
}

impl KwinScript {
    /// Writes the shipped `metadata.json` and `main.js`, replacing earlier copies, then reads
    /// them back before touching the running compositor.
    fn install_using(&self, control: &dyn Control) -> std::io::Result<InstallReport> {
        let main_js = installed_main_js(&self.data_home);
        if let Some(parent) = main_js.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let metadata = self.dir().join("metadata.json");
        let stage = |path: &Path, bytes: &[u8]| -> std::io::Result<std::path::PathBuf> {
            use std::io::Write;
            let temp = path.with_extension(format!("tmp-{}", std::process::id()));
            let mut file = std::fs::File::create_new(&temp)?;
            if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
                let _ = std::fs::remove_file(&temp);
                return Err(error);
            }
            Ok(temp)
        };
        let meta = stage(&metadata, &package::metadata_json())?;
        let result = (|| {
            let js = stage(&main_js, package::main_js())?;
            // Preserve the previous metadata until the second rename commits the pair.
            let result = (|| {
                let backup = meta.with_extension(format!("backup-{}", std::process::id()));
                let saved = match std::fs::copy(&metadata, &backup) {
                    Ok(_) => true,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
                    Err(error) => {
                        let _ = std::fs::remove_file(backup);
                        return Err(error);
                    }
                };
                if let Err(error) = std::fs::rename(&meta, &metadata) {
                    if saved {
                        let _ = std::fs::remove_file(backup);
                    }
                    return Err(error);
                }
                if let Err(error) = std::fs::rename(&js, &main_js) {
                    if saved {
                        std::fs::rename(backup, &metadata)?;
                    } else {
                        std::fs::remove_file(&metadata)?;
                    }
                    return Err(error);
                }
                if saved {
                    std::fs::remove_file(backup)?;
                }
                Ok(())
            })();
            if result.is_err() {
                let _ = std::fs::remove_file(js);
            }
            result
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(meta);
        }
        result?;
        if self.state() != IntegrationState::Current {
            return Err(std::io::Error::other(self.dir().display().to_string()));
        }
        let enabled = control.unload().and_then(|()| {
            let written = control.enable();
            // Also after a failed write: a script that was on before runs again.
            let running = control.reload();
            written.and(running)
        });
        Ok(match enabled {
            Ok(()) => InstallReport::Enabled,
            Err(detail) => InstallReport::NotEnabled(detail),
        })
    }

    /// Removes the whole script package directory; an absent directory is already gone.
    fn remove_using(&self, control: &dyn Control) -> std::io::Result<RemoveReport> {
        let cleanup_failures = [control.unload(), control.disable()]
            .into_iter()
            .filter_map(Result::err)
            .collect();
        match std::fs::remove_dir_all(self.dir()) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(RemoveReport { cleanup_failures })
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

        script
            .install_using(&control_tests::Fake::default())
            .expect("installs");
        assert_eq!(script.state(), IntegrationState::Current);
        assert_eq!(
            std::fs::read(installed_main_js(home.path())).unwrap(),
            package::main_js()
        );
        assert!(script.location().join("metadata.json").is_file());

        script
            .remove_using(&control_tests::Fake::default())
            .expect("removes");
        assert_eq!(script.state(), IntegrationState::Absent);
        assert!(!script.location().exists());
        script
            .remove_using(&control_tests::Fake::default())
            .expect("an absent script is already removed");
    }

    #[test]
    fn an_edited_script_is_drift() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        script
            .install_using(&control_tests::Fake::default())
            .expect("installs");
        std::fs::write(installed_main_js(home.path()), b"// edited").unwrap();
        assert_eq!(script.state(), IntegrationState::Drifted);
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;
    use std::sync::Mutex;
    #[derive(Default)]
    pub(super) struct Fake(Mutex<Vec<&'static str>>);
    impl Control for Fake {
        fn unload(&self) -> Result<(), String> {
            self.0.lock().unwrap().push("unload");
            Ok(())
        }
        fn enable(&self) -> Result<(), String> {
            self.0.lock().unwrap().push("enable");
            Err("enable failed".into())
        }
        fn reload(&self) -> Result<(), String> {
            self.0.lock().unwrap().push("reload");
            Ok(())
        }
        fn disable(&self) -> Result<(), String> {
            self.0.lock().unwrap().push("disable");
            Err("cleanup failed".into())
        }
    }
    #[test]
    fn install_updates_before_enable_and_reports_failures() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        let fake = Fake::default();
        for revision in 0..2 {
            if revision == 1 {
                std::fs::write(installed_main_js(home.path()), b"old").unwrap();
                assert_eq!(script.state(), IntegrationState::Drifted);
            }
            assert_eq!(
                script.install_using(&fake).unwrap(),
                InstallReport::NotEnabled("enable failed".into())
            );
            assert_eq!(script.state(), IntegrationState::Current);
        }
        assert_eq!(
            script.remove_using(&fake).unwrap().cleanup_failures,
            ["cleanup failed"]
        );
        assert_eq!(
            *fake.0.lock().unwrap(),
            [
                "unload", "enable", "reload", "unload", "enable", "reload", "unload", "disable"
            ]
        );
    }
    #[test]
    fn failed_install_leaves_the_running_script_alone() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        std::fs::create_dir_all(script.dir()).unwrap();
        std::fs::write(script.dir().join("metadata.json"), "old").unwrap();
        std::fs::write(script.dir().join("contents"), "blocked").unwrap();
        let fake = Fake::default();
        assert!(script.install_using(&fake).is_err());
        assert!(fake.0.lock().unwrap().is_empty());
        assert_eq!(
            std::fs::read(script.dir().join("metadata.json")).unwrap(),
            b"old"
        );
    }

    #[test]
    fn failed_second_install_rename_preserves_metadata_and_never_calls_kwin() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        std::fs::create_dir_all(installed_main_js(home.path())).unwrap();
        let metadata = script.dir().join("metadata.json");
        std::fs::write(&metadata, b"previous").unwrap();
        let fake = Fake::default();
        assert!(script.install_using(&fake).is_err());
        assert_eq!(std::fs::read(metadata).unwrap(), b"previous");
        assert!(fake.0.lock().unwrap().is_empty());
    }
}
