// SPDX-License-Identifier: GPL-3.0-or-later
//! The OS mechanism behind the plugin-trust rule of `tessera-ui` (`tessera_ui::trust`):
//! the ids and `AT_SECURE` of this process, composed with the privilege-tool markers into a
//! [`Privilege`] (`compose`), and the descriptor open and the mode and owner read that
//! [`verify`] hands to the shared check. The rule itself (`judge`, `verify`, the value
//! types) is neutral and lives in `tessera-ui`; a plugin gets the privilege as the
//! `ProcessTrust` of its session facts (`platform::ui`).

#![allow(unsafe_code)]
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{Mode, OFlags};
pub use tessera_ui::trust::{FileFacts, FileKind, TrustError, Verified, judge, report_path};

/// Whether this process runs in a privilege-changing context. A value, not a call,
/// so the decision that depends on it is testable without a setuid binary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Privilege {
    /// The kernel's `AT_SECURE` auxiliary value: set for setuid/setgid binaries and file
    /// capabilities, and by some security modules.
    pub at_secure: bool,
    pub uid: u32,
    pub euid: u32,
    /// The saved set-user id: root in a setuid binary that dropped `euid` back to `uid`.
    pub suid: u32,
    pub gid: u32,
    pub egid: u32,
    /// The saved set-group id.
    pub sgid: u32,
    /// The process runs as root with the environment of the unprivileged user that
    /// called it (`sudo`).
    pub sudo: bool,
}

impl Privilege {
    /// Whether the environment of this process cannot be trusted to name code to load:
    /// a privilege boundary was crossed (setuid/setgid, a saved id that differs from the
    /// effective one, or `sudo`), so the variables an unprivileged caller set must not
    /// decide where code comes from.
    #[must_use]
    pub const fn is_elevated(&self) -> bool {
        self.at_secure
            || self.uid != self.euid
            || self.euid != self.suid
            || self.gid != self.egid
            || self.egid != self.sgid
            || self.sudo
    }
}

/// The privilege of a process from the ids and the `AT_SECURE` answer its caller read, so
/// the fail-closed rule lives once and is testable without a setuid binary. `users` and
/// `groups` are the saved ids, `None` when the kernel did not answer (a privilege
/// boundary); the `real_effective_*` pairs are the fallback when they are unknown; `var`
/// reads an environment variable.
#[must_use]
pub fn compose(
    at_secure: bool,
    users: Option<(u32, u32, u32)>,
    groups: Option<(u32, u32, u32)>,
    real_effective_user: (u32, u32),
    real_effective_group: (u32, u32),
    var: impl Fn(&str) -> Option<String>,
) -> Privilege {
    let ((uid, euid, suid), user_known) =
        resolve_ids(users, real_effective_user.0, real_effective_user.1);
    let ((gid, egid, sgid), group_known) =
        resolve_ids(groups, real_effective_group.0, real_effective_group.1);
    Privilege {
        // An unknown saved id is treated as a privilege boundary (fail closed).
        at_secure: at_secure || !(user_known && group_known),
        uid,
        euid,
        suid,
        gid,
        egid,
        sgid,
        sudo: sudo_session(uid, euid, var),
    }
}

/// The real, effective and saved ids and whether the saved ones are known. Unknown saved
/// ids (the kernel refused `getresuid`/`getresgid`) fall back to the real and effective
/// ids, flagged as unknown so the caller treats the process as elevated: fail closed.
const fn resolve_ids(
    saved: Option<(u32, u32, u32)>,
    real: u32,
    effective: u32,
) -> ((u32, u32, u32), bool) {
    match saved {
        Some(ids) => (ids, true),
        None => ((real, effective, effective), false),
    }
}

/// Whether the process was started through a privilege tool (`sudo`, `doas`, `pkexec`) on
/// behalf of another user. Two signals, both fail closed:
///
/// - a root real or effective id with one of the tool's marker variables;
/// - an invoker id (`SUDO_UID`, `PKEXEC_UID`) that is not the user this process runs as, which
///   also catches `sudo -u <user>`: its ids are the target's, with no `AT_SECURE`.
///
/// The markers can only switch the override off, never on, so an attacker setting them gains
/// nothing. `var` returns a variable's value, `None` when unset.
fn sudo_session(uid: u32, euid: u32, var: impl Fn(&str) -> Option<String>) -> bool {
    const MARKERS: [&str; 5] = [
        "SUDO_UID",
        "SUDO_USER",
        "SUDO_COMMAND",
        "DOAS_USER",
        "PKEXEC_UID",
    ];
    let root = euid == 0 || uid == 0;
    if root && MARKERS.into_iter().any(|marker| var(marker).is_some()) {
        return true;
    }
    ["SUDO_UID", "PKEXEC_UID"].into_iter().any(|invoker| {
        var(invoker).is_some_and(|value| !value.parse::<u32>().is_ok_and(|id| id == uid))
    })
}

/// The privilege of this process, from the real environment.
#[must_use]
pub fn current(var: impl Fn(&str) -> Option<String>) -> Privilege {
    compose(
        at_secure(),
        saved_user_ids(),
        saved_group_ids(),
        (real_uid(), effective_uid()),
        (real_gid(), effective_gid()),
        var,
    )
}

/// The real user id.
fn real_uid() -> u32 {
    // SAFETY: getuid takes no arguments and cannot fail.
    unsafe { libc::getuid() }
}

/// The effective user id.
fn effective_uid() -> u32 {
    // SAFETY: geteuid takes no arguments and cannot fail.
    unsafe { libc::geteuid() }
}

/// The real group id.
fn real_gid() -> u32 {
    // SAFETY: getgid takes no arguments and cannot fail.
    unsafe { libc::getgid() }
}

/// The effective group id.
fn effective_gid() -> u32 {
    // SAFETY: getegid takes no arguments and cannot fail.
    unsafe { libc::getegid() }
}

/// The saved user ids (`getresuid`), or `None` when the kernel does not answer.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn saved_user_ids() -> Option<(u32, u32, u32)> {
    let (mut uid, mut euid, mut suid) = (0, 0, 0);
    // SAFETY: getresuid writes three ids into the stack variables above and nothing else.
    let status = unsafe { libc::getresuid(&mut uid, &mut euid, &mut suid) };
    (status == 0).then_some((uid, euid, suid))
}

/// Other unixes have no saved-id call the module can use; the effective id stands in and
/// [`at_secure`] carries the setuid decision.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn saved_user_ids() -> Option<(u32, u32, u32)> {
    let euid = effective_uid();
    Some((real_uid(), euid, euid))
}

/// The saved group ids (`getresgid`), or `None` when the kernel does not answer.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn saved_group_ids() -> Option<(u32, u32, u32)> {
    let (mut gid, mut egid, mut sgid) = (0, 0, 0);
    // SAFETY: getresgid writes three ids into the stack variables above and nothing else.
    let status = unsafe { libc::getresgid(&mut gid, &mut egid, &mut sgid) };
    (status == 0).then_some((gid, egid, sgid))
}

/// See [`saved_user_ids`] for the other unixes.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn saved_group_ids() -> Option<(u32, u32, u32)> {
    let egid = effective_gid();
    Some((real_gid(), egid, egid))
}

/// Whether the kernel marked this process as having crossed a privilege boundary:
/// `AT_SECURE` on Linux and Android.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn at_secure() -> bool {
    // SAFETY: getauxval takes an integer and reads kernel-provided ELF auxiliary
    // vectors; it cannot fail or touch process memory.
    unsafe { libc::getauxval(libc::AT_SECURE) != 0 }
}

/// `issetugid()` on macOS, iOS and the BSDs: true after a setuid/setgid exec or a change
/// of the ids, which the dynamic loader treats like `AT_SECURE`.
#[cfg(any(
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "openbsd",
    target_os = "netbsd"
))]
fn at_secure() -> bool {
    // SAFETY: issetugid takes no arguments, cannot fail and touches no memory.
    unsafe { libc::issetugid() != 0 }
}

/// Any other unix has no call this module can trust to answer, so the process is
/// treated as elevated: the overrides are ignored (fail closed).
#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "openbsd",
    target_os = "netbsd"
)))]
fn at_secure() -> bool {
    true
}

/// Resolves `path` (symlinks followed), opens the file once and refuses it, or a directory
/// it is reached through, that `user` cannot trust ([`judge`]); the rule is
/// [`tessera_ui::trust::verify`], this supplies the descriptor open and the mode and owner
/// of a [`Metadata`](std::fs::Metadata). Nothing is mapped: the caller hands
/// [`Verified::file`] to the loader as `/proc/self/fd/<n>` and keeps it open for the life of
/// the mapping.
///
/// # Errors
///
/// [`TrustError::Missing`] when nothing is there (a dangling link included),
/// [`TrustError::Unsafe`] naming the offending object,
/// [`TrustError::CannotOpen`] when the file system refuses to open it.
pub fn verify(path: &Path, user: u32, home: Option<&Path>) -> Result<Verified, TrustError> {
    tessera_ui::trust::verify(
        path,
        user,
        home,
        |resolved| {
            // `NOFOLLOW`: the path is already resolved, so a link here was planted meanwhile;
            // `NONBLOCK`: a FIFO swapped in must not park the caller in `open`.
            rustix::fs::open(
                resolved,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map(File::from)
            .map_err(std::io::Error::from)
        },
        |metadata| (metadata.mode(), metadata.uid()),
    )
}
