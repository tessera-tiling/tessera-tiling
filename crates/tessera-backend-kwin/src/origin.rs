// SPDX-License-Identifier: GPL-3.0-or-later
//! Who may speak for `org.kde.KWin`: the origin gate ([`PeerOrigin`]) and the process attestation
//! behind the daemon's gate ([`OwnerProcessOrigin`]). The bus names the connection; this module
//! decides whether the process behind it is the compositor. The service only asks the gate.

use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::Arc;

use rustix::event::{PollFd, PollFlags, Timespec};

use crate::KWinIpcError;

/// The compositor's well-known bus name; its owner is the only peer the service serves.
pub const KWIN_NAME: &str = "org.kde.KWin";

/// Whether a bus peer may open a session, and why not when it may not.
///
/// The session bus stamps every message with the sender's unique name and reports which
/// unique name owns `org.kde.KWin`. That identifies *which connection* speaks, never
/// *which executable* it is: any process of the same user can own a well-known name, so
/// name ownership is not proof of origin. The library default gate ([`UnverifiableOrigin`])
/// admits nobody and the integration stays unavailable with that reason, instead of
/// accepting a same-user impostor; the daemon installs [`OwnerProcessOrigin`].
///
/// A gate that can attest a peer replaces it; the port keeps that decision out of the
/// protocol code, and it is a Rust API only, never a setting or an environment variable.
pub trait PeerOrigin: Send + Sync {
    /// Whether `peer` (the bus-stamped unique name) may open a session. `owner` is the
    /// unique name that currently owns `org.kde.KWin`. `Err` carries the reason the peer
    /// is refused.
    fn authorize(&self, peer: &str, owner: &str) -> Result<(), KWinIpcError>;
}

/// The library's default origin gate: it admits nobody.
///
/// The bus proves which connection owns `org.kde.KWin`, not which executable that
/// connection is. A caller that cannot attest its peer keeps this gate and the KWin
/// integration stays unavailable with that reason rather than accepting a same-user
/// impostor. The daemon installs [`OwnerProcessOrigin`] instead.
pub struct UnverifiableOrigin;

impl PeerOrigin for UnverifiableOrigin {
    fn authorize(&self, peer: &str, _owner: &str) -> Result<(), KWinIpcError> {
        Err(KWinIpcError::UnverifiableOrigin {
            peer: peer.to_owned(),
        })
    }
}

/// Absolute paths of the executables accepted as the compositor (`/proc/<pid>/exe` target). This
/// backend is Wayland-only: Plasma 6.8 ships no `kwin_x11`.
const KWIN_EXECUTABLES: [&str; 1] = ["/usr/bin/kwin_wayland"];

/// What the kernel appends to the `exe` link of a process whose binary was replaced or removed.
const DELETED_SUFFIX: &str = " (deleted)";

/// Owner and permission bits of an executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExeStat {
    pub uid: u32,
    pub mode: u32,
}

/// Reads the [`ExeStat`] of a path (injected so tests need no root-owned binary).
pub type ExeStatter = Arc<dyn Fn(&std::path::Path) -> io::Result<ExeStat> + Send + Sync>;

/// The process behind a bus connection: its pid and, when the bus gives one, the pidfd
/// (`ProcessFD` of `GetConnectionCredentials`) that names that same process for its whole life.
pub struct PeerProcess {
    pub pid: u32,
    pub pidfd: Option<OwnedFd>,
}

/// Resolves a unique bus name to the process behind that connection.
pub type PidResolver = Arc<dyn Fn(&str) -> Result<PeerProcess, KWinIpcError> + Send + Sync>;

/// Reads the target of a `/proc/<pid>/exe` link (injected so tests can make it unreadable).
type ExeReader = Arc<dyn Fn(&std::path::Path) -> io::Result<std::path::PathBuf> + Send + Sync>;

/// Capability number 23 (`CAP_SYS_NICE`), the file capability `kwin_wayland` is installed with.
const CAP_SYS_NICE_BIT: u64 = 1 << 23;

/// `comm` of the compositor, as `/proc/<pid>/status` reports it.
const KWIN_COMM: &str = "kwin_wayland";

/// Admits the owner of `org.kde.KWin` only when its process is a KWin binary run by the
/// caller's own user. Everything it cannot read or resolve refuses (fail-closed).
///
/// The pid comes from the bus and the `/proc/<pid>` reads follow it, so the pid can be reused in
/// between. The reads are pinned to the process the bus named: with `ProcessFD` (a pidfd from
/// `GetConnectionCredentials`) the pidfd is taken first and must not become readable (it does so
/// on exit) after the reads; without it, the process `start_time` must be the same before and
/// after them. The pidfd closes the reuse window; the start time only narrows it.
///
/// This is a best-effort check, not executable attestation: it reads the `/proc/<pid>/exe` path
/// and the binary's owner and mode. Neither pin proves which binary runs under the connection: a
/// process can connect, fork a child that keeps speaking on the shared socket, and `exec` the
/// genuine KWin binary in the connecting pid, which the bus still reports. That stays within the
/// same-user trust boundary.
///
/// `kwin_wayland` is installed with the file capability `CAP_SYS_NICE=+ep`, which makes the
/// process non-dumpable: a same-user caller without `CAP_SYS_PTRACE` gets `EACCES` on
/// `/proc/<pid>/exe` (the kernel's `PTRACE_MODE_READ_FSCREDS` check). Only then (never for any
/// other read error) the executable path cannot be attested and a weaker proof applies: the
/// process must be named `kwin_wayland`, run as the caller's uid with `CAP_SYS_NICE` permitted
/// and effective, and share the caller's user namespace (`/proc/<pid>/{uid,gid}_map` equal the
/// caller's). Outside a user namespace an unprivileged process only holds that capability by
/// executing a file root gave the file capability, unless the session grants `CAP_SYS_NICE` as
/// ambient (`pam_cap` with an ambient set): then every user process holds it, and the
/// capability proves nothing. The fallback therefore refuses when this daemon's own `CapPrm`
/// or `CapAmb` contains `CAP_SYS_NICE` (or cannot be read). It still does not prove *which*
/// such binary runs, and the name is only a label any process can set.
///
/// `/proc` and the pid lookup are injected so tests use a fake root; install it with
/// `KWinIpcClient::with_origin` or `KWinWaylandAdapter::with_origin`. The daemon (`tessera-app`)
/// installs it; the library default stays [`UnverifiableOrigin`].
pub struct OwnerProcessOrigin {
    pid_of: PidResolver,
    stat: ExeStatter,
    exe_of: ExeReader,
    proc_root: std::path::PathBuf,
    /// This process's own `status` (tests point it at a fake).
    own_status: std::path::PathBuf,
    uid: u32,
}

impl OwnerProcessOrigin {
    pub fn new(
        pid_of: PidResolver,
        stat: ExeStatter,
        proc_root: std::path::PathBuf,
        uid: u32,
    ) -> Self {
        Self {
            pid_of,
            stat,
            exe_of: Arc::new(|link| std::fs::read_link(link)),
            proc_root,
            own_status: "/proc/self/status".into(),
            uid,
        }
    }

    /// The real `/proc`, the caller's uid, and `GetConnectionUnixProcessID` asked on a
    /// session-bus connection of its own. [`PeerOrigin::authorize`] runs inside a handler of the
    /// serving connection, whose runtime thread it blocks: a connection that depended on that
    /// thread would never answer. The lookup therefore runs on a short-lived thread that drives
    /// its own connection with `zbus::block_on`.
    pub fn for_session_bus() -> Result<Self, KWinIpcError> {
        use std::os::unix::fs::MetadataExt;
        let uid = std::fs::metadata("/proc/self")
            .map_err(|error| KWinIpcError::ProcessLookup(format!("cannot read own uid: {error}")))?
            .uid();
        let pid_of: PidResolver = Arc::new(|name| {
            let name = name.to_owned();
            std::thread::spawn(move || {
                zbus::block_on(async {
                    let connection = zbus::Connection::session().await.map_err(|error| {
                        KWinIpcError::ProcessLookup(format!(
                            "cannot open a bus connection: {error}"
                        ))
                    })?;
                    let bus = zbus::fdo::DBusProxy::new(&connection)
                        .await
                        .map_err(|error| KWinIpcError::ProcessLookup(error.to_string()))?;
                    let name = zbus::names::BusName::try_from(name)
                        .map_err(|error| KWinIpcError::ProcessLookup(error.to_string()))?;
                    let credentials = bus
                        .get_connection_credentials(name)
                        .await
                        .map_err(|error| KWinIpcError::ProcessLookup(error.to_string()))?;
                    let pid = credentials.process_id().ok_or_else(|| {
                        KWinIpcError::ProcessLookup(
                            "the bus gave no pid for the connection".to_owned(),
                        )
                    })?;
                    // A clone: the credentials keep their own fd, and the pin must outlive them.
                    let pidfd = credentials
                        .process_fd()
                        .map(|fd| {
                            fd.as_fd()
                                .try_clone_to_owned()
                                .map_err(|error| KWinIpcError::ProcessLookup(error.to_string()))
                        })
                        .transpose()?;
                    Ok(PeerProcess { pid, pidfd })
                })
            })
            .join()
            .unwrap_or_else(|_| {
                Err(KWinIpcError::ProcessLookup(
                    "the pid lookup thread panicked".to_owned(),
                ))
            })
        });
        let stat: ExeStatter = Arc::new(|path| {
            let meta = std::fs::metadata(path)?;
            Ok(ExeStat {
                uid: meta.uid(),
                mode: meta.mode(),
            })
        });
        Ok(Self::new(pid_of, stat, "/proc".into(), uid))
    }
}

/// What ties the `/proc/<pid>` reads to the process the bus named, so a reused pid is refused.
enum ProcessPin {
    /// A pidfd names one process for its whole life: it becomes readable when that process
    /// exits and stays readable, whatever the pid is reused for later.
    PidFd(OwnedFd),
    /// The `start_time` (field 22 of `stat`) read before the other reads. A reused pid almost
    /// always has a different one; equal values narrow the window but do not close it.
    StartTime(u64),
}

impl ProcessPin {
    fn take(pid: u32, pidfd: Option<OwnedFd>, dir: &std::path::Path) -> Result<Self, KWinIpcError> {
        let Some(fd) = pidfd else {
            tessera_backend::trace::log_lost_integration(
                crate::adapter::KWIN_WAYLAND_SLUG,
                &format_args!(
                    "the bus gave no ProcessFD: pinning pid by start time only pid={}",
                    pid
                ),
            );
            return Ok(Self::StartTime(read_start_time(dir, pid)?));
        };
        if pidfd_exited(&fd, pid)? {
            return Err(KWinIpcError::ProcessAttestation(format!(
                "pid {pid} exited before it was checked"
            )));
        }
        Ok(Self::PidFd(fd))
    }

    fn still_names(&self, pid: u32, dir: &std::path::Path) -> Result<(), KWinIpcError> {
        match self {
            Self::PidFd(fd) if pidfd_exited(fd, pid)? => Err(KWinIpcError::ProcessAttestation(
                format!("pid {pid} exited while it was checked"),
            )),
            Self::PidFd(_) => Ok(()),
            Self::StartTime(start) if read_start_time(dir, pid)? != *start => {
                Err(KWinIpcError::ProcessAttestation(format!(
                    "pid {pid} was recycled while it was checked"
                )))
            }
            Self::StartTime(_) => Ok(()),
        }
    }
}

/// Whether a pidfd has become readable, which the kernel does when its process exits.
fn pidfd_exited(fd: &OwnedFd, pid: u32) -> Result<bool, KWinIpcError> {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    let now = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    rustix::event::poll(&mut fds, Some(&now)).map_err(|error| {
        KWinIpcError::ProcessAttestation(format!("cannot poll the pidfd of pid {pid}: {error}"))
    })?;
    Ok(!fds[0].revents().is_empty())
}

/// The `start_time` of a process, from `stat`. `comm` may hold spaces and parentheses, so the
/// fields resume after the last `)`: `start_time` is field 22, the 19th after `state`.
fn read_start_time(dir: &std::path::Path, pid: u32) -> Result<u64, KWinIpcError> {
    let stat = std::fs::read_to_string(dir.join("stat")).map_err(|error| {
        KWinIpcError::ProcessAttestation(format!(
            "cannot read the start time of pid {pid}: {error}"
        ))
    })?;
    stat.rsplit_once(')')
        .and_then(|(_, fields)| fields.split_whitespace().nth(19))
        .and_then(|field| field.parse().ok())
        .ok_or_else(|| {
            KWinIpcError::ProcessAttestation(format!("cannot parse the start time of pid {pid}"))
        })
}

impl PeerOrigin for OwnerProcessOrigin {
    fn authorize(&self, peer: &str, owner: &str) -> Result<(), KWinIpcError> {
        use std::os::unix::fs::MetadataExt;
        if peer != owner {
            return Err(KWinIpcError::PeerNotOwner {
                peer: peer.to_owned(),
            });
        }
        let PeerProcess { pid, pidfd } = (self.pid_of)(owner)?;
        let dir = self.proc_root.join(pid.to_string());
        // Taken before the first `/proc` read, so every read after it is checked against it.
        let pin = ProcessPin::take(pid, pidfd, &dir)?;
        match (self.exe_of)(&dir.join("exe")) {
            Ok(exe) => self.attest_binary(pid, &exe)?,
            // A non-dumpable process (`kwin_wayland` under its file capability) hides its `exe`
            // link from a caller without `CAP_SYS_PTRACE`: attest it by its capability instead.
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                self.attest_file_capability(&dir).map_err(|why| {
                    KWinIpcError::ProcessAttestation(format!(
                        "cannot read the executable of pid {pid}: {error}, and the process {why}"
                    ))
                })?
            }
            Err(error) => {
                return Err(KWinIpcError::ProcessAttestation(format!(
                    "cannot read the executable of pid {pid}: {error}"
                )));
            }
        }
        let owner_uid = std::fs::metadata(&dir)
            .map_err(|error| {
                KWinIpcError::ProcessAttestation(format!(
                    "cannot read the owner of pid {pid}: {error}"
                ))
            })?
            .uid();
        if owner_uid != self.uid {
            return Err(KWinIpcError::ProcessAttestation(format!(
                "pid {pid} belongs to uid {owner_uid}, not {}",
                self.uid
            )));
        }
        pin.still_names(pid, &dir)
    }
}

impl OwnerProcessOrigin {
    /// Replaces how the `exe` link of a process is read (tests simulate an unreadable one).
    #[cfg(test)]
    fn with_exe_reader(mut self, exe_of: ExeReader) -> Self {
        self.exe_of = exe_of;
        self
    }

    /// Replaces the file this daemon's own capabilities are read from.
    #[cfg(test)]
    fn with_own_status(mut self, path: std::path::PathBuf) -> Self {
        self.own_status = path;
        self
    }

    /// The `exe` target must be a root-owned, non-group/other-writable KWin binary.
    fn attest_binary(&self, pid: u32, exe: &std::path::Path) -> Result<(), KWinIpcError> {
        let exe = exe.to_str().unwrap_or_default();
        if exe.ends_with(DELETED_SUFFIX) {
            return Err(KWinIpcError::ProcessAttestation(format!(
                "pid {pid} runs a KWin binary that was replaced or removed ({exe}): restart the session"
            )));
        }
        if !KWIN_EXECUTABLES.contains(&exe) {
            return Err(KWinIpcError::ProcessAttestation(format!(
                "pid {pid} runs {exe:?}, not KWin"
            )));
        }
        let binary = (self.stat)(std::path::Path::new(exe)).map_err(|error| {
            KWinIpcError::ProcessAttestation(format!("cannot stat {exe}: {error}"))
        })?;
        if binary.uid != 0 || binary.mode & 0o022 != 0 {
            return Err(KWinIpcError::ProcessAttestation(format!(
                "{exe} is not a root-owned, non-group/other-writable binary"
            )));
        }
        Ok(())
    }

    /// The capability proves a binary only when this daemon does not hold it where a child
    /// would get it: refuses on `CapPrm` or `CapAmb` with `CAP_SYS_NICE`, or when any of the
    /// two lines cannot be read. `CapInh` is not checked: `capabilities(7)` gives
    /// `pP' = (pI & fI) | (fP & bset) | pA`, so an inheritable bit alone grants an arbitrary
    /// binary nothing (it only matters for files that set `fI`) and cannot raise the ambient set.
    fn require_capability_to_be_scarce(&self) -> Result<(), KWinIpcError> {
        let own = std::fs::read_to_string(&self.own_status).map_err(|error| {
            KWinIpcError::ProcessAttestation(format!(
                "cannot read this daemon's capabilities: {error}"
            ))
        })?;
        for key in ["CapPrm", "CapAmb"] {
            let caps = own
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
                .and_then(|hex| u64::from_str_radix(hex.trim(), 16).ok())
                .ok_or_else(|| {
                    KWinIpcError::ProcessAttestation(format!("cannot read this daemon's {key}"))
                })?;
            if caps & CAP_SYS_NICE_BIT != 0 {
                return Err(KWinIpcError::ProcessAttestation(format!(
                    "is not attestable by CAP_SYS_NICE: this session grants the capability to the daemon itself ({key})"
                )));
            }
        }
        Ok(())
    }

    /// The weaker proof for a process whose `exe` link is unreadable. `status`, `uid_map` and
    /// `gid_map` stay world-readable for a non-dumpable process. It must carry `CAP_SYS_NICE`
    /// as permitted and effective capability, which an unprivileged same-user process obtains
    /// only by executing a file that root gave that file capability, and no user namespace may
    /// stand between us (there `unshare -Ur` would grant every capability). It must also run
    /// as our uid and be named `kwin_wayland` (a name any process can set, so it only
    /// complements the capability). It does not prove which capable binary runs.
    fn attest_file_capability(&self, dir: &std::path::Path) -> Result<(), KWinIpcError> {
        self.require_capability_to_be_scarce()?;
        let status = std::fs::read_to_string(dir.join("status")).map_err(|error| {
            KWinIpcError::ProcessAttestation(format!("cannot be inspected: {error}"))
        })?;
        let field = |key: &str| {
            status
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
                .map(str::trim)
        };
        if field("Name") != Some(KWIN_COMM) {
            return Err(KWinIpcError::ProcessAttestation(format!(
                "is not named {KWIN_COMM}"
            )));
        }
        let uids: Vec<u32> = field("Uid")
            .unwrap_or_default()
            .split_whitespace()
            .map_while(|uid| uid.parse().ok())
            .collect();
        if uids.len() != 4 || uids.iter().any(|uid| *uid != self.uid) {
            return Err(KWinIpcError::ProcessAttestation(format!(
                "does not run as uid {} (Uid: {uids:?})",
                self.uid
            )));
        }
        for key in ["CapPrm", "CapEff"] {
            let caps = field(key).and_then(|hex| u64::from_str_radix(hex, 16).ok());
            if caps.is_none_or(|caps| caps & CAP_SYS_NICE_BIT == 0) {
                return Err(KWinIpcError::ProcessAttestation(format!(
                    "does not hold CAP_SYS_NICE ({key})"
                )));
            }
        }
        for map in ["uid_map", "gid_map"] {
            let theirs = std::fs::read_to_string(dir.join(map));
            let ours = std::fs::read_to_string(std::path::Path::new("/proc/self").join(map));
            match (theirs, ours) {
                (Ok(theirs), Ok(ours)) if theirs == ours => {}
                (Ok(_), Ok(_)) => {
                    return Err(KWinIpcError::ProcessAttestation(
                        "runs in another user namespace".to_owned(),
                    ));
                }
                (Err(error), _) | (_, Err(error)) => {
                    return Err(KWinIpcError::ProcessAttestation(format!(
                        "user namespace cannot be compared ({map}): {error}"
                    )));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod fixtures {
    use super::*;
    pub(super) use std::os::unix::fs::{MetadataExt, symlink};
    pub(super) const OWNER: &str = ":1.7";

    pub(super) fn root_owned() -> ExeStatter {
        Arc::new(|_| {
            Ok(ExeStat {
                uid: 0,
                mode: 0o755,
            })
        })
    }

    pub(super) fn origin(
        exe: Option<&str>,
        uid_delta: u32,
    ) -> (tempfile::TempDir, OwnerProcessOrigin) {
        origin_with(exe, uid_delta, root_owned())
    }

    pub(super) fn origin_with(
        exe: Option<&str>,
        uid_delta: u32,
        stat: ExeStatter,
    ) -> (tempfile::TempDir, OwnerProcessOrigin) {
        let root = tempfile::tempdir().expect("tempdir");
        let dir = root.path().join("42");
        std::fs::create_dir(&dir).expect("pid dir");
        if let Some(exe) = exe {
            symlink(exe, dir.join("exe")).expect("exe link");
        }
        std::fs::write(dir.join("stat"), stat_line(1_000)).expect("stat");
        let uid = std::fs::metadata(&dir).expect("meta").uid() + uid_delta;
        let pid_of: PidResolver = Arc::new(|_| {
            Ok(PeerProcess {
                pid: 42,
                pidfd: None,
            })
        });
        let origin = OwnerProcessOrigin::new(pid_of, stat, root.path().to_owned(), uid);
        (root, origin)
    }

    pub(super) fn stat_line(start_time: u64) -> String {
        format!(
            "42 (kwin (wayland) x) S 1 42 42 0 -1 4194560 100 0 0 0 1 1 0 0 20 0 1 0 {start_time} 1000 100 18446744073709551615\n"
        )
    }

    pub(super) fn pidfd_of(pid: u32) -> OwnedFd {
        let pid = rustix::process::Pid::from_raw(pid as i32).expect("a positive pid");
        rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()).expect("pidfd_open")
    }

    pub(super) fn non_dumpable(
        name: &str,
        uid_delta: u32,
        cap_prm: u64,
        cap_eff: u64,
        uid_map: Option<&str>,
    ) -> (tempfile::TempDir, OwnerProcessOrigin) {
        let (root, origin) = origin(None, 0);
        let dir = root.path().join("42");
        let uid = origin.uid + uid_delta;
        let status = format!(
            "Name:\t{name}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\nCapPrm:\t{cap_prm:016x}\nCapEff:\t{cap_eff:016x}\n"
        );
        std::fs::write(dir.join("status"), status).expect("status");
        let own_uid_map = std::fs::read_to_string("/proc/self/uid_map").expect("own uid_map");
        std::fs::write(dir.join("uid_map"), uid_map.unwrap_or(&own_uid_map)).expect("uid_map");
        std::fs::copy("/proc/self/gid_map", dir.join("gid_map")).expect("gid_map");
        let own = root.path().join("own_status_default");
        std::fs::write(&own, "CapPrm:\t0\nCapInh:\t0\nCapAmb:\t0\n").expect("own status");
        let origin = origin.with_own_status(own).with_exe_reader(Arc::new(|_| {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        }));
        (root, origin)
    }

    pub(super) const SYS_NICE: u64 = 1 << 23;
}

#[cfg(test)]
mod proc_stat_and_pidfd_tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn a_pid_recycled_during_the_checks_is_refused() {
        let (root, origin) = origin(Some("/usr/bin/kwin_wayland"), 0);
        let stat_path = root.path().join("42").join("stat");
        let origin = origin.with_exe_reader(Arc::new(move |link| {
            std::fs::write(&stat_path, stat_line(2_000)).expect("swap stat");
            std::fs::read_link(link)
        }));
        let verdict = origin.authorize(OWNER, OWNER);
        assert!(
            verdict
                .as_ref()
                .is_err_and(|why| why.to_string().contains("recycled")),
            "{verdict:?}"
        );
    }

    #[test]
    fn a_pid_without_a_readable_start_time_is_refused() {
        let (root, origin) = origin(Some("/usr/bin/kwin_wayland"), 0);
        std::fs::remove_file(root.path().join("42").join("stat")).expect("remove stat");
        let verdict = origin.authorize(OWNER, OWNER);
        assert!(
            verdict
                .as_ref()
                .is_err_and(|why| why.to_string().contains("start time")),
            "{verdict:?}"
        );
    }

    #[test]
    fn a_live_process_pinned_by_its_pidfd_is_accepted() {
        let (_root, origin) = origin(Some("/usr/bin/kwin_wayland"), 0);
        let pidfd = pidfd_of(std::process::id());
        let origin = OwnerProcessOrigin {
            pid_of: Arc::new(move |_| {
                Ok(PeerProcess {
                    pid: 42,
                    pidfd: Some(pidfd.try_clone().expect("clone")),
                })
            }),
            ..origin
        };
        assert_eq!(origin.authorize(OWNER, OWNER), Ok(()));
    }

    #[test]
    fn a_pidfd_of_an_exited_process_is_refused() {
        let mut child = std::process::Command::new("true")
            .spawn()
            .expect("spawn true");
        let pidfd = pidfd_of(child.id());
        rustix::event::poll(
            &mut [rustix::event::PollFd::new(
                &pidfd,
                rustix::event::PollFlags::IN,
            )],
            None,
        )
        .expect("poll pidfd");
        let (_root, origin) = origin(Some("/usr/bin/kwin_wayland"), 0);
        let origin = OwnerProcessOrigin {
            pid_of: Arc::new(move |_| {
                Ok(PeerProcess {
                    pid: 42,
                    pidfd: Some(pidfd.try_clone().expect("clone")),
                })
            }),
            ..origin
        };
        let verdict = origin.authorize(OWNER, OWNER);
        child.wait().expect("reap");
        assert!(
            verdict
                .as_ref()
                .is_err_and(|why| why.to_string().contains("exited")),
            "{verdict:?}"
        );
    }
}

#[cfg(test)]
mod binary_and_owner_validation_tests {
    use super::fixtures::*;
    use super::*;
    use crate::protocol::{KWinPush, KWinReply, KWinResponse};
    use crate::service::{KWinService, OwnerAnswer, Shared, Timeouts};
    use std::sync::OnceLock;

    #[test]
    fn a_kwin_named_binary_outside_the_allow_list_is_refused() {
        let (_root, origin) = origin(Some("/tmp/kwin_wayland"), 0);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn a_binary_not_owned_by_root_is_refused() {
        let stat: ExeStatter = Arc::new(|_| {
            Ok(ExeStat {
                uid: 1000,
                mode: 0o755,
            })
        });
        let (_root, origin) = origin_with(Some("/usr/bin/kwin_wayland"), 0, stat);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn a_group_or_other_writable_binary_is_refused() {
        for mode in [0o775, 0o757] {
            let stat: ExeStatter = Arc::new(move |_| Ok(ExeStat { uid: 0, mode }));
            let (_root, origin) = origin_with(Some("/usr/bin/kwin_wayland"), 0, stat);
            assert!(origin.authorize(OWNER, OWNER).is_err(), "mode {mode:o}");
        }
    }

    #[test]
    fn an_unreadable_binary_is_refused() {
        let stat: ExeStatter = Arc::new(|_| Err(io::Error::other("gone")));
        let (_root, origin) = origin_with(Some("/usr/bin/kwin_wayland"), 0, stat);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn an_upgraded_binary_asks_for_a_session_restart() {
        let (_root, origin) = origin(Some("/usr/bin/kwin_wayland (deleted)"), 0);
        let reason = origin.authorize(OWNER, OWNER).expect_err("refused");
        assert!(
            reason.to_string().contains("restart the session"),
            "{reason}"
        );
    }

    #[test]
    fn the_pid_lookup_runs_outside_the_state_lock() {
        struct Probe(OnceLock<Arc<Shared>>);
        impl PeerOrigin for Probe {
            fn authorize(&self, _peer: &str, _owner: &str) -> Result<(), KWinIpcError> {
                let locked = self.0.get().expect("wired").state_is_locked();
                assert!(!locked, "origin consulted while the state lock is held");
                Err(KWinIpcError::ProcessLookup("probed".to_owned()))
            }
        }
        let probe = Arc::new(Probe(OnceLock::new()));
        let shared = Arc::new(Shared::with_origin(Timeouts::default(), probe.clone()));
        probe.0.set(Arc::clone(&shared)).ok();
        let service = KWinService::new(shared);
        let frame = serde_json::to_string(&KWinPush::Response {
            epoch: 0,
            response: KWinResponse::Refused {
                reason: "x".to_owned(),
            },
        })
        .expect("serialize push");
        let reply = service.ingest(
            Some(OWNER.to_owned()),
            OwnerAnswer::new(Ok(Some(OWNER.to_owned())), 0),
            &frame,
        );
        assert!(
            matches!(&reply, KWinReply::Refused { reason } if reason.contains("probed")),
            "the origin was never consulted: {reply:?}"
        );
    }

    #[test]
    fn a_kwin_binary_of_the_same_user_is_admitted() {
        let (_root, origin) = origin(Some("/usr/bin/kwin_wayland"), 0);
        assert_eq!(origin.authorize(OWNER, OWNER), Ok(()));
    }

    #[test]
    fn another_executable_is_refused() {
        let (_root, origin) = origin(Some("/usr/bin/evil"), 0);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn a_different_uid_is_refused() {
        let (_root, origin) = origin(Some("/usr/bin/kwin_wayland"), 1);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn a_missing_proc_entry_is_refused() {
        let (_root, origin) = origin(None, 0);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn a_peer_that_is_not_the_owner_is_refused() {
        let (_root, origin) = origin(Some("/usr/bin/kwin_wayland"), 0);
        assert!(origin.authorize(":1.9", OWNER).is_err());
    }

    #[test]
    fn a_failed_pid_lookup_is_refused_with_its_cause() {
        let (root, _) = origin(Some("/usr/bin/kwin_wayland"), 0);
        let pid_of: PidResolver =
            Arc::new(|_| Err(KWinIpcError::ProcessLookup("no such connection".into())));
        let origin = OwnerProcessOrigin::new(pid_of, root_owned(), root.path().to_owned(), 0);
        assert_eq!(
            origin.authorize(OWNER, OWNER),
            Err(KWinIpcError::ProcessLookup("no such connection".to_owned()))
        );
    }
}

#[cfg(test)]
mod capability_fallback_tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn a_non_dumpable_kwin_with_its_file_capability_is_admitted() {
        let (_root, origin) = non_dumpable("kwin_wayland", 0, SYS_NICE, SYS_NICE, None);
        assert_eq!(origin.authorize(OWNER, OWNER), Ok(()));
    }

    #[test]
    fn a_non_dumpable_process_without_the_file_capability_is_refused() {
        for (prm, eff) in [(0, 0), (SYS_NICE, 0), (0, SYS_NICE)] {
            let (_root, origin) = non_dumpable("kwin_wayland", 0, prm, eff, None);
            let reason = origin.authorize(OWNER, OWNER).expect_err("refused");
            assert!(reason.to_string().contains("CAP_SYS_NICE"), "{reason}");
        }
    }

    #[test]
    fn the_fallback_refuses_when_the_session_grants_sys_nice_to_the_daemon_itself() {
        for (line, key) in [
            (
                "CapPrm:\t0000000000800000\nCapInh:\t0\nCapAmb:\t0\n",
                "CapPrm",
            ),
            (
                "CapPrm:\t0\nCapInh:\t0\nCapAmb:\t0000000000800000\n",
                "CapAmb",
            ),
        ] {
            let (root, origin) = non_dumpable("kwin_wayland", 0, SYS_NICE, SYS_NICE, None);
            let own = root.path().join("own_status");
            std::fs::write(&own, line).expect("own status");
            let reason = origin
                .with_own_status(own)
                .authorize(OWNER, OWNER)
                .expect_err("refused");
            assert!(reason.to_string().contains(key), "{reason}");
        }
    }

    #[test]
    fn the_fallback_admits_when_the_daemon_holds_sys_nice_only_as_inheritable() {
        let (root, origin) = non_dumpable("kwin_wayland", 0, SYS_NICE, SYS_NICE, None);
        let own = root.path().join("own_status");
        std::fs::write(&own, "CapPrm:\t0\nCapInh:\t0000000000800000\nCapAmb:\t0\n").expect("own");
        assert_eq!(origin.with_own_status(own).authorize(OWNER, OWNER), Ok(()));
    }

    #[test]
    fn the_fallback_refuses_when_any_of_the_daemons_capability_lines_is_unreadable() {
        for line in ["CapPrm:\t0\n", "CapAmb:\t0\n", "CapPrm:\t0\nCapAmb:\tzz\n"] {
            let (root, origin) = non_dumpable("kwin_wayland", 0, SYS_NICE, SYS_NICE, None);
            let own = root.path().join("own_status");
            std::fs::write(&own, line).expect("own status");
            let reason = origin
                .with_own_status(own)
                .authorize(OWNER, OWNER)
                .expect_err("refused");
            assert!(reason.to_string().contains("cannot read"), "{reason}");
        }
    }

    #[test]
    fn the_fallback_refuses_when_the_daemons_own_capabilities_are_unreadable() {
        let (root, origin) = non_dumpable("kwin_wayland", 0, SYS_NICE, SYS_NICE, None);
        let reason = origin
            .with_own_status(root.path().join("missing"))
            .authorize(OWNER, OWNER)
            .expect_err("refused");
        assert!(reason.to_string().contains("capabilities"), "{reason}");
    }

    #[test]
    fn a_non_dumpable_process_with_another_name_is_refused() {
        let (_root, origin) = non_dumpable("evil", 0, SYS_NICE, SYS_NICE, None);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn a_non_dumpable_process_of_another_uid_is_refused() {
        let (_root, origin) = non_dumpable("kwin_wayland", 1, SYS_NICE, SYS_NICE, None);
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }

    #[test]
    fn a_capable_process_of_a_foreign_user_namespace_is_refused() {
        let (_root, origin) = non_dumpable(
            "kwin_wayland",
            0,
            u64::MAX,
            u64::MAX,
            Some("         0       1000          1\n"),
        );
        let reason = origin.authorize(OWNER, OWNER).expect_err("refused");
        assert!(reason.to_string().contains("user namespace"), "{reason}");
    }

    #[test]
    fn an_executable_error_other_than_access_denied_is_refused_without_the_fallback() {
        let (_root, origin) = non_dumpable("kwin_wayland", 0, SYS_NICE, SYS_NICE, None);
        let origin =
            origin.with_exe_reader(Arc::new(|_| Err(io::Error::from(io::ErrorKind::NotFound))));
        assert!(origin.authorize(OWNER, OWNER).is_err());
    }
}

#[cfg(test)]
mod real_proc_tests {
    use super::fixtures::*;
    use super::*;

    const HELPER_ENV: &str = "TESSERA_KWIN_ORIGIN_NON_DUMPABLE_HELPER";

    #[test]
    fn non_dumpable_helper_child() {
        if std::env::var_os(HELPER_ENV).is_none() {
            return;
        }
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
            .expect("PR_SET_DUMPABLE");
        println!("ready");
        let mut sink = String::new();
        while io::stdin().read_line(&mut sink).is_ok_and(|n| n > 0) {}
    }

    #[test]
    fn a_real_non_dumpable_stranger_is_refused() {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        if std::env::var_os(HELPER_ENV).is_some() {
            return;
        }
        let mut child = Command::new(std::env::current_exe().expect("test binary"))
            .args([
                "--exact",
                "origin::real_proc_tests::non_dumpable_helper_child",
                "--nocapture",
            ])
            .env(HELPER_ENV, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn the helper");
        let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
        assert!(
            lines.any(|line| line.is_ok_and(|l| l == "ready")),
            "helper never became ready"
        );
        let pid = child.id();
        let exe = std::fs::read_link(format!("/proc/{pid}/exe"));
        let own_uid = std::fs::metadata("/proc/self").expect("self").uid();
        let pid_of: PidResolver = Arc::new(move |_| Ok(PeerProcess { pid, pidfd: None }));
        let origin = OwnerProcessOrigin::new(pid_of, root_owned(), "/proc".into(), own_uid);
        let verdict = origin.authorize(OWNER, OWNER);
        drop(child.stdin.take());
        child.wait().expect("helper exit");
        let unreadable = exe
            .as_ref()
            .is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied);
        if !unreadable {
            assert!(verdict.is_err(), "{verdict:?}");
            return;
        }
        let reason = verdict.expect_err("a stranger hiding behind non-dumpable must be refused");
        let reason = reason.to_string();
        assert!(
            reason.contains("Permission denied")
                && (reason.contains("not named kwin_wayland") || reason.contains("CAP_SYS_NICE")),
            "{reason}"
        );
    }
}
