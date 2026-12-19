// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS LaunchAgent / `SMAppService` autostart provider.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use tessera_ui::autostart::{AUTOSTART_ARG, AutostartError, AutostartProvider, AutostartState};

use crate::autostart::service::{Launchctl, bootout_agent};

/// LaunchAgent reverse-DNS label of the shipped app (its bundle identifier) and of an
/// unbundled binary.
pub const MACOS_LAUNCH_AGENT_LABEL: &str = "app.tesseratiling.Tessera";
/// Relative directory under user home for macOS LaunchAgents.
pub const MACOS_LAUNCH_AGENTS_REL_DIR: &str = "Library/LaunchAgents";

/// The label of the running app: its bundle identifier, so a test bundle never touches the
/// installed app's plist; [`MACOS_LAUNCH_AGENT_LABEL`] when there is no bundle or the
/// identifier is not a safe file name (`[A-Za-z0-9.-]`).
pub fn launch_agent_label(bundle_identifier: Option<&str>) -> &str {
    bundle_identifier
        .filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        })
        .unwrap_or(MACOS_LAUNCH_AGENT_LABEL)
}

/// Simulated or native `SMAppService` authorization state on macOS.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SmAppServiceStatus {
    /// Service is not managed via `SMAppService` (uses LaunchAgent plist file).
    NotFound,
    /// Service is registered and enabled.
    Enabled,
    /// Service is not registered.
    NotRegistered,
    /// User or MDM denied background item permission in System Settings.
    RequiresApproval,
}

/// `SMAppService` operation whose error code is being classified.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SmAppServiceOp {
    /// `registerAndReturnError`.
    Register,
    /// `unregisterAndReturnError`.
    Unregister,
}

/// `kSMErrorJobNotFound` (`objc2-service-management` `SMErrors.rs`).
pub const SM_ERROR_JOB_NOT_FOUND: isize = 6;
/// `kSMErrorAlreadyRegistered` (`objc2-service-management` `SMErrors.rs`).
pub const SM_ERROR_ALREADY_REGISTERED: isize = 12;
/// `kSMErrorLaunchDeniedByUser` (`objc2-service-management` `SMErrors.rs`): the user switched
/// the login item off in System Settings, so registering needs their approval.
pub const SM_ERROR_LAUNCH_DENIED: isize = 11;

/// Whether an `SMAppService` error already leaves the requested state in place:
/// registering an already registered service, or unregistering one that is not registered.
pub const fn sm_error_is_settled(op: SmAppServiceOp, code: isize) -> bool {
    match op {
        SmAppServiceOp::Register => code == SM_ERROR_ALREADY_REGISTERED,
        SmAppServiceOp::Unregister => code == SM_ERROR_JOB_NOT_FOUND,
    }
}

/// Injectable backend seam for macOS LaunchAgents / `SMAppService`.
pub trait MacOsAutostartBackend: Send + Sync {
    /// Returns the optional `SMAppService` status override, if active.
    fn sm_app_service_status(&self) -> SmAppServiceStatus {
        SmAppServiceStatus::NotFound
    }

    /// Registers the main app via `SMAppService`; only called when the status is not `NotFound`.
    fn sm_register(&self) -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported("SMAppService"))
    }

    /// Unregisters the main app via `SMAppService`; only called when the status is not `NotFound`.
    fn sm_unregister(&self) -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported("SMAppService"))
    }

    /// Opens System Settings on the Login Items panel; only called when the status is not `NotFound`.
    fn sm_open_login_items(&self) -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported("SMAppService"))
    }

    /// Reads the current LaunchAgent plist contents, returning `Ok(None)` when absent.
    fn read_plist(&self) -> Result<Option<String>, AutostartError>;

    /// The LaunchAgent label the plist carries and launchd knows it by.
    fn label(&self) -> &str;

    /// Writes the LaunchAgent plist atomically.
    fn write_plist_atomic(&self, contents: &str) -> Result<(), AutostartError>;

    /// Removes the LaunchAgent plist if present.
    fn remove_plist(&self) -> Result<(), AutostartError>;
}

/// Filesystem operations on the LaunchAgent plist, so the backend's failure paths can be
/// driven with a faulty implementation instead of flags compiled into the backend.
pub trait LaunchAgentFs: Send + Sync + fmt::Debug {
    /// Writes `contents` to `path` atomically, creating missing parent directories.
    fn write_atomic(&self, path: &Path, contents: &str) -> Result<(), AutostartError>;

    /// Removes `path`; an absent file is success.
    fn remove(&self, path: &Path) -> Result<(), AutostartError>;

    /// Reads `path`, returning `Ok(None)` when absent.
    fn read(&self, path: &Path) -> Result<Option<String>, AutostartError>;
}

/// The real filesystem: writes through a sibling temp file renamed over the target.
#[derive(Clone, Copy, Debug, Default)]
pub struct StdLaunchAgentFs;

fn map_io_error(err: io::Error) -> AutostartError {
    if err.kind() == io::ErrorKind::PermissionDenied {
        AutostartError::PermissionDenied(err.to_string())
    } else {
        AutostartError::IoFailure(err.to_string())
    }
}

impl LaunchAgentFs for StdLaunchAgentFs {
    fn write_atomic(&self, path: &Path, contents: &str) -> Result<(), AutostartError> {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(map_io_error)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(map_io_error)?;
        temporary
            .write_all(contents.as_bytes())
            .map_err(map_io_error)?;
        temporary.as_file().sync_all().map_err(map_io_error)?;
        temporary
            .persist(path)
            .map_err(|err| map_io_error(err.error))?;
        Ok(())
    }

    fn remove(&self, path: &Path) -> Result<(), AutostartError> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(map_io_error(err)),
        }
    }

    fn read(&self, path: &Path) -> Result<Option<String>, AutostartError> {
        match fs::read_to_string(path) {
            Ok(contents) => Ok(Some(contents)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(map_io_error(err)),
        }
    }
}

/// Filesystem-backed LaunchAgents storage of `<label>.plist` over a [`LaunchAgentFs`].
#[derive(Clone, Debug)]
pub struct FilesystemLaunchAgentBackend {
    plist_path: PathBuf,
    label: String,
    fs: Arc<dyn LaunchAgentFs>,
}

impl FilesystemLaunchAgentBackend {
    /// Creates a filesystem backend targeting `<plist_path>` for [`MACOS_LAUNCH_AGENT_LABEL`].
    pub fn new(plist_path: impl Into<PathBuf>) -> Self {
        Self {
            plist_path: plist_path.into(),
            label: MACOS_LAUNCH_AGENT_LABEL.to_owned(),
            fs: Arc::new(StdLaunchAgentFs),
        }
    }

    /// Creates a filesystem backend rooted at `<home>/Library/LaunchAgents/<label>.plist`.
    pub fn from_home(home: impl AsRef<Path>, label: &str) -> Self {
        Self {
            label: label.to_owned(),
            ..Self::new(launch_agent_plist_path_for_home(home.as_ref(), label))
        }
    }

    /// Replaces the filesystem the backend reads and writes through.
    pub fn with_fs(mut self, fs: Arc<dyn LaunchAgentFs>) -> Self {
        self.fs = fs;
        self
    }

    /// Target path of the LaunchAgent plist.
    pub fn plist_path(&self) -> &Path {
        &self.plist_path
    }
}

impl MacOsAutostartBackend for FilesystemLaunchAgentBackend {
    fn label(&self) -> &str {
        &self.label
    }

    fn read_plist(&self) -> Result<Option<String>, AutostartError> {
        self.fs.read(&self.plist_path)
    }

    fn write_plist_atomic(&self, contents: &str) -> Result<(), AutostartError> {
        self.fs.write_atomic(&self.plist_path, contents)
    }

    fn remove_plist(&self) -> Result<(), AutostartError> {
        self.fs.remove(&self.plist_path)
    }
}

/// Computes `<home>/Library/LaunchAgents/<label>.plist`.
pub fn launch_agent_plist_path_for_home(home: &Path, label: &str) -> PathBuf {
    home.join(MACOS_LAUNCH_AGENTS_REL_DIR)
        .join(format!("{label}.plist"))
}

/// `KeepAlive` as a dictionary: launchd restarts the agent only after an exit that was not
/// successful (a crash or a non-zero status), never after the user quit it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct KeepAlive {
    successful_exit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LaunchAgentPlist {
    label: String,
    program_arguments: Vec<String>,
    run_at_load: bool,
    process_type: String,
    keep_alive: KeepAlive,
}

/// Renders the canonical macOS LaunchAgent XML property list for `executable` under `label`.
pub fn render_launch_agent_plist(executable: &Path, label: &str) -> String {
    let plist = LaunchAgentPlist {
        label: label.to_owned(),
        program_arguments: vec![
            executable.to_string_lossy().into_owned(),
            AUTOSTART_ARG.to_owned(),
        ],
        run_at_load: true,
        process_type: "Interactive".to_owned(),
        keep_alive: KeepAlive {
            successful_exit: false,
        },
    };
    let mut buf = Vec::new();
    plist::to_writer_xml(&mut buf, &plist).expect("serializing LaunchAgent plist must succeed");
    String::from_utf8(buf).expect("plist XML must be valid UTF-8")
}

/// Returns `true` if `contents` is a LaunchAgent plist managed by Tessera.
///
/// Foreign plists or user-customized plists with extra keys are not considered managed,
/// preserving manual edits and third-party files.
pub fn is_managed_launch_agent_plist(contents: &str, label: &str) -> bool {
    let Ok(val) = plist::Value::from_reader_xml(contents.as_bytes()) else {
        return false;
    };
    let Some(dict) = val.as_dictionary() else {
        return false;
    };

    // Only the restart policy Tessera renders is its own; any other `KeepAlive` is the user's.
    if let Some(keep_alive) = dict.get("KeepAlive") {
        let ours = keep_alive.as_dictionary().is_some_and(|keep| {
            keep.len() == 1
                && keep.get("SuccessfulExit").and_then(|v| v.as_boolean()) == Some(false)
        });
        if !ours {
            return false;
        }
    }
    // Any key Tessera never renders (`Program`, `WatchPaths`, `EnvironmentVariables`…) is the user's.
    const TESSERA_KEYS: [&str; 5] = [
        "Label",
        "ProgramArguments",
        "RunAtLoad",
        "ProcessType",
        "KeepAlive",
    ];
    if dict.keys().any(|key| !TESSERA_KEYS.contains(&key.as_str())) {
        return false;
    }

    let Some(found) = dict.get("Label").and_then(|v| v.as_string()) else {
        return false;
    };
    if found != label {
        return false;
    }

    let Some(run_at_load) = dict.get("RunAtLoad").and_then(|v| v.as_boolean()) else {
        return false;
    };
    if !run_at_load {
        return false;
    }

    let Some(args) = dict.get("ProgramArguments").and_then(|v| v.as_array()) else {
        return false;
    };
    let string_args: Vec<&str> = args.iter().filter_map(|v| v.as_string()).collect();
    if string_args.len() != args.len() || string_args.len() < 2 {
        return false;
    }
    string_args.contains(&AUTOSTART_ARG)
}

/// macOS `AutostartProvider` managing `~/Library/LaunchAgents/<label>.plist`.
pub struct MacOsLaunchAgentAutostartProvider {
    executable: PathBuf,
    backend: Arc<dyn MacOsAutostartBackend>,
    launchctl: Arc<dyn Launchctl + Send + Sync>,
    uid: u32,
}

impl MacOsLaunchAgentAutostartProvider {
    /// Creates a provider writing to `<home>/Library/LaunchAgents/app.tesseratiling.Tessera.plist`
    /// and unloading its job through `launchctl` in `gui/<uid>`.
    pub fn from_home(
        home: impl AsRef<Path>,
        executable: impl Into<PathBuf>,
        launchctl: Arc<dyn Launchctl + Send + Sync>,
        uid: u32,
    ) -> Self {
        Self::with_backend(
            executable,
            Arc::new(FilesystemLaunchAgentBackend::from_home(
                home,
                MACOS_LAUNCH_AGENT_LABEL,
            )),
            launchctl,
            uid,
        )
    }

    /// Creates a provider over an injectable [`MacOsAutostartBackend`].
    pub fn with_backend(
        executable: impl Into<PathBuf>,
        backend: Arc<dyn MacOsAutostartBackend>,
        launchctl: Arc<dyn Launchctl + Send + Sync>,
        uid: u32,
    ) -> Self {
        Self {
            executable: executable.into(),
            backend,
            launchctl,
            uid,
        }
    }

    /// Renders the plist this provider writes on `enable`.
    pub fn rendered_plist(&self) -> String {
        render_launch_agent_plist(&self.executable, self.backend.label())
    }
}

impl MacOsLaunchAgentAutostartProvider {
    /// Removes a Tessera-managed LaunchAgent plist left by the pre-`SMAppService` path so the
    /// app is not launched twice; foreign plists are left alone.
    fn drop_stale_launch_agent(&self) -> Result<(), AutostartError> {
        match self.backend.read_plist()? {
            Some(existing) if self.manages(&existing) => {
                self.backend.remove_plist()?;
                self.unload_agent()
            }
            _ => Ok(()),
        }
    }

    /// Removing the plist leaves launchd's job loaded (`KeepAlive` restarts it until logout):
    /// unload it. The plist goes first so a bootout that stops this very process cannot
    /// leave autostart on.
    fn unload_agent(&self) -> Result<(), AutostartError> {
        bootout_agent(&*self.launchctl, self.uid, self.backend.label())
            .map(drop)
            .map_err(|error| AutostartError::IoFailure(error.to_string()))
    }

    fn manages(&self, contents: &str) -> bool {
        is_managed_launch_agent_plist(contents, self.backend.label())
    }

    /// The plist on disk is not the one this provider manages.
    fn plist_unverified(&self) -> AutostartError {
        AutostartError::VerificationFailed(format!("{}.plist", self.backend.label()))
    }

    /// Reads the plist back and requires it to be `expected` (`None`: absent). On a mismatch
    /// the `previous` plist is put back (or removed when there was none), so a failed
    /// write never leaves a divergent file for launchd to run.
    fn verify_after_write(
        &self,
        expected: Option<&str>,
        previous: Option<&str>,
    ) -> Result<(), AutostartError> {
        if self.backend.read_plist()?.as_deref() == expected {
            return Ok(());
        }
        match previous {
            Some(contents) => self.backend.write_plist_atomic(contents)?,
            None => self.backend.remove_plist()?,
        }
        Err(self.plist_unverified())
    }
}

impl AutostartProvider for MacOsLaunchAgentAutostartProvider {
    fn state(&self) -> AutostartState {
        match self.backend.sm_app_service_status() {
            SmAppServiceStatus::RequiresApproval => {
                return AutostartState::Unavailable {
                    reason: AutostartError::ApprovalRequired,
                };
            }
            SmAppServiceStatus::Enabled => return AutostartState::Enabled,
            SmAppServiceStatus::NotRegistered => return AutostartState::Disabled,
            SmAppServiceStatus::NotFound => {}
        }
        match self.backend.read_plist() {
            Ok(Some(contents)) => {
                if self.manages(&contents) {
                    AutostartState::Enabled
                } else {
                    AutostartState::Unavailable {
                        reason: self.plist_unverified(),
                    }
                }
            }
            Ok(None) => AutostartState::Disabled,
            Err(reason) => AutostartState::Unavailable { reason },
        }
    }

    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        if matches!(
            self.backend.sm_app_service_status(),
            SmAppServiceStatus::Enabled | SmAppServiceStatus::NotRegistered
        ) {
            self.backend.sm_register()?;
            self.drop_stale_launch_agent()?;
            return match self.backend.sm_app_service_status() {
                SmAppServiceStatus::Enabled => Ok(AutostartState::Enabled),
                SmAppServiceStatus::RequiresApproval => Err(AutostartError::ApprovalRequired),
                _ => Err(AutostartError::VerificationFailed(
                    self.backend.label().to_owned(),
                )),
            };
        }
        if self.backend.sm_app_service_status() == SmAppServiceStatus::RequiresApproval {
            return Err(AutostartError::ApprovalRequired);
        }
        let previous = self.backend.read_plist()?;
        if let Some(existing) = &previous
            && !self.manages(existing)
        {
            return Err(self.plist_unverified());
        }

        let expected = self.rendered_plist();
        self.backend.write_plist_atomic(&expected)?;
        self.verify_after_write(Some(&expected), previous.as_deref())?;
        Ok(AutostartState::Enabled)
    }

    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        if matches!(
            self.backend.sm_app_service_status(),
            SmAppServiceStatus::Enabled
                | SmAppServiceStatus::NotRegistered
                | SmAppServiceStatus::RequiresApproval
        ) {
            self.backend.sm_unregister()?;
            self.drop_stale_launch_agent()?;
            return match self.backend.sm_app_service_status() {
                SmAppServiceStatus::NotRegistered | SmAppServiceStatus::NotFound => {
                    Ok(AutostartState::Disabled)
                }
                _ => Err(AutostartError::VerificationFailed(
                    self.backend.label().to_owned(),
                )),
            };
        }
        let previous = self.backend.read_plist()?;
        if let Some(existing) = &previous
            && !self.manages(existing)
        {
            return Err(self.plist_unverified());
        }

        self.backend.remove_plist()?;
        self.unload_agent()?;
        self.verify_after_write(None, previous.as_deref())?;
        Ok(AutostartState::Disabled)
    }

    fn try_toggle(&self) -> Result<AutostartState, AutostartError> {
        // When SMAppService reports `RequiresApproval`, the service was
        // registered and remains in the login items until unregister is
        // called. Toggling must unregister instead of failing with
        // `PermissionDenied`, allowing the user to opt back out.
        if self.backend.sm_app_service_status() == SmAppServiceStatus::RequiresApproval {
            return self.try_disable();
        }
        if self.is_enabled()? {
            self.try_disable()
        } else {
            self.try_enable()
        }
    }

    fn open_settings(&self) -> Result<(), AutostartError> {
        self.backend.sm_open_login_items()
    }
}
