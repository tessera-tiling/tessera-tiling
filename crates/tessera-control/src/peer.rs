// SPDX-License-Identifier: GPL-3.0-or-later
//! The peer check of a user-only local socket: a connection is served only when
//! its peer runs as the daemon's user.

use std::os::unix::net::UnixStream;

#[cfg(any(target_os = "linux", target_os = "android"))]
use rustix::net::sockopt::socket_peercred;
use rustix::process::geteuid;

/// Why a connected peer was refused.
#[derive(Debug, thiserror::Error)]
pub enum PeerError {
    #[error("peer credentials unavailable")]
    CredentialsUnavailable,
    #[error("peer uid {peer} is not the daemon uid {owner}")]
    Foreign { peer: u32, owner: u32 },
}

/// Fails closed unless the peer's uid equals the daemon's euid.
/// Returns the peer pid (0 where the OS does not report it), which only the
/// audit log uses.
pub fn verify_peer(stream: &UnixStream) -> Result<u32, PeerError> {
    verify_peer_as(stream, geteuid().as_raw())
}

/// [`verify_peer`] against an explicit uid, so the refusal of a foreign peer
/// can be tested without a second user.
pub fn verify_peer_as(stream: &UnixStream, owner: u32) -> Result<u32, PeerError> {
    let (peer, pid) = peer_credentials(stream)?;
    if peer == owner {
        Ok(pid)
    } else {
        Err(PeerError::Foreign { peer, owner })
    }
}

/// `SO_PEERCRED`: uid and pid.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn peer_credentials(stream: &UnixStream) -> Result<(u32, u32), PeerError> {
    let cred = socket_peercred(stream).map_err(|_| PeerError::CredentialsUnavailable)?;
    Ok((cred.uid.as_raw(), cred.pid.as_raw_pid().unsigned_abs()))
}

/// `getpeereid` (macOS and the BSDs): uid only.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
#[allow(unsafe_code)]
fn peer_credentials(stream: &UnixStream) -> Result<(u32, u32), PeerError> {
    use std::os::fd::AsRawFd;
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: the fd is a live socket borrowed from `stream`; both out
    // pointers are valid for the call.
    let status = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    if status == 0 {
        Ok((uid, 0))
    } else {
        Err(PeerError::CredentialsUnavailable)
    }
}
