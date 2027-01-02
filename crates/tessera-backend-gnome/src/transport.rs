// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe Unix transport and same-user peer check for the GNOME IPC channel.
//!
//! Enforces:
//! * 1 MiB frame limit (`MAX_FRAME_BYTES`).
//! * Peer credential check (`SO_PEERCRED`) requiring the same UID. This does not prove which
//!   executable is on the other end, and the pid it reports can be reused once the peer exits.
//!   The extension adds a per-session handshake on top: it admits exactly one controller at a
//!   time and issues it a token that every later request must carry (protocol 4), so a second
//!   same-user process is refused while the daemon is attached. A same-user process that
//!   handshakes while no daemon is attached still becomes the controller; that residual
//!   same-user risk is documented in the GNOME integration README.
//! * Framing: 4-byte big-endian payload length followed by JSON payload.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;
use tessera_backend::IpcFault;

use tessera_backend_bridge::MAX_FRAME_BYTES;
use tessera_frame::{self as frame, FrameError, FrameLimits};

use crate::error::GnomeIpcError;

/// This channel accepts empty frames.
const LIMITS: FrameLimits = FrameLimits::new(MAX_FRAME_BYTES, true);

/// Credentials verified for an IPC connection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PeerCredentials {
    pub uid: u32,
    pub pid: Option<u32>,
    pub gid: Option<u32>,
}

/// Abstract peer credential verifier so tests and environments can verify authentication without root or C-types.
pub trait PeerVerifier: Send + Sync {
    fn verify(
        &self,
        stream: &UnixStream,
        expected_uid: u32,
    ) -> Result<PeerCredentials, GnomeIpcError>;
}

/// Production verifier: asks the kernel for the peer's credentials (`SO_PEERCRED`) and
/// requires its UID to equal the expected one. Fails closed when the kernel cannot answer.
/// It proves the same user, nothing about the executable (no attestation).
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultPeerVerifier;

impl PeerVerifier for DefaultPeerVerifier {
    fn verify(
        &self,
        stream: &UnixStream,
        expected_uid: u32,
    ) -> Result<PeerCredentials, GnomeIpcError> {
        let peer = peer_credentials(stream)?;
        if peer.uid != expected_uid {
            return Err(GnomeIpcError::UnauthorizedPeer {
                peer_uid: peer.uid,
                expected_uid,
            });
        }
        Ok(peer)
    }
}

/// Reads the kernel-attested credentials of the process on the other end of `stream`.
fn peer_credentials(stream: &UnixStream) -> Result<PeerCredentials, GnomeIpcError> {
    let cred = rustix::net::sockopt::socket_peercred(stream)
        .map_err(|e| GnomeIpcError::PeerCredentialsUnavailable(e.to_string()))?;
    Ok(PeerCredentials {
        uid: cred.uid.as_raw(),
        pid: u32::try_from(cred.pid.as_raw_nonzero().get()).ok(),
        gid: Some(cred.gid.as_raw()),
    })
}

/// Helper to serialize and send a frame over a UnixStream.
pub fn write_frame<W: Write>(writer: &mut W, data: &[u8]) -> Result<(), GnomeIpcError> {
    frame::write_frame(writer, data, LIMITS).map_err(|error| match error {
        FrameError::TooLarge { bytes, limit } => {
            GnomeIpcError::Fault(IpcFault::FrameTooLarge { bytes, limit })
        }
        // Empty frames are valid on this channel, so `Empty` cannot occur.
        FrameError::Empty => GnomeIpcError::Io("empty frame".to_owned()),
        FrameError::Header(error) | FrameError::Io(error) => io_error(error),
    })
}

/// Helper to read a length-prefixed frame from a UnixStream.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, GnomeIpcError> {
    match frame::read_frame(reader, LIMITS) {
        Ok(Some(payload)) => Ok(payload),
        Ok(None) => Err(GnomeIpcError::Fault(IpcFault::Disconnected)),
        Err(FrameError::Header(error)) if error.kind() == io::ErrorKind::UnexpectedEof => {
            Err(GnomeIpcError::Fault(IpcFault::Disconnected))
        }
        Err(FrameError::TooLarge { bytes, limit }) => {
            Err(GnomeIpcError::Fault(IpcFault::FrameTooLarge {
                bytes,
                limit,
            }))
        }
        Err(FrameError::Empty) => Err(GnomeIpcError::Io("empty frame".to_owned())),
        Err(FrameError::Header(error) | FrameError::Io(error)) => Err(io_error(error)),
    }
}

/// Maps a socket I/O error: an expired socket timeout is `Timeout`, any other failure is `Io`
/// (a broken pipe or reset, or a read cut off mid-frame, leaves the connection unusable).
fn io_error(e: io::Error) -> GnomeIpcError {
    match e.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => GnomeIpcError::Timeout,
        _ => GnomeIpcError::Io(e.to_string()),
    }
}

/// Wrapper around UnixStream managing framed requests and responses.
pub struct UnixTransport {
    stream: UnixStream,
}

impl UnixTransport {
    pub fn new(stream: UnixStream) -> Self {
        Self { stream }
    }

    /// Sends one frame, bounding the write by `timeout`; `None` writes without a timeout.
    /// Leaves the read timeout untouched so a reader thread on a cloned descriptor stays
    /// blocking.
    pub fn send_within(
        &mut self,
        payload: &[u8],
        timeout: Option<Duration>,
    ) -> Result<(), GnomeIpcError> {
        self.stream.set_write_timeout(timeout).map_err(io_error)?;
        let result = write_frame(&mut self.stream, payload);
        let _ = self.stream.set_write_timeout(None);
        result
    }

    pub fn stream(&self) -> &UnixStream {
        &self.stream
    }
}

#[cfg(test)]
mod peercred_tests {
    use super::*;

    #[test]
    fn reports_own_uid_and_pid_from_the_kernel() {
        let (a, _b) = UnixStream::pair().unwrap();
        let uid = rustix::process::geteuid().as_raw();
        let cred = DefaultPeerVerifier.verify(&a, uid).unwrap();
        assert_eq!(cred.uid, uid);
        assert_eq!(cred.pid, Some(std::process::id()));
        assert!(cred.gid.is_some());
    }

    #[test]
    fn rejects_mismatched_expected_uid() {
        let (a, _b) = UnixStream::pair().unwrap();
        let uid = rustix::process::geteuid().as_raw();
        let expected = uid.wrapping_add(1);
        assert_eq!(
            DefaultPeerVerifier.verify(&a, expected),
            Err(GnomeIpcError::UnauthorizedPeer {
                peer_uid: uid,
                expected_uid: expected,
            })
        );
    }
}

#[cfg(test)]
mod io_error_tests {
    use super::*;

    #[test]
    fn an_expired_socket_timeout_is_a_timeout_and_any_other_failure_is_io() {
        for kind in [io::ErrorKind::WouldBlock, io::ErrorKind::TimedOut] {
            assert_eq!(io_error(io::Error::from(kind)), GnomeIpcError::Timeout);
        }
        for kind in [
            io::ErrorKind::BrokenPipe,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::UnexpectedEof,
        ] {
            assert!(matches!(
                io_error(io::Error::from(kind)),
                GnomeIpcError::Io(_)
            ));
        }
    }
}
