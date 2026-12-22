// SPDX-License-Identifier: GPL-3.0-or-later
//! The GNOME Shell extension mechanism: where its files live under the user's data directory,
//! how they are written and compared with the shipped copy, and the `gnome-extensions` and
//! `gsettings` tools that enable and forget it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use tessera_backend::IntegrationKind;
use tessera_backend::integration::{
    InstallReport, IntegrationInstaller, IntegrationProbe, IntegrationState, RemoveReport,
};

use crate::integrity::{PEERS_FILE, SHIPPED_EXTENSION_FILES, SHIPPED_EXTENSION_JS, peers_manifest};
use crate::protocol::EXTENSION_UUID;
use crate::{ExtensionIntegrity, IntegrityFault};

const EXTENSION_FILE: &str = "extension.js";

/// Where GNOME Shell looks for the extension of the user: `$XDG_DATA_HOME/gnome-shell/extensions/<uuid>`.
pub fn extension_dir(data_home: &Path) -> PathBuf {
    data_home
        .join("gnome-shell")
        .join("extensions")
        .join(EXTENSION_UUID)
}

/// The installed `extension.js` the probe compares with the shipped copy.
pub fn installed_script(data_home: &Path) -> PathBuf {
    extension_dir(data_home).join(EXTENSION_FILE)
}

/// What the extension directory holds relative to the copy this build ships.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Installed {
    /// No extension directory.
    Absent,
    /// Every shipped file and the peers file equal the ones this build writes.
    Current,
    /// A shipped file is missing or differs from this build's.
    Drifted,
    /// A file exists but cannot be read; the string is the I/O cause.
    Unreadable(String),
}

/// Compares the installed files with the shipped ones for `home`.
pub fn inspect_with_home(data_home: &Path, home: &Path) -> Installed {
    let dir = extension_dir(data_home);
    if !dir.exists() {
        return Installed::Absent;
    }
    match ExtensionIntegrity::new(dir.join(EXTENSION_FILE), SHIPPED_EXTENSION_JS).check() {
        Ok(()) => {}
        Err(IntegrityFault::Missing | IntegrityFault::Drifted) => return Installed::Drifted,
        Err(IntegrityFault::Unreadable(cause)) => return Installed::Unreadable(cause),
    }
    let expected = peers_manifest(home);
    matches_file(&dir.join(PEERS_FILE), &expected)
}

/// `Current` when the file holds exactly `expected`; a missing file is drift.
fn matches_file(path: &Path, expected: &[u8]) -> Installed {
    match std::fs::read(path) {
        Ok(bytes) if bytes == expected => Installed::Current,
        Ok(_) => Installed::Drifted,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Installed::Drifted,
        Err(error) => Installed::Unreadable(error.to_string()),
    }
}

/// Why a GNOME Shell tool did not do what was asked. `Display` is the message id
/// and the data, never prose: the words the user reads come from `text(&Localizer)`.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ShellError {
    /// The tool could not be started.
    #[error("error-app-shell-spawn: {program}: {reason}")]
    Spawn {
        program: &'static str,
        reason: String,
    },
    /// The tool ran and failed; `output` is what it printed.
    #[error("error-app-shell-failed: {program}: {output}")]
    Failed {
        program: &'static str,
        output: String,
    },
    /// The settings tool printed something that is not a list of strings.
    #[error("error-app-shell-unexpected-value: {0}")]
    UnexpectedValue(String),
    /// `disabled-extensions` still names the extension after every attempt.
    #[error("error-app-shell-not-settled: {uuid}: {attempts}")]
    NotSettled { uuid: &'static str, attempts: u32 },
}

/// What GNOME is asked to do with the extension. Every step is best effort and reported: the
/// files on disk are the source of truth, the Shell only learns of a new extension at its start.
pub trait ShellControl {
    fn known(&self) -> bool {
        true
    }
    /// `gnome-extensions enable <uuid>`.
    fn enable(&self) -> Result<(), ShellError>;
    /// `gnome-extensions disable <uuid>`.
    fn disable(&self) -> Result<(), ShellError>;
    /// Drops the uuid from `org.gnome.shell disabled-extensions`, where `disable` leaves it.
    fn forget_disabled(&self) -> Result<(), ShellError>;
}

/// The real `gnome-extensions` and `gsettings` tools.
pub struct GnomeTools;

fn run(program: &'static str, arguments: &[&str]) -> Result<String, ShellError> {
    let output = Command::new(program)
        .args(arguments)
        .output()
        .map_err(|error| ShellError::Spawn {
            program,
            reason: error.to_string(),
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let text = if stderr.trim().is_empty() {
        stdout
    } else {
        stderr
    };
    Err(ShellError::Failed {
        program,
        output: text.trim().to_owned(),
    })
}

fn membership(list: Vec<String>, enabled: bool) -> Vec<String> {
    let mut result = without_uuid(list);
    if enabled {
        result.push(EXTENSION_UUID.to_owned());
    }
    result
}

fn enable_at_login(
    mut update: impl FnMut(&str, bool) -> Result<(), ShellError>,
) -> Result<(), ShellError> {
    update("disabled-extensions", false)?;
    update("enabled-extensions", true)
}

fn update_list(key: &str, enabled: bool) -> Result<(), ShellError> {
    let current = run("gsettings", &["get", "org.gnome.shell", key])?;
    let list = parse_string_list(&current).ok_or(ShellError::UnexpectedValue(current))?;
    let updated = membership(list.clone(), enabled);
    if updated != list {
        run(
            "gsettings",
            &["set", "org.gnome.shell", key, &format_string_list(&updated)],
        )?;
    }
    Ok(())
}

impl ShellControl for GnomeTools {
    fn known(&self) -> bool {
        run("gnome-extensions", &["info", EXTENSION_UUID]).is_ok()
    }
    fn enable(&self) -> Result<(), ShellError> {
        match run("gnome-extensions", &["enable", EXTENSION_UUID]) {
            Ok(_) => Ok(()),
            Err(_) if !self.known() => enable_at_login(update_list),
            Err(error) => Err(error),
        }
    }

    fn disable(&self) -> Result<(), ShellError> {
        let disabled = run("gnome-extensions", &["disable", EXTENSION_UUID]).map(drop);
        let cleanup = update_list("enabled-extensions", false);
        if self.known() {
            disabled?;
        }
        cleanup
    }

    fn forget_disabled(&self) -> Result<(), ShellError> {
        // `disable` returns once the Shell has the request, not once its write to
        // `disabled-extensions` is committed to dconf; a Shell that knows the extension is
        // waited for, one that does not has nothing to write.
        let shell_knows = run("gnome-extensions", &["info", EXTENSION_UUID]).is_ok();
        forget_settled(
            shell_knows,
            &mut || {
                let current = run(
                    "gsettings",
                    &["get", "org.gnome.shell", "disabled-extensions"],
                )?;
                parse_string_list(&current).ok_or(ShellError::UnexpectedValue(current))
            },
            &mut |list| {
                run(
                    "gsettings",
                    &[
                        "set",
                        "org.gnome.shell",
                        "disabled-extensions",
                        &format_string_list(list),
                    ],
                )
                .map(drop)
            },
            &mut || std::thread::sleep(SETTLE_PAUSE),
        )
    }
}

/// How long, and how often, `remove` looks at `disabled-extensions` while the Shell commits its write.
const SETTLE_PAUSE: std::time::Duration = std::time::Duration::from_millis(50);
const SETTLE_POLLS: u32 = 40;

/// Drops Tessera's uuid from `disabled-extensions` once the Shell's own write has landed: with
/// `shell_knows`, first waits (bounded) until the list names the extension, then removes it and
/// reads back until it stays gone. The other entries are kept as read at that point.
fn forget_settled(
    shell_knows: bool,
    read: &mut dyn FnMut() -> Result<Vec<String>, ShellError>,
    write: &mut dyn FnMut(&[String]) -> Result<(), ShellError>,
    pause: &mut dyn FnMut(),
) -> Result<(), ShellError> {
    let mut list = read()?;
    if shell_knows {
        for _ in 0..SETTLE_POLLS {
            if list.iter().any(|name| name == EXTENSION_UUID) {
                break;
            }
            pause();
            list = read()?;
        }
    }
    for _ in 0..SETTLE_POLLS {
        if !list.iter().any(|name| name == EXTENSION_UUID) {
            return Ok(());
        }
        write(&without_uuid(list))?;
        pause();
        list = read()?;
    }
    if list.iter().any(|name| name == EXTENSION_UUID) {
        return Err(ShellError::NotSettled {
            uuid: EXTENSION_UUID,
            attempts: SETTLE_POLLS,
        });
    }
    Ok(())
}

/// The list with Tessera's uuid dropped and every other extension kept, in order.
fn without_uuid(list: Vec<String>) -> Vec<String> {
    list.into_iter()
        .filter(|name| name != EXTENSION_UUID)
        .collect()
}

/// Parses a GVariant string array as `gsettings get` prints it (`['a', "it's"]`, `@as []`).
fn parse_string_list(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let text = text.strip_prefix("@as").map_or(text, str::trim);
    let inner = text.strip_prefix('[')?.strip_suffix(']')?;
    let mut items = Vec::new();
    let mut rest = inner.trim();
    while !rest.is_empty() {
        let (item, after) = parse_string(rest)?;
        items.push(item);
        rest = after.trim_start();
        match rest.strip_prefix(',') {
            Some(after) => rest = after.trim_start(),
            None if rest.is_empty() => {}
            None => return None,
        }
    }
    Some(items)
}

/// The quoted GVariant string `text` starts with, and what follows it.
fn parse_string(text: &str) -> Option<(String, &str)> {
    let mut chars = text.chars();
    let quote = chars.next().filter(|c| matches!(c, '\'' | '"'))?;
    let mut item = String::new();
    loop {
        item.push(match chars.next()? {
            c if c == quote => return Some((item, chars.as_str())),
            '\\' => match chars.next()? {
                c @ ('\\' | '\'' | '"') => c,
                'a' => '\u{7}',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'v' => '\u{b}',
                c @ ('u' | 'U') => {
                    let (code, after) =
                        chars
                            .as_str()
                            .split_at_checked(if c == 'u' { 4 } else { 8 })?;
                    chars = after.chars();
                    char::from_u32(u32::from_str_radix(code, 16).ok()?)?
                }
                _ => return None,
            },
            c => c,
        });
    }
}

fn format_string_list(items: &[String]) -> String {
    if items.is_empty() {
        return "@as []".to_owned();
    }
    let quoted: Vec<String> = items
        .iter()
        .map(|item| {
            let escaped: String = item
                .chars()
                .map(|c| match c {
                    '\\' | '\'' => format!("\\{c}"),
                    c if c.is_control() => format!("\\u{:04x}", u32::from(c)),
                    c => c.to_string(),
                })
                .collect();
            format!("'{escaped}'")
        })
        .collect();
    format!("[{}]", quoted.join(", "))
}

/// Writes every shipped file and the peers file into a new directory and puts it in the place
/// of the earlier copy, so a failure leaves the earlier copy whole. A link in that place is
/// replaced, never followed.
pub fn install_files_with_home(data_home: &Path, home: &Path) -> std::io::Result<()> {
    let dir = extension_dir(data_home);
    let extensions = data_home.join("gnome-shell/extensions");
    std::fs::create_dir_all(&extensions)?;
    // Beside the copy it replaces: `extensions` can be a link or a mount, and a rename stays on
    // one file system.
    let stage = tempfile::Builder::new()
        .prefix(".tessera-")
        .tempdir_in(&extensions)?;
    let (new, old) = (stage.path().join("new"), stage.path().join("old"));
    std::fs::create_dir(&new)?;
    std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
    let peers = peers_manifest(home);
    let shipped = SHIPPED_EXTENSION_FILES
        .iter()
        .map(|file| (file.name, file.bytes));
    for (name, bytes) in shipped.chain([(PEERS_FILE, peers.as_slice())]) {
        let path = new.join(name);
        std::fs::write(&path, bytes)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
    }
    let replaced = match std::fs::rename(&dir, &old) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    if let Err(error) = std::fs::rename(&new, &dir) {
        if replaced && std::fs::rename(&old, &dir).is_err() {
            // The earlier copy could not go back: keep it on the disk.
            let _ = stage.keep();
        }
        return Err(error);
    }
    Ok(())
}

/// Deletes the extension directory; an absent one is already removed.
pub fn remove_files(data_home: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(extension_dir(data_home)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Writes the shipped files and asks GNOME to enable the extension.
pub fn install_with_home(
    data_home: &Path,
    home: &Path,
    shell: &dyn ShellControl,
) -> std::io::Result<InstallReport> {
    let next_login = inspect_with_home(data_home, home) != Installed::Current || !shell.known();
    install_files_with_home(data_home, home)?;
    Ok(match shell.enable() {
        Err(error) => InstallReport::NotEnabled(error.to_string()),
        Ok(()) if next_login => InstallReport::NextLogin,
        Ok(()) => InstallReport::Enabled,
    })
}

/// Disables the extension, deletes its files and drops it from GNOME's disabled list. The one
/// removal both the command and the preferences window run, after the user agreed.
pub fn remove(data_home: &Path, shell: &dyn ShellControl) -> std::io::Result<RemoveReport> {
    // The tools run before the files go, so GNOME still knows the extension to disable.
    let disabled = shell.disable();
    remove_files(data_home)?;
    let forgotten = shell.forget_disabled();
    Ok(RemoveReport {
        cleanup_failures: [disabled, forgotten]
            .into_iter()
            .filter_map(Result::err)
            .map(|error| error.to_string())
            .collect(),
    })
}

/// The extension as the composition root installs, probes and removes it: the files under
/// `data_home`, the peers file for `home`, and the Shell tools that enable and forget it.
pub struct GnomeExtension {
    data_home: PathBuf,
    home: PathBuf,
    shell: Box<dyn ShellControl + Send + Sync>,
}

impl GnomeExtension {
    /// The extension managed through `shell`.
    pub fn new(
        data_home: PathBuf,
        home: PathBuf,
        shell: Box<dyn ShellControl + Send + Sync>,
    ) -> Self {
        Self {
            data_home,
            home,
            shell,
        }
    }

    /// The extension managed through the real `gnome-extensions` and `gsettings` tools.
    pub fn with_system_tools(data_home: PathBuf, home: PathBuf) -> Self {
        Self::new(data_home, home, Box::new(GnomeTools))
    }
}

impl IntegrationProbe for GnomeExtension {
    fn kind(&self) -> IntegrationKind {
        IntegrationKind::ShellExtension
    }

    fn identifier(&self) -> &'static str {
        EXTENSION_UUID
    }

    fn location(&self) -> PathBuf {
        extension_dir(&self.data_home)
    }

    fn state(&self) -> IntegrationState {
        match inspect_with_home(&self.data_home, &self.home) {
            Installed::Absent => IntegrationState::Absent,
            Installed::Current => IntegrationState::Current,
            Installed::Drifted => IntegrationState::Drifted,
            Installed::Unreadable(cause) => IntegrationState::Unreadable(cause),
        }
    }
}

impl IntegrationInstaller for GnomeExtension {
    fn install(&self) -> std::io::Result<InstallReport> {
        install_with_home(&self.data_home, &self.home, &*self.shell)
    }

    fn remove(&self) -> std::io::Result<RemoveReport> {
        remove(&self.data_home, &*self.shell)
    }
}

#[test]
fn extension_membership_preserves_siblings_and_deduplicates() {
    let siblings = vec!["first".to_owned(), "last".to_owned()];
    let mut enabled = siblings.clone();
    let mut disabled = membership(siblings.clone(), true);
    for _ in 0..2 {
        enable_at_login(|key, add| {
            let list = match key {
                "enabled-extensions" => &mut enabled,
                "disabled-extensions" => &mut disabled,
                _ => panic!("unexpected key {key}"),
            };
            *list = membership(std::mem::take(list), add);
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(disabled, siblings);
    assert_eq!(enabled, membership(siblings.clone(), true));
    assert_eq!(membership(enabled, false), siblings);
    assert_eq!(membership(disabled, false), siblings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gsettings_lists_round_trip() {
        assert_eq!(parse_string_list("@as []"), Some(vec![]));
        assert_eq!(parse_string_list("[]"), Some(vec![]));
        assert_eq!(
            parse_string_list("['a@b', 'c']"),
            Some(vec!["a@b".to_owned(), "c".to_owned()])
        );
        assert_eq!(parse_string_list("['a' 'b']"), None);
        assert_eq!(parse_string_list("nonsense"), None);
        assert_eq!(format_string_list(&[]), "@as []");
        assert_eq!(
            format_string_list(&["a".to_owned(), "b".to_owned()]),
            "['a', 'b']"
        );
    }

    #[test]
    fn forgetting_tessera_keeps_every_other_disabled_extension_in_order() {
        let list = ["a@x", EXTENSION_UUID, "b@y"].map(str::to_owned).to_vec();
        assert_eq!(without_uuid(list), ["a@x", "b@y"]);
        assert_eq!(
            without_uuid(vec![EXTENSION_UUID.to_owned()]),
            Vec::<String>::new()
        );
    }

    /// A dconf list the Shell writes into after `reads_before_write` reads, as its async commit does.
    fn forget_against(
        shell_knows: bool,
        reads_before_write: u32,
        keeps_writes: bool,
    ) -> (Result<(), ShellError>, Vec<String>, u32) {
        use std::cell::{Cell, RefCell};
        let store = RefCell::new(vec!["a@x".to_owned()]);
        let reads = Cell::new(0_u32);
        let writes = Cell::new(0_u32);
        let result = forget_settled(
            shell_knows,
            &mut || {
                reads.set(reads.get() + 1);
                if reads.get() == reads_before_write {
                    store.borrow_mut().push(EXTENSION_UUID.to_owned());
                }
                Ok(store.borrow().clone())
            },
            &mut |list| {
                writes.set(writes.get() + 1);
                if keeps_writes {
                    *store.borrow_mut() = list.to_vec();
                }
                Ok(())
            },
            &mut || {},
        );
        (result, store.into_inner(), writes.get())
    }

    #[test]
    fn forgetting_waits_for_the_shells_late_write_instead_of_missing_it() {
        let (result, store, writes) = forget_against(true, 4, true);
        result.unwrap();
        assert_eq!(store, ["a@x"]);
        assert_eq!(writes, 1);
    }

    #[test]
    fn a_shell_that_does_not_know_the_extension_is_not_waited_for() {
        let (result, store, writes) = forget_against(false, 4, true);
        result.unwrap();
        assert_eq!(store, ["a@x"]);
        assert_eq!(writes, 0);
    }

    #[test]
    fn a_uuid_that_will_not_go_away_is_reported() {
        let (result, _, _) = forget_against(true, 1, false);
        assert_eq!(
            result.unwrap_err(),
            ShellError::NotSettled {
                uuid: EXTENSION_UUID,
                attempts: SETTLE_POLLS
            }
        );
    }

    #[test]
    fn install_writes_every_shipped_file_and_reads_back_as_current() {
        let home = tempfile::tempdir().unwrap();
        install_files_with_home(home.path(), home.path()).unwrap();
        for file in &SHIPPED_EXTENSION_FILES {
            assert_eq!(
                std::fs::read(extension_dir(home.path()).join(file.name)).unwrap(),
                file.bytes,
                "{}",
                file.name
            );
        }
        assert_eq!(
            inspect_with_home(home.path(), home.path()),
            Installed::Current
        );
    }

    /// A module the entry point imports counts like the entry point: a stale or missing one is drift.
    #[test]
    fn a_changed_or_missing_module_is_drift() {
        let home = tempfile::tempdir().unwrap();
        let modules = SHIPPED_EXTENSION_FILES
            .iter()
            .filter(|file| file.name != EXTENSION_FILE);
        for file in modules {
            install_files_with_home(home.path(), home.path()).unwrap();
            let path = extension_dir(home.path()).join(file.name);
            std::fs::write(&path, b"// edited").unwrap();
            assert_eq!(
                inspect_with_home(home.path(), home.path()),
                Installed::Drifted,
                "{}",
                file.name
            );
            std::fs::remove_file(&path).unwrap();
            assert_eq!(
                inspect_with_home(home.path(), home.path()),
                Installed::Drifted,
                "{}",
                file.name
            );
        }
    }

    #[test]
    fn integration_activation_follows_shell_knowledge_and_file_changes() {
        struct Shell(bool);
        impl ShellControl for Shell {
            fn known(&self) -> bool {
                self.0
            }
            fn enable(&self) -> Result<(), ShellError> {
                Ok(())
            }
            fn disable(&self) -> Result<(), ShellError> {
                Ok(())
            }
            fn forget_disabled(&self) -> Result<(), ShellError> {
                Ok(())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let install = |known| install_with_home(home, home, &Shell(known)).unwrap();
        assert_eq!(install(true), InstallReport::NextLogin);
        assert_eq!(install(false), InstallReport::NextLogin);
        assert_eq!(install(true), InstallReport::Enabled);
        std::fs::write(installed_script(home), b"old").unwrap();
        assert_eq!(install(true), InstallReport::NextLogin);
    }

    /// "The files that were there before are whole."
    #[test]
    fn an_update_that_fails_leaves_the_files_that_were_there_whole() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let dir = extension_dir(data.path());
        std::fs::create_dir_all(&dir).unwrap();
        let (last, before) = SHIPPED_EXTENSION_FILES.split_last().unwrap();
        for file in before {
            std::fs::write(dir.join(file.name), b"old").unwrap();
        }
        // A file cannot take the place of the directory that has the name of the last one.
        std::fs::create_dir_all(dir.join(last.name).join("blocked")).unwrap();
        let whole = || {
            before
                .iter()
                .all(|file| std::fs::read(dir.join(file.name)).unwrap() == b"old")
        };

        // Nothing can be made or moved beside the earlier copy.
        let extensions = dir.parent().unwrap();
        let mode = |mode| {
            std::fs::set_permissions(extensions, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        mode(0o555);
        let refused = install_files_with_home(data.path(), home.path());
        mode(0o755);
        assert!(refused.is_err());
        assert!(whole(), "new files among old ones");

        install_files_with_home(data.path(), home.path()).unwrap();
        assert_eq!(
            inspect_with_home(data.path(), home.path()),
            Installed::Current
        );
        // Nothing but the extension stays.
        let left = std::fs::read_dir(extensions).unwrap();
        assert_eq!(left.count(), 1);
    }

    /// The folder of the extensions can be a link to another file system, where a rename from
    /// outside fails.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_extensions_folder_on_another_file_system_takes_the_update() {
        let data = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir_in("/dev/shm").unwrap();
        std::fs::create_dir_all(data.path().join("gnome-shell")).unwrap();
        std::os::unix::fs::symlink(other.path(), data.path().join("gnome-shell/extensions"))
            .unwrap();
        for _ in 0..2 {
            install_files_with_home(data.path(), data.path()).unwrap();
        }
        assert_eq!(
            inspect_with_home(data.path(), data.path()),
            Installed::Current
        );
    }

    /// The files a link leads to are not the ones of Tessera.
    #[test]
    fn a_link_in_the_place_of_the_extension_is_replaced_and_not_followed() {
        let data = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join(EXTENSION_FILE), b"mine").unwrap();
        let dir = extension_dir(data.path());
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(other.path(), &dir).unwrap();
        install_files_with_home(data.path(), data.path()).unwrap();
        assert!(!dir.is_symlink());
        assert_eq!(
            std::fs::read(other.path().join(EXTENSION_FILE)).unwrap(),
            b"mine"
        );
    }

    /// No extension was there, so a failed install leaves none.
    #[test]
    fn a_first_install_that_fails_leaves_no_extension() {
        let data = tempfile::tempdir().unwrap();
        // The folder of the extension cannot be made: a file has the name of its parent.
        std::fs::create_dir_all(data.path().join("gnome-shell")).unwrap();
        std::fs::write(data.path().join("gnome-shell/extensions"), b"").unwrap();
        assert!(install_files_with_home(data.path(), data.path()).is_err());
        assert!(!extension_dir(data.path()).exists());
    }

    /// Every other entry comes back as it was, also one that `gsettings` prints in double quotes.
    #[test]
    fn a_name_with_a_quote_survives_the_list() {
        let printed = "[\"it's@example.org\", 'a@example.org']";
        let list = parse_string_list(printed).unwrap();
        let written = format_string_list(&membership(list.clone(), true));
        let again = parse_string_list(&written).map(without_uuid);
        assert_eq!(again, Some(list), "written: {written}");
    }

    /// `gsettings` prints a backslash as two, and a list Tessera cannot read stays an error.
    #[test]
    fn escapes_are_read_and_written_as_gvariant_does() {
        assert_eq!(
            parse_string_list(r#"['a\\b', 'it\'s "x"', 'tab\tend', '\u00e9']"#),
            Some(
                ["a\\b", "it's \"x\"", "tab\tend", "\u{e9}"]
                    .map(str::to_owned)
                    .to_vec()
            )
        );
        assert_eq!(
            format_string_list(&["a\\b".to_owned(), "it's".to_owned()]),
            r"['a\\b', 'it\'s']"
        );
        assert_eq!(parse_string_list(r"['a\qb']"), None);
        assert_eq!(parse_string_list(r"['a\'"), None);
    }
}
