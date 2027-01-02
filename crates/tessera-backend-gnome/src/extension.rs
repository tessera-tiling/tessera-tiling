// SPDX-License-Identifier: GPL-3.0-or-later
//! The GNOME Shell extension mechanism: where its files live under the user's data directory,
//! how they are written and compared with the shipped copy, and the `gnome-extensions` and
//! `gsettings` tools that enable and forget it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::{Instant, SystemTime};
use tessera_backend::integration::{REMOVAL_SETTLE_POLLS, loads_at_next_login, settle_removal};
use tessera_backend::timing::{COMPONENT_LIST_RECHECK, REMOVAL_SETTLE_PAUSE};

use tessera_backend::IntegrationKind;
use tessera_backend::integration::{
    InstallReport, IntegrationInstaller, IntegrationProbe, IntegrationState, RemoveReport,
};

use crate::integrity::{PEERS_FILE, SHIPPED_EXTENSION_FILES, SHIPPED_EXTENSION_JS, peers_manifest};
use crate::protocol::EXTENSION_UUID;
use crate::{ExtensionIntegrity, IntegrityFault};

const EXTENSION_FILE: &str = "extension.js";
/// The main switch of GNOME: while it is `true`, no extension of the user runs.
const ALL_OFF: &str = "disable-user-extensions";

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
    /// No extension directory, or one that holds no file GNOME loads.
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
    if ![EXTENSION_FILE, "metadata.json"]
        .iter()
        .any(|file| dir.join(file).exists())
    {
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
    /// When the running Shell started; `None` when that cannot be read.
    fn started(&self) -> Option<SystemTime> {
        None
    }
    /// Whether the settings of GNOME let the Shell load the extension at the login.
    fn turned_on(&self) -> bool {
        true
    }
    /// Whether the user has turned off all extensions of GNOME.
    fn all_off(&self) -> bool {
        false
    }
    /// `gnome-extensions enable <uuid>`.
    fn enable(&self) -> Result<(), ShellError>;
    /// `gnome-extensions disable <uuid>`.
    fn disable(&self) -> Result<(), ShellError>;
    /// Drops the uuid from `org.gnome.shell disabled-extensions`, where `disable` leaves it.
    fn forget_disabled(&self) -> Result<(), ShellError>;
}

/// The real `gnome-extensions` and `gsettings` tools.
pub struct GnomeTools {
    runtime_dir: Option<PathBuf>,
    wayland_display: Option<PathBuf>,
}

impl GnomeTools {
    /// The real tools; the session paths come from the platform seam, never the environment here.
    pub fn new(runtime_dir: Option<PathBuf>, wayland_display: Option<PathBuf>) -> Self {
        Self {
            runtime_dir,
            wayland_display,
        }
    }
}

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

fn read_key(key: &str) -> Result<String, ShellError> {
    run("gsettings", &["get", "org.gnome.shell", key])
}

/// Whether the Shell loads the extension at its start, by the keys that `read` gives. The main
/// switch and `disabled-extensions` win over `enabled-extensions`; a key that cannot be read
/// counts against it.
fn turned_on_by(read: impl Fn(&str) -> Option<String>) -> bool {
    let names = |key| {
        let list = parse_string_list(&read(key)?)?;
        Some(list.iter().any(|name| name == EXTENSION_UUID))
    };
    read(ALL_OFF).as_deref() == Some("false")
        && names("disabled-extensions") == Some(false)
        && names("enabled-extensions") == Some(true)
}

/// When the Wayland socket `display` was made; `None` when there is none.
fn socket_time(runtime: &Path, display: &Path) -> Option<SystemTime> {
    std::fs::metadata(runtime.join(display))
        .ok()?
        .modified()
        .ok()
}

fn update_list(key: &str, enabled: bool) -> Result<(), ShellError> {
    let current = read_key(key)?;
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
    /// The Shell is the compositor: it makes the Wayland socket when it starts.
    fn started(&self) -> Option<SystemTime> {
        socket_time(
            self.runtime_dir.as_deref()?,
            self.wayland_display.as_deref()?,
        )
    }
    fn turned_on(&self) -> bool {
        turned_on_by(|key| read_key(key).ok())
    }
    fn all_off(&self) -> bool {
        read_key(ALL_OFF).is_ok_and(|off| off == "true")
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
                let current = read_key("disabled-extensions")?;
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
            &mut || std::thread::sleep(REMOVAL_SETTLE_PAUSE),
        )
    }
}

/// Drops Tessera's uuid from `disabled-extensions` once the Shell's own write has landed: with
/// `shell_knows`, first waits (bounded) until the list names the extension, then removes it and
/// reads back until it stays gone. The other entries are kept as read at that point.
fn forget_settled(
    shell_knows: bool,
    read: &mut dyn FnMut() -> Result<Vec<String>, ShellError>,
    write: &mut dyn FnMut(&[String]) -> Result<(), ShellError>,
    pause: &mut dyn FnMut(),
) -> Result<(), ShellError> {
    let gone = settle_removal(
        shell_knows,
        read,
        |list: &Vec<String>| list.iter().any(|name| name == EXTENSION_UUID),
        &mut |list| write(&without_uuid(list)),
        pause,
    )?;
    if gone {
        Ok(())
    } else {
        Err(ShellError::NotSettled {
            uuid: EXTENSION_UUID,
            attempts: REMOVAL_SETTLE_POLLS,
        })
    }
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

/// The names of the files Tessera writes into the extension directory.
fn own_files() -> impl Iterator<Item = &'static str> {
    SHIPPED_EXTENSION_FILES
        .iter()
        .map(|file| file.name)
        .chain([PEERS_FILE])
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
    let mut moved = Vec::new();
    let mut publish = || {
        if replaced && std::fs::symlink_metadata(&old)?.is_dir() {
            // Move local entries intact, including directories and dangling links.
            for entry in std::fs::read_dir(&old)? {
                let name = entry?.file_name();
                if own_files().any(|file| name == file) {
                    continue;
                }
                std::fs::rename(old.join(&name), new.join(&name))?;
                moved.push(name);
            }
        }
        std::fs::rename(&new, &dir)
    };
    if let Err(error) = publish() {
        let restored = moved
            .iter()
            .try_for_each(|name| std::fs::rename(new.join(name), old.join(name)));
        if replaced && (std::fs::rename(&old, &dir).is_err() || restored.is_err()) {
            // Keep any entries that could not go back on disk.
            let _ = stage.keep();
        }
        return Err(error);
    }
    Ok(())
}

/// Deletes the files Tessera wrote, and the directory when nothing else is in it; an absent one is
/// already removed. A link in its place goes, the files behind it stay.
pub fn remove_files(data_home: &Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{DirectoryNotEmpty, NotFound};
    let dir = extension_dir(data_home);
    if dir.is_symlink() {
        return std::fs::remove_file(dir);
    }
    for name in own_files() {
        match std::fs::remove_file(dir.join(name)) {
            Err(error) if error.kind() != NotFound => return Err(error),
            _ => {}
        }
    }
    match std::fs::remove_dir(dir) {
        Err(error) if matches!(error.kind(), NotFound | DirectoryNotEmpty) => Ok(()),
        other => other,
    }
}

/// Writes the shipped files and asks GNOME to enable the extension. Current files that the running
/// Shell knows stay as they are: their time tells whether it can have loaded them.
pub fn install_with_home(
    data_home: &Path,
    home: &Path,
    shell: &dyn ShellControl,
) -> std::io::Result<InstallReport> {
    let next_login = inspect_with_home(data_home, home) != Installed::Current || !shell.known();
    if next_login {
        install_files_with_home(data_home, home)?;
    }
    let activation = shell.enable().map_err(|error| error.to_string());
    Ok(InstallReport::of_activation(activation, next_login).while_all_off(shell.all_off()))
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
    /// The last answer of [`ShellControl::turned_on`] and when it was read.
    turned_on: Mutex<Option<(Instant, bool)>>,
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
            turned_on: Mutex::default(),
        }
    }

    fn turned_on(&self) -> bool {
        let mut last = self
            .turned_on
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, on)) = last.filter(|(read, _)| read.elapsed() < COMPONENT_LIST_RECHECK) {
            return on;
        }
        let on = self.shell.turned_on();
        *last = Some((Instant::now(), on));
        on
    }

    fn read_again(&self) {
        *self
            .turned_on
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The extension managed through the real `gnome-extensions` and `gsettings` tools.
    pub fn with_system_tools(
        data_home: PathBuf,
        home: PathBuf,
        runtime_dir: Option<PathBuf>,
        wayland_display: Option<PathBuf>,
    ) -> Self {
        Self::new(
            data_home,
            home,
            Box::new(GnomeTools::new(runtime_dir, wayland_display)),
        )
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

    fn awaits_login(&self) -> bool {
        let written = std::fs::metadata(installed_script(&self.data_home))
            .and_then(|file| file.modified())
            .ok();
        loads_at_next_login(written, self.shell.started(), || self.turned_on())
    }
}

impl IntegrationInstaller for GnomeExtension {
    fn install(&self) -> std::io::Result<InstallReport> {
        let report = install_with_home(&self.data_home, &self.home, &*self.shell);
        self.read_again();
        report
    }

    fn remove(&self) -> std::io::Result<RemoveReport> {
        let report = remove(&self.data_home, &*self.shell);
        self.read_again();
        report
    }
}

#[cfg(test)]
mod tests;
