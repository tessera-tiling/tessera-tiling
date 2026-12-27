// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared peer attestation contract for local compositor IPC channels.

/// Typed refusal returned by [`PeerAttestor::attest`].
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PeerRefusal {
    /// The peer runs under a different user id than expected.
    #[error("unauthorized peer uid {peer_uid} (expected {expected_uid})")]
    ForeignUid { peer_uid: u32, expected_uid: u32 },
    /// The peer's process identity could not be verified.
    #[error("unverifiable peer origin: {0}")]
    UnverifiableProcess(String),
    /// The peer's executable binary was replaced or deleted.
    #[error("peer executable is no longer present on disk")]
    DeletedExecutable,
    /// The peer's credentials could not be read from the transport.
    #[error("peer credentials unavailable: {0}")]
    CredentialsUnavailable(String),
}

/// Verifies whether a peer `P` on an IPC channel is authorized to speak for the compositor.
pub trait PeerAttestor<P: ?Sized>: Send + Sync {
    /// Checks `peer`, returning `Ok(())` when authorized or a typed [`PeerRefusal`] otherwise.
    fn attest(&self, peer: &P) -> Result<(), PeerRefusal>;
}

/// Absolute paths of the executables accepted as the compositor (`/proc/<pid>/exe` target). This
/// backend is Wayland-only: Plasma 6.8 ships no `kwin_x11`.
const KWIN_EXECUTABLES: [&str; 1] = ["/usr/bin/kwin_wayland"];

/// What the kernel appends to the `exe` link of a process whose binary was replaced or removed.
const DELETED_SUFFIX: &str = " (deleted)";

/// Capability number 23 (`CAP_SYS_NICE`), the file capability `kwin_wayland` is installed with.
const CAP_SYS_NICE_BIT: u64 = 1 << 23;

/// `comm` of the compositor, as `/proc/<pid>/status` reports it.
const KWIN_COMM: &str = "kwin_wayland";

/// The `exe` target must be a root-owned, non-group/other-writable KWin binary.
pub fn attest_kwin_binary(
    pid: u32,
    exe: &std::path::Path,
    stat: impl FnOnce(&std::path::Path) -> std::io::Result<(u32, u32)>,
) -> Result<(), PeerRefusal> {
    let exe = exe.to_str().unwrap_or_default();
    if exe.ends_with(DELETED_SUFFIX) {
        return Err(PeerRefusal::UnverifiableProcess(format!(
            "pid {pid} runs a KWin binary that was replaced or removed ({exe}): restart the session"
        )));
    }
    if !KWIN_EXECUTABLES.contains(&exe) {
        return Err(PeerRefusal::UnverifiableProcess(format!(
            "pid {pid} runs {exe:?}, not KWin"
        )));
    }
    let (uid, mode) = stat(std::path::Path::new(exe))
        .map_err(|error| PeerRefusal::UnverifiableProcess(format!("cannot stat {exe}: {error}")))?;
    if uid != 0 || mode & 0o022 != 0 {
        return Err(PeerRefusal::UnverifiableProcess(format!(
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
fn require_capability_to_be_scarce(own: std::io::Result<String>) -> Result<(), PeerRefusal> {
    let own = own.map_err(|error| {
        PeerRefusal::UnverifiableProcess(format!("cannot read this daemon's capabilities: {error}"))
    })?;
    for key in ["CapPrm", "CapAmb"] {
        let caps = own
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
            .and_then(|hex| u64::from_str_radix(hex.trim(), 16).ok())
            .ok_or_else(|| {
                PeerRefusal::UnverifiableProcess(format!("cannot read this daemon's {key}"))
            })?;
        if caps & CAP_SYS_NICE_BIT != 0 {
            return Err(PeerRefusal::UnverifiableProcess(format!(
                "is not attestable by CAP_SYS_NICE: this session grants the capability to the daemon itself ({key})"
            )));
        }
    }
    Ok(())
}

/// Verify the alternate origin evidence in order. The adapter supplies the observations.
pub fn attest_kwin_capability(
    expected_uid: u32,
    own_status: impl FnOnce() -> std::io::Result<String>,
    peer_status: impl FnOnce() -> std::io::Result<String>,
    namespace_map: impl Fn(&str) -> (std::io::Result<String>, std::io::Result<String>),
) -> Result<(), PeerRefusal> {
    require_capability_to_be_scarce(own_status())?;
    let status = peer_status().map_err(|error| {
        PeerRefusal::UnverifiableProcess(format!("cannot be inspected: {error}"))
    })?;
    let field = |key: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
            .map(str::trim)
    };
    if field("Name") != Some(KWIN_COMM) {
        return Err(PeerRefusal::UnverifiableProcess(format!(
            "is not named {KWIN_COMM}"
        )));
    }
    let uids: Vec<u32> = field("Uid")
        .unwrap_or_default()
        .split_whitespace()
        .map_while(|uid| uid.parse().ok())
        .collect();
    if uids.len() != 4 || uids.iter().any(|uid| *uid != expected_uid) {
        return Err(PeerRefusal::UnverifiableProcess(format!(
            "does not run as uid {} (Uid: {uids:?})",
            expected_uid
        )));
    }
    for key in ["CapPrm", "CapEff"] {
        let caps = field(key).and_then(|hex| u64::from_str_radix(hex, 16).ok());
        if caps.is_none_or(|caps| caps & CAP_SYS_NICE_BIT == 0) {
            return Err(PeerRefusal::UnverifiableProcess(format!(
                "does not hold CAP_SYS_NICE ({key})"
            )));
        }
    }
    for map in ["uid_map", "gid_map"] {
        match namespace_map(map) {
            (Ok(theirs), Ok(ours)) if theirs == ours => {}
            (Ok(_), Ok(_)) => {
                return Err(PeerRefusal::UnverifiableProcess(
                    "runs in another user namespace".to_owned(),
                ));
            }
            (Err(error), _) | (_, Err(error)) => {
                return Err(PeerRefusal::UnverifiableProcess(format!(
                    "user namespace cannot be compared ({map}): {error}"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
