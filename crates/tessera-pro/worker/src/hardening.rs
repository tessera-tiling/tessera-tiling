// SPDX-License-Identifier: Elastic-2.0
//! Process-level hardening for the layout worker sidecar.
//!
//! One module per mechanism, one [`apply`] per operating system, both answering
//! `Result<HardeningReport, HardeningError>`. On macOS the mechanism is a Seatbelt
//! profile (`macos`). On Linux it restricts ambient authority before reading any
//! untrusted script or IPC:
//! 1. **Landlock** (`landlock`): best-effort ABI (up to v9). Filesystem
//!    read/write/exec is denied; TCP bind/connect is denied; abstract-unix and
//!    signal scoping are enabled where the kernel supports them.
//! 2. **Seccomp-BPF** (`seccomp`, `x32_guard`): deny-list of socket-family creation,
//!    process replacement (`execve`, `execveat`), every SysV IPC call (`shm*`,
//!    `msg*`, `sem*`) and POSIX message-queue naming (`mq_open`, `mq_unlink`),
//!    cross-process signals (the `kill` family and the `fcntl` owner/signal commands),
//!    another process's resource limits (`prlimit64` of any pid but the caller's),
//!    inode metadata by path (`truncate`, `chmod`, `chown`, `utime*`, `*xattr`,
//!    `file_setattr`), tracing and kernel-instrumentation syscalls. This closes
//!    the UDP and raw socket gap on older Landlock ABIs (< v4), shuts off ambient
//!    IPC routes (SysV shared memory, message queues and semaphores: ids are
//!    enumerable integers of the IPC namespace, not capabilities, so create, attach,
//!    control and operate are all denied; POSIX queues are reachable only through a
//!    descriptor `mq_open` returns (the mqueuefs route, opening under `/dev/mqueue`,
//!    is closed by Landlock without an allow-list), and POSIX shared memory and
//!    semaphores only through files under Landlock), closes the
//!    known ways to signal the daemon where Landlock has no signal scope
//!    (< v6, Linux 6.12; it never mediates `prlimit64`, whose limits end in
//!    SIGXCPU, SIGKILL or SIGXFSZ), and covers the metadata no Landlock ABI
//!    does. Not denied: the scheduling and I/O priority of other processes
//!    (`setpriority`, `sched_set*`, `ioprio_set`), which reprioritise the
//!    daemon but cannot signal or kill it.
//! 3. **`PR_SET_NO_NEW_PRIVS`**: enforced before applying filters (both
//!    Landlock and seccompiler guarantee this internally).
//!
//! Degradation: [`apply`] fails closed when Landlock is `NotEnforced` or a
//! filter cannot be installed (the worker then answers `SandboxUnavailable`).
//! A `PartiallyEnforced` Landlock ruleset (any kernel older than Linux 7.1: ABI v9
//! is requested best-effort) is accepted and reported at ERROR level, never as
//! silent success; `landlock::check_floor` records what that leaves open.

#[cfg(target_os = "linux")]
pub mod landlock;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod seccomp;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod x32_guard;

#[cfg(target_os = "linux")]
use self::landlock::{LandlockKernelStatus, RulesetEnforcement};

/// Typed errors produced while establishing the sandbox.
#[derive(Debug, thiserror::Error)]
pub enum HardeningError {
    #[cfg(target_os = "linux")]
    #[error("landlock hardening failed: {0}")]
    Landlock(#[from] ::landlock::RulesetError),
    #[cfg(target_os = "linux")]
    #[error("landlock is not enforced by the running kernel: status is {0:?}")]
    LandlockNotEnforced(LandlockKernelStatus),
    #[cfg(target_os = "linux")]
    #[error("seccomp BPF compilation failed: {0}")]
    SeccompCompile(#[from] seccompiler::BackendError),
    #[cfg(target_os = "linux")]
    #[error("seccomp filter installation failed: {0}")]
    SeccompInstall(#[from] seccompiler::Error),
    /// No seccomp BPF compiler exists for this architecture, so the filter
    /// cannot be built at all: the worker must refuse to run scripts instead of
    /// running them without the filter.
    #[cfg(target_os = "linux")]
    #[error("no seccomp BPF compiler for architecture `{arch}`")]
    UnsupportedArchitecture { arch: String },
    #[cfg(target_os = "macos")]
    #[error("sandbox_init refused the deny-all profile: {0}")]
    SandboxInit(String),
}

/// The effective state of worker process hardening.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardeningReport {
    /// Landlock ruleset enforcement level.
    #[cfg(target_os = "linux")]
    pub landlock_ruleset: RulesetEnforcement,
    /// Whether `PR_SET_NO_NEW_PRIVS` was successfully set.
    #[cfg(target_os = "linux")]
    pub no_new_privs: bool,
    /// Landlock kernel capability status.
    #[cfg(target_os = "linux")]
    pub landlock_status: LandlockKernelStatus,
    /// Effective Landlock ABI negotiated with the kernel (None if unsupported).
    #[cfg(target_os = "linux")]
    pub effective_abi: Option<u32>,
    /// The Seatbelt profile the process entered.
    #[cfg(target_os = "macos")]
    pub seatbelt_profile: &'static str,
}

#[cfg(target_os = "linux")]
impl HardeningReport {
    /// True when Landlock is fully enforced and `PR_SET_NO_NEW_PRIVS` is set. Seccomp needs no
    /// flag: `apply` fails unless its filter is installed.
    pub fn is_fully_hardened(&self) -> bool {
        self.landlock_ruleset == RulesetEnforcement::FullyEnforced && self.no_new_privs
    }
}

#[cfg(target_os = "macos")]
impl HardeningReport {
    /// True once the deny-all profile is entered: `apply` fails otherwise.
    pub fn is_fully_hardened(&self) -> bool {
        true
    }
}

/// Seccomp filters [`apply`] installs: the `clone3` ENOSYS filter, then the main
/// deny-list. It is the length of the array `seccomp::apply` installs from, so a
/// filter cannot be added or dropped without updating it; tests compare it with
/// `Seccomp_filters` in `/proc/<pid>/status`.
#[cfg(target_os = "linux")]
pub const FILTER_COUNT: u32 = 2;

/// Applies Landlock and seccomp-BPF hardening to the calling process.
///
/// Must be invoked early in worker startup, before spawning worker threads
/// and before reading any frames from stdin.
#[cfg(target_os = "linux")]
pub fn apply() -> Result<HardeningReport, HardeningError> {
    let report = landlock::apply()?;
    seccomp::apply()?;

    if !report.is_fully_hardened() {
        // CONVENTIONS: A missing or partial protection is reported, never a
        // silent success. Traced at ERROR so stderr retains the evidence even
        // with the worker subscriber's max_level=ERROR filter.
        tracing::error!(
            hardening = ?report,
            "layout worker started with partial process-level sandbox (degraded kernel: \
             Landlock ABI {} reached, {} requested)",
            report.effective_abi.unwrap_or(0),
            landlock::REQUESTED_ABI as u32,
        );
    } else {
        tracing::debug!(
            hardening = ?report,
            "layout worker process sandbox fully enforced"
        );
    }

    Ok(report)
}

/// Confines the whole process; call it on the main thread before reading any frame.
///
/// # Errors
///
/// [`HardeningError::SandboxInit`] when the system does not enter the profile; the process
/// is then unconfined and must not evaluate scripts.
#[cfg(target_os = "macos")]
pub fn apply() -> Result<HardeningReport, HardeningError> {
    macos::apply()
}
