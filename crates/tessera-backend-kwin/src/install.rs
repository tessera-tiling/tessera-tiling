// SPDX-License-Identifier: GPL-3.0-or-later
//! The KWin script package under the user's data directory: where it lives, how it is written,
//! compared with the shipped copy and removed.
//!
//! Only the commands that act on the user's request call [`IntegrationInstaller`]; normal
//! startup reads the script through [`crate::integrity`] and never writes it.

use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;
use tessera_backend::integration::reactivate;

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
        self.install_with_publish(control, publish)
    }

    fn install_with_publish(
        &self,
        control: &dyn Control,
        rename: impl FnMut(NamedTempFile, &Path) -> io::Result<()>,
    ) -> io::Result<InstallReport> {
        install_files_with_publish(&self.data_home, rename)?;
        let activation = reactivate(
            || control.unload(),
            || control.enable(),
            || control.reload(),
        );
        Ok(InstallReport::of_activation(activation, false))
    }

    /// Turns the script off and removes its files.
    fn remove_using(&self, control: &dyn Control) -> std::io::Result<RemoveReport> {
        let cleanup_failures = [control.unload(), control.disable()]
            .into_iter()
            .filter_map(Result::err)
            .collect();
        remove_files(&self.data_home)?;
        Ok(RemoveReport { cleanup_failures })
    }
}

pub(crate) fn install_files(data_home: &Path) -> io::Result<()> {
    install_files_with_publish(data_home, publish)
}

fn install_files_with_publish(
    data_home: &Path,
    rename: impl FnMut(NamedTempFile, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let main_js = installed_main_js(data_home);
    let dir = script_dir(data_home);
    // Writing through a linked folder would replace the person's own files behind it.
    if let Some(link) = package_folders(&main_js, &dir).find(|folder| folder.is_symlink()) {
        return Err(io::Error::other(format!(
            "{} is a symbolic link",
            link.display()
        )));
    }
    let metadata = dir.join("metadata.json");
    fs::create_dir_all(
        main_js
            .parent()
            .ok_or_else(|| io::Error::other("missing parent"))?,
    )?;
    // Keep both recovery copies until the pair verifies. Activation failures
    // leave the verified files installed so the user can retry activation.
    replace_pair(&metadata, &main_js, rename, stage)
}

/// Deletes the two files Tessera wrote, and each directory of the package when nothing else is in
/// it; an absent one is already removed. A link in the place of the package or of a directory in it
/// goes, the files behind it stay.
pub(crate) fn remove_files(data_home: &Path) -> io::Result<()> {
    use io::ErrorKind::{DirectoryNotEmpty, NotFound};
    let dir = script_dir(data_home);
    if dir.is_symlink() {
        return fs::remove_file(dir);
    }
    let main_js = installed_main_js(data_home);
    // `ancestors` starts inside, so the last link is the outermost one.
    let script = package_folders(&main_js, &dir)
        .filter(|folder| folder.is_symlink())
        .last()
        .unwrap_or(&main_js);
    for file in [dir.join("metadata.json").as_path(), script] {
        match fs::remove_file(file) {
            Err(error) if error.kind() != NotFound => return Err(error),
            _ => {}
        }
    }
    for folder in package_folders(&main_js, &dir) {
        match fs::remove_dir(folder) {
            Err(error) if !matches!(error.kind(), NotFound | DirectoryNotEmpty) => {
                return Err(error);
            }
            _ => {}
        }
    }
    Ok(())
}

/// The directories of the package `dir` that hold `main_js`, the innermost first.
fn package_folders<'a>(main_js: &'a Path, dir: &Path) -> impl Iterator<Item = &'a Path> {
    main_js
        .ancestors()
        .skip(1)
        .take_while(move |folder| folder.starts_with(dir))
}

fn stage(path: &Path, source: &mut dyn Read) -> io::Result<NamedTempFile> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing parent"))?;
    let mut file = NamedTempFile::new_in(parent)?;
    io::copy(source, &mut file)?;
    file.as_file().sync_all()?;
    Ok(file)
}

fn publish(file: NamedTempFile, path: &Path) -> io::Result<()> {
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn previous(
    path: &Path,
    copy: &mut impl FnMut(&Path, &mut dyn Read) -> io::Result<NamedTempFile>,
) -> io::Result<Option<NamedTempFile>> {
    use rustix::fs::{Mode, OFlags};
    // Back up the target bytes. Publication replaces the link itself.
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let mut file = match rustix::fs::open(path, flags, Mode::empty()) {
        Ok(fd) => fs::File::from(fd),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let info = file.metadata()?;
    if !info.is_file() || info.uid() != rustix::process::geteuid().as_raw() {
        return Err(io::Error::other(path.display().to_string()));
    }
    copy(path, &mut file).map(Some)
}

fn restore(path: &Path, old: Option<NamedTempFile>) -> io::Result<()> {
    let Some(file) = old else {
        return fs::remove_file(path);
    };
    file.persist(path).map_err(|error| {
        // Leave the recovery copy beside its destination if rollback itself fails.
        let _ = error.file.keep();
        error.error
    })?;
    Ok(())
}

fn replace_pair(
    meta: &Path,
    js: &Path,
    mut rename: impl FnMut(NamedTempFile, &Path) -> io::Result<()>,
    mut copy: impl FnMut(&Path, &mut dyn Read) -> io::Result<NamedTempFile>,
) -> io::Result<()> {
    let metadata = package::metadata_json();
    let script = package::main_js();
    let mut source = script;
    let new_meta = copy(meta, &mut metadata.as_slice())?;
    let new_js = copy(js, &mut source)?;
    let old_meta = previous(meta, &mut copy)?;
    let old_js = previous(js, &mut copy)?;
    rename(new_meta, meta)?;
    if let Err(error) = rename(new_js, js) {
        restore(meta, old_meta)?;
        return Err(error);
    }
    let verify = |path: &Path, expected: &[u8]| -> io::Result<()> {
        if fs::read(path)? != expected {
            return Err(io::Error::other(path.display().to_string()));
        }
        Ok(())
    };
    if let Err(error) = verify(meta, &metadata).and_then(|()| verify(js, script)) {
        let script_result = restore(js, old_js);
        restore(meta, old_meta)?;
        script_result?;
        return Err(error);
    }
    Ok(())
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
        assert!(!script.awaits_login(), "KWin starts the script at once");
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
    fn removing_the_script_keeps_local_entries() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        let control = control_tests::Fake::default();
        script.install_using(&control).expect("installs");
        let own = ["notes", "contents/code/own.js"].map(|name| script.location().join(name));
        for path in &own {
            std::fs::write(path, b"mine").unwrap();
        }
        script.remove_using(&control).expect("removes");
        for path in &own {
            assert_eq!(std::fs::read(path).unwrap(), b"mine");
        }
        assert!(!script.location().join("metadata.json").exists());
        assert_eq!(script.state(), IntegrationState::Absent);
    }

    #[test]
    fn removing_the_script_keeps_the_files_behind_a_linked_folder() {
        for linked in ["contents", "contents/code"] {
            let home = tempfile::tempdir().unwrap();
            let own = tempfile::tempdir().unwrap();
            let script = KwinScript::new(home.path().to_owned());
            let control = control_tests::Fake::default();
            script.install_using(&control).expect("installs");
            let link = script.location().join(linked);
            let copy = own.path().join("copy");
            std::fs::rename(&link, &copy).unwrap();
            std::os::unix::fs::symlink(&copy, &link).unwrap();
            let removed = script.remove_using(&control);
            let kept = installed_main_js(home.path());
            let kept = copy.join(kept.strip_prefix(&link).unwrap());
            assert_eq!(std::fs::read(kept).unwrap(), package::main_js(), "{linked}");
            removed.expect("removes");
            assert!(!script.location().exists(), "{linked}");
        }
    }

    #[test]
    fn installing_the_script_keeps_the_files_behind_a_linked_folder() {
        for depth in 1..=3 {
            let home = tempfile::tempdir().unwrap();
            let own = tempfile::tempdir().unwrap();
            let main_js = installed_main_js(home.path());
            let link = main_js.ancestors().nth(depth).unwrap();
            let kept = own.path().join(main_js.strip_prefix(link).unwrap());
            std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
            std::fs::write(&kept, b"mine").unwrap();
            std::fs::create_dir_all(link.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(own.path(), link).unwrap();
            let installed = KwinScript::new(home.path().to_owned())
                .install_using(&control_tests::Fake::default());
            assert_eq!(std::fs::read(&kept).unwrap(), b"mine", "{link:?}");
            assert_eq!(std::fs::read_dir(own.path()).unwrap().count(), 1);
            assert!(link.is_symlink());
            let error = installed.expect_err("a linked folder is refused");
            assert!(error.to_string().contains(link.to_str().unwrap()));
        }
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
mod replacement_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn install_restores_both_files_on_each_failed_step() {
        for linked in [false, true] {
            for fail_at in 1..=6 {
                let home = tempfile::tempdir().unwrap();
                let meta = home.path().join("metadata.json");
                let js = home.path().join("main.js");
                fs::write(&meta, b"old metadata").unwrap();
                let source = tempfile::NamedTempFile::new().unwrap();
                if linked {
                    symlink(source.path(), &js).unwrap();
                }
                fs::write(&js, b"old script").unwrap();
                let step = std::cell::Cell::new(0);
                let check = || {
                    step.set(step.get() + 1);
                    if step.get() == fail_at {
                        return Err(std::io::Error::other("injected failure"));
                    }
                    Ok(())
                };
                let result = replace_pair(
                    &meta,
                    &js,
                    |file, path| {
                        check()?;
                        publish(file, path)
                    },
                    |path, bytes| {
                        check()?;
                        stage(path, bytes)
                    },
                );
                assert!(result.is_err());
                assert_eq!(step.get(), fail_at);
                assert_eq!(js.is_symlink(), linked);
                assert_eq!(fs::read(&meta).unwrap(), b"old metadata");
                assert_eq!(fs::read(&js).unwrap(), b"old script");
                assert_eq!(fs::read_dir(home.path()).unwrap().count(), 2);
            }
        }
    }

    #[test]
    fn install_reverts_metadata_when_the_script_was_absent() {
        for existing in [false, true] {
            let home = tempfile::tempdir().unwrap();
            let meta = home.path().join("metadata.json");
            let js = home.path().join("main.js");
            if existing {
                fs::write(&meta, b"previous").unwrap();
            }
            assert!(
                replace_pair(
                    &meta,
                    &js,
                    |file, path| {
                        if path == js {
                            return Err(std::io::Error::other("rename failed"));
                        }
                        publish(file, path)
                    },
                    stage
                )
                .is_err()
            );
            assert!(!js.exists());
            assert_eq!(meta.exists(), existing);
            if existing {
                assert_eq!(fs::read(meta).unwrap(), b"previous");
            }
        }
    }

    #[test]
    fn install_rolls_back_a_bad_readback() {
        let home = tempfile::tempdir().unwrap();
        let meta = home.path().join("metadata.json");
        let js = home.path().join("main.js");
        fs::write(&meta, b"previous").unwrap();
        fs::write(&js, b"original").unwrap();
        assert!(
            replace_pair(
                &meta,
                &js,
                |file, path| {
                    publish(file, path)?;
                    if path == js {
                        fs::write(path, b"corrupt")?;
                    }
                    Ok(())
                },
                stage
            )
            .is_err()
        );
        assert_eq!(fs::read(meta).unwrap(), b"previous");
        assert_eq!(fs::read(js).unwrap(), b"original");
    }

    #[test]
    fn install_updates_both_files_in_a_linked_kwin_folder() {
        let home = tempfile::tempdir().unwrap();
        let dotfiles = tempfile::tempdir().unwrap();
        let kwin = home.path().join("kwin");
        symlink(dotfiles.path(), &kwin).unwrap();
        let script = KwinScript::new(home.path().to_owned());
        let fake = control_tests::Fake::default();
        script.install_using(&fake).unwrap();
        let js = installed_main_js(home.path());
        let meta = script.dir().join("metadata.json");
        fs::write(&meta, b"previous").unwrap();
        fs::write(&js, b"original").unwrap();
        script.install_using(&fake).unwrap();
        assert!(kwin.is_symlink());
        assert_eq!(fs::read(meta).unwrap(), package::metadata_json());
        assert_eq!(fs::read(js).unwrap(), package::main_js());
        assert_eq!(script.state(), IntegrationState::Current);
    }

    #[test]
    fn install_replaces_linked_files_without_writing_to_their_targets() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        let js = installed_main_js(home.path());
        let meta = script.dir().join("metadata.json");
        fs::create_dir_all(js.parent().unwrap()).unwrap();
        let original = home.path().join("original.js");
        let previous = home.path().join("previous.json");
        fs::write(&original, b"original").unwrap();
        fs::write(&previous, b"previous").unwrap();
        symlink(&original, &js).unwrap();
        symlink(&previous, &meta).unwrap();
        assert_eq!(script.state(), IntegrationState::Drifted);
        script
            .install_using(&control_tests::Fake::default())
            .unwrap();
        assert!(!js.is_symlink());
        assert!(!meta.is_symlink());
        assert_eq!(fs::read(meta).unwrap(), package::metadata_json());
        assert_eq!(fs::read(js).unwrap(), package::main_js());
        assert_eq!(script.state(), IntegrationState::Current);
        assert_eq!(fs::read(original).unwrap(), b"original");
        assert_eq!(fs::read(previous).unwrap(), b"previous");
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
    struct ReloadFails;
    impl Control for ReloadFails {
        fn unload(&self) -> Result<(), String> {
            Ok(())
        }
        fn enable(&self) -> Result<(), String> {
            Ok(())
        }
        fn reload(&self) -> Result<(), String> {
            Err("reload failed".into())
        }
        fn disable(&self) -> Result<(), String> {
            Ok(())
        }
    }
    #[test]
    fn a_failed_reload_is_reported_and_keeps_the_published_files() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        assert_eq!(
            script.install_using(&ReloadFails).unwrap(),
            InstallReport::NotEnabled("reload failed".into())
        );
        assert_eq!(script.state(), IntegrationState::Current);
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
    fn install_rejects_a_directory_in_place_of_the_script() {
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

    #[test]
    fn failed_second_install_rename_preserves_metadata_and_never_calls_kwin() {
        let home = tempfile::tempdir().unwrap();
        let script = KwinScript::new(home.path().to_owned());
        let js = installed_main_js(home.path());
        let meta = script.dir().join("metadata.json");
        fs::create_dir_all(js.parent().unwrap()).unwrap();
        fs::write(&meta, b"previous").unwrap();
        fs::write(&js, b"original").unwrap();

        for failure in ["rename", "metadata readback", "script readback"] {
            let fake = Fake::default();
            let mut reached = false;
            let result = script.install_with_publish(&fake, |file, path| {
                if path != js {
                    return publish(file, path);
                }
                reached = true;
                assert_eq!(fs::read(&meta)?, package::metadata_json());
                if failure == "rename" {
                    return Err(io::Error::other("second rename"));
                }
                publish(file, path)?;
                assert_eq!(fs::read(&js)?, package::main_js());
                if failure == "metadata readback" {
                    fs::remove_file(&meta)
                } else {
                    fs::write(&js, b"corrupt")
                }
            });
            assert!(reached && result.is_err(), "{failure}");
            assert!(fake.0.lock().unwrap().is_empty());
            assert_eq!(fs::read(&meta).unwrap(), b"previous");
            assert_eq!(fs::read(&js).unwrap(), b"original");
        }
    }
}
