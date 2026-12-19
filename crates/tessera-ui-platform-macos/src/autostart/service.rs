// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service` on macOS: Tessera's own LaunchAgent (the autostart plist, which carries
//! `KeepAlive={SuccessfulExit=false}`) driven through `launchctl` against `gui/<uid>/<label>`.
//! A LaunchAgent of our own, not `SMAppService`.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use thiserror::Error;

use crate::autostart::agent::{
    FilesystemLaunchAgentBackend, MacOsAutostartBackend, is_managed_launch_agent_plist,
    render_launch_agent_plist,
};

/// `launchctl print` exit code for a service that is not loaded in the domain.
const SERVICE_NOT_FOUND: i32 = 113;

/// The `tessera service` verbs that act on the LaunchAgent; `reload` is a signal, not here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceAction {
    Install,
    Uninstall,
    Start,
    Stop,
    Restart,
    Enable,
    Disable,
}

impl ServiceAction {
    /// The command-line word, also the technical identifier the JSON report names.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Uninstall => "uninstall",
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Enable => "enable",
            Self::Disable => "disable",
        }
    }
}

/// What one `launchctl` run produced.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LaunchctlOutput {
    /// `None` when a signal ended the process.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl LaunchctlOutput {
    fn success(&self) -> bool {
        self.code == Some(0)
    }
}

/// Injection boundary: tests never contact the user's launchd.
pub trait Launchctl {
    fn run(&self, args: &[String]) -> io::Result<LaunchctlOutput>;
}

/// The real `/bin/launchctl`.
pub struct SystemLaunchctl;

impl Launchctl for SystemLaunchctl {
    fn run(&self, args: &[String]) -> io::Result<LaunchctlOutput> {
        let output = Command::new("/bin/launchctl").args(args).output()?;
        Ok(LaunchctlOutput {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        })
    }
}

/// Catalog id of a launchctl refusal.
const EXIT_STATUS: &str = "error-service-exit-status";
/// Catalog id of the LaunchAgent plist that is absent.
const NOT_INSTALLED: &str = "error-service-not-installed";
/// Catalog id of a service command that failed.
const COMMAND_ERROR: &str = "error-service-command";

/// Why a service command did not complete. `Display` is the catalog id plus the data; the
/// presentation layer words it.
#[derive(Debug, Error)]
pub enum ServiceError {
    /// The `launchctl` process could not be run.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// The plist could not be read, written, or removed.
    #[error("{0}")]
    Autostart(tessera_ui::AutostartError),
    /// `launchctl` ran and refused; `detail` is its own message.
    #[error("{EXIT_STATUS}: {code:?}: {detail}")]
    Launchctl { code: Option<i32>, detail: String },
    /// The LaunchAgent plist is absent: run `install` first.
    #[error("{NOT_INSTALLED}: {0}")]
    NotInstalled(PathBuf),
    /// The plist at this path is not Tessera's; it is left untouched.
    #[error("{COMMAND_ERROR}: {0}")]
    Foreign(PathBuf),
}

/// What `status` reports; each field is observed, none inferred from a request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServiceStatus {
    pub installed: bool,
    pub loaded: bool,
    pub active: bool,
    pub pid: Option<u32>,
}

/// The LaunchAgent plist plus the `launchctl` that loads it, for one user.
pub struct LaunchAgentService<L = SystemLaunchctl> {
    backend: FilesystemLaunchAgentBackend,
    executable: PathBuf,
    uid: u32,
    launchctl: L,
}

impl<L: Launchctl> LaunchAgentService<L> {
    /// `<home>/Library/LaunchAgents/<label>.plist` for `executable`, in `gui/<uid>`.
    pub fn new(
        home: &Path,
        label: &str,
        executable: impl Into<PathBuf>,
        uid: u32,
        launchctl: L,
    ) -> Self {
        Self {
            backend: FilesystemLaunchAgentBackend::from_home(home, label),
            executable: executable.into(),
            uid,
            launchctl,
        }
    }

    fn domain(&self) -> String {
        format!("gui/{}", self.uid)
    }

    fn target(&self) -> String {
        format!("{}/{}", self.domain(), self.label())
    }

    fn launchctl(&self, args: &[&str]) -> Result<LaunchctlOutput, ServiceError> {
        run_launchctl(&self.launchctl, args)
    }

    fn check(&self, args: &[&str]) -> Result<(), ServiceError> {
        let output = self.launchctl(args)?;
        if output.success() {
            Ok(())
        } else {
            Err(refused(output))
        }
    }

    /// `launchctl print`: the loaded service's description, or `Ok(None)` when it is not loaded.
    fn print(&self) -> Result<Option<LaunchctlOutput>, ServiceError> {
        print_target(&self.launchctl, &self.target())
    }

    fn read_plist(&self) -> Result<Option<String>, ServiceError> {
        self.backend.read_plist().map_err(ServiceError::Autostart)
    }

    /// The plist must exist and be Tessera's before `launchctl` is asked to load it.
    fn require_installed(&self) -> Result<(), ServiceError> {
        match self.read_plist()? {
            None => Err(ServiceError::NotInstalled(
                self.backend.plist_path().to_owned(),
            )),
            Some(contents) if !self.manages(&contents) => {
                Err(ServiceError::Foreign(self.backend.plist_path().to_owned()))
            }
            Some(_) => Ok(()),
        }
    }

    fn manages(&self, contents: &str) -> bool {
        is_managed_launch_agent_plist(contents, self.label())
    }

    /// Loads the agent unless launchd already has it. `RunAtLoad` starts it.
    fn bootstrap(&self) -> Result<(), ServiceError> {
        if self.print()?.is_some() {
            return Ok(());
        }
        let plist = self.backend.plist_path().to_string_lossy().into_owned();
        self.check(&["bootstrap", &self.domain(), &plist])
    }

    /// Unloads the agent, which stops it; an agent that is not loaded is already stopped.
    /// Returns whether launchd had it loaded.
    fn bootout(&self) -> Result<bool, ServiceError> {
        bootout_agent(&self.launchctl, self.uid, self.label())
    }

    /// Runs one verb against the plist and launchd.
    pub fn run(&self, action: ServiceAction) -> Result<(), ServiceError> {
        match action {
            ServiceAction::Install => {
                if let Some(existing) = self.read_plist()?
                    && !self.manages(&existing)
                {
                    return Err(ServiceError::Foreign(self.backend.plist_path().to_owned()));
                }
                let rendered = render_launch_agent_plist(&self.executable, self.label());
                if self.read_plist()?.as_deref() == Some(rendered.as_str()) {
                    return Ok(());
                }
                self.backend
                    .write_plist_atomic(&rendered)
                    .map_err(ServiceError::Autostart)
            }
            // The plist may already be gone (autostart removes the shared file): the loaded
            // agent is still unloaded. Neither plist nor loaded job: nothing to uninstall.
            ServiceAction::Uninstall => {
                let existing = self.read_plist()?;
                if let Some(existing) = &existing
                    && !self.manages(existing)
                {
                    return Err(ServiceError::Foreign(self.backend.plist_path().to_owned()));
                }
                let was_loaded = self.bootout()?;
                if existing.is_none() && !was_loaded {
                    return Err(ServiceError::NotInstalled(
                        self.backend.plist_path().to_owned(),
                    ));
                }
                self.backend.remove_plist().map_err(ServiceError::Autostart)
            }
            // `enable` lifts an earlier `disable` before loading: launchd refuses to load a
            // disabled label.
            ServiceAction::Enable => {
                self.require_installed()?;
                self.check(&["enable", &self.target()])?;
                self.bootstrap()
            }
            // The override outlives `bootout`, so the agent stays off at the next login.
            ServiceAction::Disable => {
                self.bootout()?;
                self.check(&["disable", &self.target()])
            }
            ServiceAction::Start => {
                self.require_installed()?;
                self.bootstrap()?;
                self.check(&["kickstart", &self.target()])
            }
            ServiceAction::Stop => self.bootout().map(drop),
            ServiceAction::Restart => {
                self.require_installed()?;
                self.bootstrap()?;
                self.check(&["kickstart", "-k", &self.target()])
            }
        }
    }

    /// The observed state, which `status` reports in both plain and JSON form.
    pub fn status(&self) -> Result<ServiceStatus, ServiceError> {
        let installed = self.read_plist()?.is_some();
        let Some(printed) = self.print()? else {
            return Ok(ServiceStatus {
                installed,
                loaded: false,
                active: false,
                pid: None,
            });
        };
        let (active, pid) = parse_print(&printed.stdout);
        Ok(ServiceStatus {
            installed,
            loaded: true,
            active,
            pid,
        })
    }

    /// The label launchd knows the agent by, which the JSON report names.
    pub fn label(&self) -> &str {
        self.backend.label()
    }
}

fn run_launchctl<L: Launchctl + ?Sized>(
    launchctl: &L,
    args: &[&str],
) -> Result<LaunchctlOutput, ServiceError> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    launchctl.run(&args).map_err(ServiceError::Io)
}

fn print_target<L: Launchctl + ?Sized>(
    launchctl: &L,
    target: &str,
) -> Result<Option<LaunchctlOutput>, ServiceError> {
    let output = run_launchctl(launchctl, &["print", target])?;
    match output.code {
        Some(0) => Ok(Some(output)),
        Some(SERVICE_NOT_FOUND) => Ok(None),
        _ => Err(refused(output)),
    }
}

/// Unloads `gui/<uid>/<label>`, which stops it; a label that is not loaded is already
/// stopped. Autostart removes the plist through here too, so launchd's `KeepAlive` does not
/// restart a job whose file is gone. Returns whether the job was loaded. A job whose pid is
/// this very process is left loaded: a bootout would SIGTERM the caller mid-toggle.
pub fn bootout_agent<L: Launchctl + ?Sized>(
    launchctl: &L,
    uid: u32,
    label: &str,
) -> Result<bool, ServiceError> {
    let target = format!("gui/{uid}/{label}");
    let Some(printed) = print_target(launchctl, &target)? else {
        return Ok(false);
    };
    if parse_print(&printed.stdout).1 == Some(std::process::id()) {
        return Ok(true);
    }
    let output = run_launchctl(launchctl, &["bootout", &target])?;
    if output.success() {
        Ok(true)
    } else {
        Err(refused(output))
    }
}

fn refused(output: LaunchctlOutput) -> ServiceError {
    ServiceError::Launchctl {
        code: output.code,
        detail: output.stderr,
    }
}

/// `state = running` and `pid = N` of the service itself: one tab deep, as `launchctl print`
/// indents them, so the nested endpoint blocks do not match.
fn parse_print(stdout: &str) -> (bool, Option<u32>) {
    let field = |name: &str| {
        stdout.lines().find_map(|line| {
            line.strip_prefix('\t')?
                .strip_prefix(name)?
                .strip_prefix(" = ")
        })
    };
    (
        field("state") == Some("running"),
        field("pid").and_then(|pid| pid.parse().ok()),
    )
}
