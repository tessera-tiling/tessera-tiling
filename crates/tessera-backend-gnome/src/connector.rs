// SPDX-License-Identifier: GPL-3.0-or-later
//! Connector for the GNOME Shell extension socket: dials, authenticates, and snapshots.
//! Success is reported only once a snapshot was observed. One call performs one dial: the
//! session driver dials again on its own ticks, and the backend's deadline paces those ticks.

use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tessera_backend::facets::Snapshot;
use tessera_backend_bridge::IpcFault;
use tessera_core::backoff::{Backoff, BackoffPolicy, MAX_COOLDOWN};

use crate::client::GnomeIpcClient;
use crate::error::GnomeIpcError;
use crate::protocol::ACCEPTED_PROTOCOL_VERSIONS;
use crate::transport::{PeerVerifier, UnixTransport};

/// File name of the extension socket inside `$XDG_RUNTIME_DIR`.
pub const SOCKET_NAME: &str = "tessera-gnome.sock";

/// The extension socket under the user's runtime directory.
pub fn socket_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join(SOCKET_NAME)
}

/// How long a failed `backoff` holds the next attempt back from `now`.
fn retry_in(backoff: &Backoff, now: Instant) -> Duration {
    backoff
        .next_at()
        .map_or(Duration::ZERO, |at| at.saturating_duration_since(now))
}

/// The pace of a refusal, which waiting will not change.
fn refused_backoff() -> Backoff {
    Backoff::with_policy(BackoffPolicy::fixed(MAX_COOLDOWN))
}

/// What a dial ended in; never a silent success.
#[derive(Debug)]
pub enum ConnectorState {
    /// Handshaken and snapshotted: the epoch is the extension's, the snapshot is fresh.
    Connected { epoch: u64, snapshot: Box<Snapshot> },
    /// The one dial failed; the client is disconnected and mutations stay gated.
    Unavailable { last_error: GnomeIpcError },
}

pub struct GnomeConnector {
    path: PathBuf,
    expected_uid: u32,
}

impl GnomeConnector {
    pub fn new(path: PathBuf, expected_uid: u32) -> Self {
        Self { path, expected_uid }
    }

    /// Dials once and reports what that dial ended in. A failure belongs to the caller: the
    /// session driver dials again on its own ticks, so no retry loop lives here. Pending events
    /// and frames of an earlier connection are dropped by `GnomeIpcClient::connect`: nothing is
    /// replayed across epochs.
    pub fn connect(
        &self,
        client: &mut GnomeIpcClient,
        verifier: &dyn PeerVerifier,
    ) -> ConnectorState {
        match self.dial(client, verifier) {
            Ok((epoch, snapshot)) => ConnectorState::Connected {
                epoch,
                snapshot: Box::new(snapshot),
            },
            Err(last_error) => {
                client.disconnect();
                ConnectorState::Unavailable { last_error }
            }
        }
    }

    fn dial(
        &self,
        client: &mut GnomeIpcClient,
        verifier: &dyn PeerVerifier,
    ) -> Result<(u64, Snapshot), GnomeIpcError> {
        let unavailable = |e: std::io::Error| GnomeIpcError::SocketUnavailable(e.to_string());
        let meta = std::fs::symlink_metadata(&self.path).map_err(unavailable)?;
        if !meta.file_type().is_socket() {
            return Err(GnomeIpcError::SocketUnavailable(format!(
                "{} is not a socket",
                self.path.display()
            )));
        }
        let mode = meta.mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(GnomeIpcError::InsecureSocket { mode });
        }
        let stream = UnixStream::connect(&self.path).map_err(unavailable)?;
        match client.connect(UnixTransport::new(stream), verifier, self.expected_uid) {
            // The extension of another release names its version and closes: it is dialed once
            // more, in that version.
            Err(GnomeIpcError::Fault(IpcFault::IncompatibleVersion { expected, .. }))
                if ACCEPTED_PROTOCOL_VERSIONS.contains(&expected) =>
            {
                let retry = UnixStream::connect(&self.path).map_err(unavailable)?;
                client.connect_as(
                    expected,
                    UnixTransport::new(retry),
                    verifier,
                    self.expected_uid,
                )?;
            }
            other => {
                other?;
            }
        }
        let snapshot = client.fetch_snapshot()?;
        Ok((client.epoch(), snapshot))
    }
}

/// What one [`Redialer::redial`] call ended in.
#[derive(Debug, Eq, PartialEq)]
pub enum Redial {
    /// Handshaken and snapshotted again: the extension's epoch is the new session's.
    Connected { epoch: u64 },
    /// Still not connected: why the last dial failed, and how long until the next one may run.
    Down { detail: String, retry_in: Duration },
}

/// Dials again from a loop that must never sleep: at most one dial per call, and none before
/// the backoff allows. The pace is the core's default circuit: the delay doubles from its base
/// up to its cap, and it never gives up, because a Shell that restarts, or an extension enabled
/// later, has to be found whenever it comes back. A refusal (another uid, an incompatible
/// version) will not change by waiting a little, so it goes straight to the cap.
pub struct Redialer {
    connector: GnomeConnector,
    verifier: Box<dyn PeerVerifier>,
    pace: Mutex<Pace>,
}

struct Pace {
    backoff: Backoff,
    last_error: String,
}

impl Redialer {
    pub fn new(connector: GnomeConnector, verifier: impl PeerVerifier + 'static) -> Self {
        Self {
            connector,
            verifier: Box::new(verifier),
            pace: Mutex::new(Pace {
                backoff: Backoff::default(),
                last_error: String::new(),
            }),
        }
    }

    /// The instant the next dial may run, once a dial has failed; `None` while connected.
    pub fn not_before(&self) -> Option<Instant> {
        self.pace
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .backoff
            .next_at()
    }

    /// One dial of the disconnected `client`, unless the backoff says it is too soon.
    pub fn redial(&self, client: &mut GnomeIpcClient, now: Instant) -> Redial {
        let mut pace = self
            .pace
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !pace.backoff.admit(now) {
            return Redial::Down {
                detail: pace.last_error.clone(),
                retry_in: retry_in(&pace.backoff, now),
            };
        }
        match self.connector.dial(client, &*self.verifier) {
            Ok((epoch, _)) => {
                pace.backoff = Backoff::default();
                pace.last_error.clear();
                Redial::Connected { epoch }
            }
            Err(error) => {
                client.disconnect();
                if !retryable(&error) {
                    pace.backoff = refused_backoff();
                }
                pace.backoff.record_failure(now);
                pace.last_error = error.to_string();
                Redial::Down {
                    detail: pace.last_error.clone(),
                    retry_in: retry_in(&pace.backoff, now),
                }
            }
        }
    }
}

/// Only an absent or dropped peer (EOF, or a socket failing mid-exchange) is worth another dial,
/// and so is an extension whose one controller slot is taken (a daemon that died frees it);
/// any other refusal will not change by waiting.
fn retryable(error: &GnomeIpcError) -> bool {
    matches!(
        error,
        GnomeIpcError::SocketUnavailable(_)
            | GnomeIpcError::Fault(IpcFault::Disconnected)
            | GnomeIpcError::Io(_)
            | GnomeIpcError::Timeout
            | GnomeIpcError::ControllerBusy
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::GnomeWakePipe;
    use crate::transport::DefaultPeerVerifier;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    #[test]
    fn wake_pipe_exhaustion_is_not_retried() {
        let dir = std::env::temp_dir().join(format!("tessera-gnome-wake-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = socket_path(&dir);
        let listener = UnixListener::bind(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();

        // EMFILE: the process is out of descriptors.
        let pipe = GnomeWakePipe::with_factory(|| Err(std::io::Error::from_raw_os_error(24)));
        let mut client = GnomeIpcClient::with_wake_pipe(pipe);
        let state = GnomeConnector::new(path, 0).connect(&mut client, &DefaultPeerVerifier);

        assert!(
            matches!(
                state,
                ConnectorState::Unavailable {
                    last_error: GnomeIpcError::WakePipe(_)
                }
            ),
            "{state:?}"
        );
        assert!(!client.is_connected(), "the failed dial leaves no client");
        // The one dial left one connection in the backlog; a retry would wait behind it.
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_ok(), "the dial reached the socket");
        assert!(
            matches!(
                listener.accept(),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
            ),
            "connect must dial once and report the failure"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_redial_that_fails_waits_double_from_the_base_up_to_the_cap() {
        let dir = std::env::temp_dir().join(format!("tessera-gnome-pace-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // No socket under `dir`: every dial fails as an absent peer, which is worth retrying.
        let redialer = Redialer::new(
            GnomeConnector::new(socket_path(&dir), 0),
            DefaultPeerVerifier,
        );
        let mut client = GnomeIpcClient::new();
        let origin = Instant::now();
        let mut now = origin;
        let mut waits = Vec::new();
        for _ in 0..11 {
            let Redial::Down { retry_in, .. } = redialer.redial(&mut client, now) else {
                panic!("no extension listens, so the dial cannot connect");
            };
            waits.push(retry_in);
            if waits.len() == 3 {
                // The circuit is open: a call before it allows runs no dial, and the
                // remaining wait only shrinks.
                let Redial::Down { retry_in: left, .. } =
                    redialer.redial(&mut client, now + Duration::from_millis(50))
                else {
                    panic!("a dial before the backoff allows must stay down");
                };
                assert_eq!(left, Duration::from_millis(50));
            }
            now += retry_in;
        }
        let _ = std::fs::remove_dir_all(&dir);

        let millis: Vec<u128> = waits.iter().map(Duration::as_millis).collect();
        assert_eq!(
            millis,
            [0, 0, 100, 200, 400, 800, 1600, 3200, 5000, 5000, 5000]
        );
    }

    #[test]
    fn only_an_absent_or_dropped_or_slow_peer_is_worth_another_dial() {
        assert!(retryable(&GnomeIpcError::SocketUnavailable(
            "gone".to_owned()
        )));
        assert!(retryable(&GnomeIpcError::Fault(IpcFault::Disconnected)));
        assert!(retryable(&GnomeIpcError::Io("reset".to_owned())));
        assert!(retryable(&GnomeIpcError::Timeout));
        assert!(retryable(&GnomeIpcError::ControllerBusy));
        assert!(!retryable(&GnomeIpcError::MissingSessionToken));
        assert!(!retryable(&GnomeIpcError::InsecureSocket { mode: 0o666 }));
        assert!(!retryable(&GnomeIpcError::NoValidMonitor));
        assert!(!retryable(&GnomeIpcError::UnauthorizedPeer {
            peer_uid: 1,
            expected_uid: 2,
        }));
    }
}
