// SPDX-License-Identifier: GPL-3.0-or-later
//! zbus endpoint for the KWin script: `Hello`, `Poll` and `Push` on `app.tesseratiling.Tessera.KWin1`.
//! Frames are JSON strings. Every failure is answered in-band with `KWinReply::Refused`.

use async_channel::{Receiver, Sender, bounded};
use futures_lite::future;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::io;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use tessera_backend::EventGate;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::{OutputId, WindowMetadata};
use tessera_backend::operation::Clock;
#[cfg(test)]
use tessera_backend::operation::SystemClock;
use tessera_backend::timing::{SCRIPT_POLL_WAIT, SESSION_LIVENESS, SNAPSHOT_WALK_LIMIT};
use tessera_backend_bridge::MAX_FRAME_BYTES;
use tessera_core::layout::WindowId;

use crate::KWinIpcError;
use crate::client::KWinOutputGeometry;
#[cfg(test)]
use crate::origin::UnverifiableOrigin;
use crate::origin::{KWIN_NAME, PeerOrigin};
#[cfg(test)]
use crate::protocol::PROTOCOL_VERSION;
use crate::protocol::{
    ACCEPTED_PROTOCOL_VERSIONS, CommandKind, HelloAck, HelloRequest, KWinCommand, KWinEvent,
    KWinInspectReply, KWinPush, KWinReply, KWinResponse, KWinSnapshotPage, PollRequest,
    REGISTER_HOTKEYS, SCRIPT_PLUGIN_ID, UNREGISTER_HOTKEYS,
};

mod peer;
mod state;
pub(crate) use peer::*;
pub(crate) use state::*;

mod interface;

/// The canonical operations the script's announced commands provide (see
/// [`CommandKind::operations`]). The script announces wire names, not canonical operations; a
/// name that is no known command provides nothing.
fn announced_operations(commands: &[String]) -> OperationSet {
    // The bridge set plus what only the KWin script serves: the decoration read and set, and the
    // global shortcuts (commands outside the shared `CommandKind` list).
    let implemented = OperationSet::serving(&[
        tessera_backend::Facet::Decorations,
        tessera_backend::Facet::HotkeyRegister,
        tessera_backend::Facet::HotkeyUnregister,
    ])
    .iter()
    .fold(
        tessera_backend_bridge::BRIDGE_OPERATIONS,
        OperationSet::with,
    );
    let canonical = commands
        .iter()
        .filter_map(|name| {
            CommandKind::ALL
                .into_iter()
                .find(|kind| kind.wire_name() == name)
        })
        .flat_map(|kind| kind.operations());
    let hotkeys = commands.iter().filter_map(|name| match name.as_str() {
        REGISTER_HOTKEYS => Some(&BackendOperation::GlobalHotkeyRegister),
        UNREGISTER_HOTKEYS => Some(&BackendOperation::GlobalHotkeyUnregister),
        _ => None,
    });
    let from_commands = canonical
        .chain(hotkeys)
        .copied()
        .filter(|operation| implemented.contains(*operation))
        .fold(OperationSet::empty(), OperationSet::with);
    tessera_backend::registry::kwin_script_operations(from_commands)
}

/// Timing budgets for the poll/command handshake and script liveness.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    /// How long a `Poll` waits before answering `Idle`.
    pub poll: Duration,
    /// Silence after which the script is considered gone.
    pub liveness: Duration,
    /// How long the client waits for a command's response.
    pub command: Duration,
    /// How long one whole snapshot walk may take, however quickly each page is answered: the
    /// script announces the page count, so the reader bounds the walk by time as well as count.
    pub snapshot_walk: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            poll: SCRIPT_POLL_WAIT,
            liveness: SESSION_LIVENESS,
            command: tessera_backend::timing::BACKEND_CALL_TIMEOUT,
            snapshot_walk: SNAPSHOT_WALK_LIMIT,
        }
    }
}

const UNAUTHORIZED_PEER: &str = "unauthorized peer: not the connection that opened the session";
/// Prefix of the in-band refusal to a caller that does not own `org.kde.KWin`.
pub const PEER_UNVERIFIED: &str = "caller not proven to be KWin";

/// Why a `Hello` was refused; what the probe reports while no session is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelloRefusal {
    /// Incompatible protocol version or plugin id.
    Incompatible(String),
    /// The caller is not proven to be the compositor.
    Unverified(String),
}

/// A refused `Hello`, as the daemon's log needs it: who sent it and the typed cause. The cause is
/// the bare detail (what [`HelloRefusal`] carries for the probe), never the wire reply, so the
/// daemon presents it through its own catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelloRefusalNotice {
    /// The unique bus name that sent the `Hello`.
    pub peer: String,
    pub refusal: HelloRefusal,
}

/// Told of every refused `Hello` while the service holds its state lock: it only presents the
/// notice (the daemon logs it) and never calls back into the client. This crate has no
/// localization, so the library logs nothing of its own about refusals.
pub type HelloRefusalSink = Arc<dyn Fn(&HelloRefusalNotice) + Send + Sync>;

fn parse<T: DeserializeOwned>(frame: &str) -> Result<T, KWinIpcError> {
    if frame.len() > MAX_FRAME_BYTES {
        return Err(KWinIpcError::FrameTooLarge {
            bytes: frame.len(),
            limit: MAX_FRAME_BYTES,
        });
    }
    serde_json::from_str(frame).map_err(|error| KWinIpcError::MalformedFrame(error.to_string()))
}

/// What `encode` answers when serialization fails; the wire tag is snake_case.
const ENCODE_FAILED: &str = r#"{"type":"refused","payload":{"reason":"encode failed"}}"#;

fn encode(reply: &KWinReply) -> String {
    serde_json::to_string(reply).unwrap_or_else(|_| ENCODE_FAILED.to_owned())
}

/// D-Bus object served at `/app/tesseratiling/Tessera/KWin`.
pub(crate) struct KWinService {
    shared: Arc<Shared>,
}

impl KWinService {
    pub(crate) fn new(shared: Arc<Shared>) -> Self {
        Self { shared }
    }

    /// Encodes the answer to a session call; a quit waits for the refusal of one.
    fn answer(&self, reply: &KWinReply) -> String {
        let mut state = self.shared.state();
        if state.leaving && matches!(reply, KWinReply::Refused { .. }) {
            state.dismissed = true;
            self.shared.heard.notify_all();
        }
        drop(state);
        encode(reply)
    }

    fn open_session(&self, peer: Option<String>, answer: OwnerAnswer, frame: &str) -> KWinReply {
        let Some(peer) = peer else {
            return refused(UNAUTHORIZED_PEER);
        };
        let authorization = self.shared.authorize(&answer, &peer);
        let mut state = self.shared.state();
        if state.leaving {
            return refused("quitting");
        }
        // A live session belongs to its opener until it goes silent past the liveness window:
        let live = state.last_seen.is_none_or(|seen| {
            self.shared.clock.now().saturating_duration_since(seen) <= self.shared.timeouts.liveness
        });
        if live
            && state
                .session
                .as_ref()
                .is_some_and(|session| session.peer != peer)
        {
            if answer
                .owner
                .as_ref()
                .ok()
                .and_then(|owner| owner.as_deref())
                == Some(peer.as_str())
            {
                return refused(UNAUTHORIZED_PEER);
            }
            let detail = format!(
                "{KWIN_NAME} has a live session under another peer; wait for it to go silent"
            );
            // Not recorded as the status: any bus peer can send a Hello, and the live session
            // proves the compositor is connected.
            return unverified(&detail);
        }
        let from_owner = matches!(&answer.owner, Ok(Some(owner)) if *owner == peer);
        if let Err(detail) = verify_peer(&state, answer, authorization) {
            let detail = detail.to_string();
            self.shared
                .notify_hello_refusal(&peer, HelloRefusal::Unverified(detail.clone()));
            let full_reason = format!("{PEER_UNVERIFIED}: {detail}");
            // Only the current owner of the compositor name failing the check is the compositor
            // unproven; any other bus peer is refused without touching the status.
            if from_owner {
                state.last_refused_hello = Some(HelloRefusal::Unverified(full_reason.clone()));
                self.shared.wake();
            }
            return refused(full_reason);
        }
        // Parsed only after the owner check, so a bus peer that is not KWin writes no state. A
        // frame the daemon cannot read is the script's version mismatch, not an absent script.
        let request: HelloRequest = match parse(frame) {
            Ok(request) => request,
            Err(reason) => {
                let reason = reason.to_string();
                close_session(&mut state);
                self.shared
                    .notify_hello_refusal(&peer, HelloRefusal::Incompatible(reason.clone()));
                state.last_refused_hello = Some(HelloRefusal::Incompatible(reason.clone()));
                self.shared.wake();
                return refused(reason);
            }
        };
        if !ACCEPTED_PROTOCOL_VERSIONS.contains(&request.protocol_version)
            || request.script_plugin_id != SCRIPT_PLUGIN_ID
        {
            close_session(&mut state);
            let detail = format!(
                "protocol {} plugin {}",
                request.protocol_version, request.script_plugin_id
            );
            self.shared
                .notify_hello_refusal(&peer, HelloRefusal::Incompatible(detail.clone()));
            state.last_refused_hello = Some(HelloRefusal::Incompatible(detail.clone()));
            self.shared.wake();
            return refused(format!("incompatible peer: {detail}"));
        }
        close_session(&mut state);
        state.epoch += 1;
        state.last_refused_hello = None;
        let epoch = state.epoch;
        // The Hello just admitted this owner: the next exchange carries the new epoch.
        if let Some(key) = state.admitted.as_mut().filter(|key| key.0 == peer) {
            key.2 = epoch;
        }
        state.session = Some(Arc::new(Session::new(epoch, peer)));
        // The script may have reloaded (its window ids restarted) or lost events while it had no
        // session: nothing mutates until a snapshot of this session was read.
        state.gate.restart(true);

        state.reports_mouse_resize = request
            .supported_operations
            .iter()
            .any(|name| name == tessera_backend_bridge::POINTER_RESIZE_EVENT);
        state.announced = announced_operations(&request.supported_operations);
        state.last_seen = Some(self.shared.clock.now());
        drop(state);
        self.shared.wake();
        KWinReply::HelloAck(HelloAck {
            // The script compares this with its own version and refuses any other.
            protocol_version: request.protocol_version,
            session_epoch: epoch,
        })
    }

    /// The cheap, in-memory gate for `Poll`/`Push`: who may speak and how much, decided before
    /// the bus round trip for the owner and before `parse`. A stranger (no sender, or not the
    /// session's opener) is refused as unauthorized and an oversized frame is refused by length;
    /// `None` lets the call continue to the full owner verification. A missing session is left to
    /// `session_of` after that verification.
    fn precheck_session_call(&self, peer: Option<&str>, frame: &str) -> Option<KWinReply> {
        let Some(peer) = peer else {
            return Some(refused(UNAUTHORIZED_PEER));
        };
        if self
            .shared
            .state()
            .session
            .as_ref()
            .is_some_and(|session| session.peer != peer)
        {
            return Some(refused(UNAUTHORIZED_PEER));
        }
        if frame.len() > MAX_FRAME_BYTES {
            return Some(refused(format!(
                "frame too large: {} bytes (limit {MAX_FRAME_BYTES})",
                frame.len()
            )));
        }
        None
    }

    /// The prelude of every session call: pre-checks, parse, peer verification and the session
    /// lookup. The state lock is returned with the session so the caller's next step stays atomic
    /// with the admission (an `await` must not run while it is held).
    fn admit<T: DeserializeOwned>(
        &self,
        peer: Option<&str>,
        answer: OwnerAnswer,
        frame: &str,
    ) -> Result<(T, Arc<Session>, MutexGuard<'_, State>), KWinReply> {
        if let Some(reply) = self.precheck_session_call(peer, frame) {
            return Err(reply);
        }
        let parsed: T = parse(frame).map_err(|error| refused(error.to_string()))?;
        let Some(peer) = peer else {
            return Err(refused(UNAUTHORIZED_PEER));
        };
        let authorization = self.shared.authorize(&answer, peer);
        let mut state = self.shared.state();
        verify_peer(&state, answer, authorization)
            .map_err(|detail| unverified(&detail.to_string()))?;
        let session = session_of(&state, peer)?;
        state.last_seen = Some(self.shared.clock.now());
        Ok((parsed, session, state))
    }

    async fn next_command(
        &self,
        peer: Option<String>,
        answer: OwnerAnswer,
        frame: &str,
    ) -> KWinReply {
        let (request, session) = {
            let (request, session, _state) =
                match self.admit::<PollRequest>(peer.as_deref(), answer, frame) {
                    Ok(admitted) => admitted,
                    Err(reply) => return reply,
                };
            (request, session)
        };
        if session.epoch != request.epoch {
            return refused(format!(
                "stale epoch {} (active {})",
                request.epoch, session.epoch
            ));
        }

        let timeout = self.shared.timeouts.poll;
        let next = future::or(async { session.command_rx.recv().await.ok() }, async {
            async_io::Timer::after(timeout).await;
            None
        })
        .await;

        if !self.is_current(&session) {
            return refused("superseded");
        }
        let Some(command) = next else {
            return KWinReply::Idle;
        };
        let mut state = self.shared.state();
        if !state.owns(&session) {
            return refused("superseded");
        }
        state.awaiting = Some(match command {
            KWinCommand::MoveResizeWindow {
                window_id,
                operation_id,
                ..
            } => Awaiting::Frame {
                window_id,
                operation_id,
            },
            _ => Awaiting::Other,
        });
        KWinReply::Command(command)
    }

    pub(crate) fn ingest(
        &self,
        peer: Option<String>,
        answer: OwnerAnswer,
        frame: &str,
    ) -> KWinReply {
        let (push, session, mut state) =
            match self.admit::<KWinPush>(peer.as_deref(), answer, frame) {
                Ok(admitted) => admitted,
                Err(reply) => {
                    if let Ok(KWinPush::Event(KWinEvent::HotkeyTriggered { .. })) =
                        serde_json::from_str(frame)
                    {
                        self.shared.state().woken.refused();
                    }
                    return reply;
                }
            };

        match push {
            KWinPush::Response { epoch, response } => {
                if epoch != session.epoch {
                    return refused(format!(
                        "stale response epoch {epoch} (active {})",
                        session.epoch
                    ));
                }
                // A response with no outstanding command is late; accept and drop it.
                let Some(awaiting) = state.awaiting.take() else {
                    tessera_backend::trace::log_lost_integration(
                        crate::adapter::KWIN_WAYLAND_SLUG,
                        &format_args!("late KWin response dropped: no command outstanding"),
                    );
                    return KWinReply::Accepted;
                };
                let frame = match (&awaiting, &response) {
                    (
                        Awaiting::Frame {
                            window_id,
                            operation_id,
                        },
                        KWinResponse::OperationOutcome(crate::protocol::OperationReply::Applied {
                            operation_id: answered,
                            observed_frame: Some(frame),
                            ..
                        }),
                    ) if operation_id == answered => {
                        frame.to_rect().map(|frame| (*window_id, frame))
                    }
                    _ => None,
                };
                if session.response_tx.try_send(response).is_err() {
                    return refused("response not accepted: channel full or closed");
                }
                if let Some((window, frame)) = frame {
                    state.gate.accept_frame_reply(window, frame);
                }
                KWinReply::Accepted
            }
            KWinPush::Event(event) => {
                #[cfg(feature = "test-doubles")]
                if let Some(sequence) = &mut state.wire_sequence {
                    sequence.push((event.epoch(), event.seq()));
                }
                if event.epoch() != session.epoch {
                    return refused(format!(
                        "stale event epoch {} (active {})",
                        event.epoch(),
                        session.epoch
                    ));
                }
                self.shared.accept_event(&mut state, event);
                KWinReply::Accepted
            }
        }
    }

    fn is_current(&self, session: &Arc<Session>) -> bool {
        self.shared
            .state()
            .session
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, session))
    }
}

#[cfg(test)]
mod fixtures {
    use super::*;
    use std::sync::PoisonError;

    /// Test gate: admits the peer that is the current owner. Never the production gate.
    pub(super) struct AdmitOwner;

    impl PeerOrigin for AdmitOwner {
        fn authorize(&self, peer: &str, owner: &str) -> Result<(), KWinIpcError> {
            if owner == peer {
                Ok(())
            } else {
                Err(KWinIpcError::PeerNotOwner {
                    peer: peer.to_owned(),
                })
            }
        }
    }

    /// The notices a sink received, in order.
    pub(super) fn recording_sink() -> (HelloRefusalSink, Arc<Mutex<Vec<HelloRefusalNotice>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink_seen = Arc::clone(&seen);
        let sink: HelloRefusalSink = Arc::new(move |notice: &HelloRefusalNotice| {
            sink_seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(notice.clone());
        });
        (sink, seen)
    }

    /// Counts origin consultations; admits only `:1.ok`.
    pub(super) struct Counting(pub(super) std::sync::atomic::AtomicUsize);

    impl PeerOrigin for Counting {
        fn authorize(&self, peer: &str, _owner: &str) -> Result<(), KWinIpcError> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if peer.ends_with("ok") {
                Ok(())
            } else {
                Err(KWinIpcError::PeerNotOwner {
                    peer: peer.to_owned(),
                })
            }
        }
    }

    pub(super) fn counted() -> (Arc<Counting>, Shared) {
        let origin = Arc::new(Counting(Default::default()));
        let shared = Shared::with_origin(Timeouts::default(), origin.clone());
        (origin, shared)
    }

    pub(super) fn asked(origin: &Counting) -> usize {
        origin.0.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(super) fn owned_by(owner: &str, epoch: u64) -> OwnerAnswer {
        OwnerAnswer::new(Ok(Some(owner.to_owned())), epoch)
    }

    pub(super) fn near_cap_garbage() -> String {
        "x".repeat(MAX_FRAME_BYTES - 1)
    }

    pub(super) fn hello_frame() -> String {
        hello_frame_with(PROTOCOL_VERSION, vec![])
    }

    pub(super) fn hello_frame_with(
        protocol_version: u32,
        supported_operations: Vec<String>,
    ) -> String {
        serde_json::to_string(&HelloRequest {
            protocol_version,
            script_plugin_id: SCRIPT_PLUGIN_ID.to_owned(),
            supported_operations,
        })
        .expect("serialize Hello")
    }
}

#[cfg(test)]
mod lifecycle_and_poison_tests {
    use super::*;
    use crate::origin::UnverifiableOrigin;

    #[test]
    fn the_zbus_attribute_literal_is_the_protocol_interface() {
        use zbus::object_server::Interface;
        assert_eq!(KWinService::name().as_str(), crate::protocol::INTERFACE);
    }

    #[test]
    fn a_poisoned_state_closes_its_session_and_recovers() {
        let shared = Shared::with_origin(Timeouts::default(), Arc::new(UnverifiableOrigin));
        shared.poison_for_test();
        assert!(shared.is_poisoned());

        let state = shared.state();
        assert!(
            state.awaiting.is_none(),
            "recovery closes the stale session"
        );
        assert!(!shared.is_poisoned(), "recovery clears the poison");
    }

    #[test]
    fn only_serving_makes_the_endpoint_count_as_served() {
        let shared = Shared::with_pipe_factory(Timeouts::default(), default_pipe_factory());
        // Asking must not create the pipe: a process that only dials the daemon never serves.
        assert!(!shared.serves_endpoint());
        assert!(!shared.serves_endpoint());
        shared.ensure_wake_pipe().expect("a pipe");
        assert!(shared.serves_endpoint());
    }

    #[test]
    fn wake_pipe_creation_failure_does_not_panic() {
        let shared = Shared::with_pipe_factory(
            Timeouts::default(),
            Box::new(|| {
                Err(io::Error::from_raw_os_error(
                    rustix::io::Errno::MFILE.raw_os_error(),
                ))
            }),
        );
        assert!(shared.wake_fd().is_none());
        shared.wake();
        shared.drain_wake();
        assert!(matches!(
            shared.ensure_wake_pipe(),
            Err(crate::error::KWinIpcError::WakePipe(_))
        ));
    }

    #[test]
    fn default_timeouts_match_core_constants() {
        let timeouts = Timeouts::default();
        assert_eq!(timeouts.poll, Duration::from_secs(20));
        assert_eq!(timeouts.poll, SCRIPT_POLL_WAIT);
        assert_eq!(timeouts.snapshot_walk, Duration::from_secs(60));
        assert_eq!(timeouts.snapshot_walk, SNAPSHOT_WALK_LIMIT);
        assert_eq!(timeouts.liveness, SESSION_LIVENESS);
        assert_eq!(
            timeouts.command,
            tessera_backend::timing::BACKEND_CALL_TIMEOUT
        );
    }

    #[test]
    fn the_encode_fallback_parses_as_a_refusal() {
        assert_eq!(
            serde_json::from_str::<KWinReply>(ENCODE_FAILED).expect("fallback is a valid reply"),
            KWinReply::Refused {
                reason: "encode failed".to_owned()
            }
        );
    }
    #[test]
    fn a_parked_poll_returns_superseded_when_a_new_hello_arrives() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(fixtures::AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let owner = Some(":1.42".to_owned());
        // The owner query answers for the epoch it observed: a stale one is refused before the
        // session is looked at, so every call states the epoch the state holds when it is made.
        let answer = |observed_epoch| OwnerAnswer::new(Ok(owner.clone()), observed_epoch);
        let hello = fixtures::hello_frame();
        assert!(matches!(
            service.open_session(owner.clone(), answer(0), &hello),
            KWinReply::HelloAck(HelloAck {
                session_epoch: 1,
                ..
            })
        ));
        let poll = serde_json::to_string(&PollRequest { epoch: 1 }).expect("serialize Poll");
        futures_lite::future::block_on(async {
            let mut parked = std::pin::pin!(service.next_command(owner.clone(), answer(1), &poll));
            assert!(futures_lite::future::poll_once(&mut parked).await.is_none());
            assert!(matches!(
                service.open_session(owner.clone(), answer(1), &hello),
                KWinReply::HelloAck(HelloAck {
                    session_epoch: 2,
                    ..
                })
            ));
            assert_eq!(
                parked.await,
                KWinReply::Refused {
                    reason: "superseded".to_owned()
                }
            );
        });
        shared.state().leaving = true;
        assert!(matches!(
            service.open_session(owner.clone(), answer(2), &hello),
            KWinReply::Refused { .. }
        ));
    }
}

#[cfg(test)]
mod peer_verification_tests {
    use super::fixtures::*;
    use super::*;
    use crate::origin::UnverifiableOrigin;

    #[test]
    fn production_gate_refuses_even_the_current_owner() {
        let state = State::new();
        let result = verify_peer(
            &state,
            OwnerAnswer::new(Ok(Some(":1.42".to_owned())), 0),
            authorize_owner(
                &OwnerAnswer::new(Ok(Some(":1.42".to_owned())), 0),
                ":1.42",
                &UnverifiableOrigin,
            ),
        );
        assert!(result.is_err());
    }

    #[test]
    fn an_unowned_compositor_name_refuses_even_a_gate_that_admits_anyone() {
        let state = State::new();
        let result = verify_peer(&state, OwnerAnswer::new(Ok(None), 0), Ok(()));
        assert!(result.is_err());
    }

    #[test]
    fn verify_peer_with_query_error_refuses_and_preserves_session() {
        let mut state = State::new();
        let session = Arc::new(Session::new(1, ":1.42".to_owned()));
        state.session = Some(Arc::clone(&session));

        let result = verify_peer(
            &state,
            OwnerAnswer::new(Err(KWinIpcError::OwnerQuery("bus down".to_owned())), 1),
            Ok(()),
        );
        assert!(result.is_err());
        assert!(
            state
                .session
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, &session)),
            "an unresolvable owner query must leave the active session intact"
        );
    }

    #[test]
    fn stale_owner_query_refuses_and_preserves_newer_session() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));

        let hello = hello_frame();

        let answer_a_stale = OwnerAnswer::new(Ok(Some(":1.old_a".to_owned())), 0);

        let answer_b = OwnerAnswer::new(Ok(Some(":1.new_b".to_owned())), 0);
        let ack_b = service.open_session(Some(":1.new_b".to_owned()), answer_b, &hello);
        assert!(matches!(ack_b, KWinReply::HelloAck(ack) if ack.session_epoch == 1));
        let session_b = shared.state().session.clone().expect("session B exists");

        let stale_reply = service.open_session(Some(":1.old_a".to_owned()), answer_a_stale, &hello);
        assert!(
            matches!(stale_reply, KWinReply::Refused { .. }),
            "stale owner query must be refused when a newer session was opened"
        );
        assert!(
            shared
                .state()
                .session
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, &session_b)),
            "stale query must not close or replace the live session of newer owner B"
        );
    }
}

#[cfg(test)]
mod hello_sink_refusal_tests {
    use super::fixtures::*;
    use super::*;
    use std::sync::PoisonError;

    #[test]
    fn a_stranger_hello_reaches_the_sink_as_the_typed_unverified_cause() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let (sink, seen) = recording_sink();
        shared.set_hello_refusal_sink(sink);
        let service = KWinService::new(Arc::clone(&shared));
        let reply = service.open_session(
            Some(":1.stranger".to_owned()),
            OwnerAnswer::new(Ok(Some(":1.kwin".to_owned())), 0),
            &hello_frame(),
        );
        let KWinReply::Refused { reason } = reply else {
            panic!("the stranger is refused");
        };
        let seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
        let [notice] = seen.as_slice() else {
            panic!("exactly one notice, got {seen:?}");
        };
        assert_eq!(notice.peer, ":1.stranger");
        let HelloRefusal::Unverified(detail) = &notice.refusal else {
            panic!("expected the unverified cause, got {:?}", notice.refusal);
        };
        assert_eq!(
            reason,
            format!("{PEER_UNVERIFIED}: {detail}"),
            "the notice carries the bare cause the reply prefixes"
        );
    }

    #[test]
    fn an_incompatible_hello_reaches_the_sink_as_the_typed_incompatible_cause() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let (sink, seen) = recording_sink();
        shared.set_hello_refusal_sink(sink);
        let service = KWinService::new(Arc::clone(&shared));
        let frame = hello_frame_with(PROTOCOL_VERSION + 1, vec![]);
        let reply =
            service.open_session(Some(":1.kwin".to_owned()), owned_by(":1.kwin", 0), &frame);
        assert!(matches!(reply, KWinReply::Refused { .. }));
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let fd = shared.wake_fd().unwrap();
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        assert_eq!(poll(&mut fds, Some(&Timespec::default())).unwrap(), 1);
        let seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            matches!(
                seen.as_slice(),
                [HelloRefusalNotice { peer, refusal: HelloRefusal::Incompatible(_) }] if peer == ":1.kwin"
            ),
            "{seen:?}"
        );
    }

    /// Every release so far installed a script of protocol 7. It is answered in its own version,
    /// because the script refuses any other, and it opens a session like the shipped one.
    #[test]
    fn a_script_of_every_accepted_protocol_opens_a_session_in_its_own_version() {
        for version in [7, PROTOCOL_VERSION] {
            let shared = Arc::new(Shared::with_origin(
                Timeouts::default(),
                Arc::new(AdmitOwner),
            ));
            let service = KWinService::new(Arc::clone(&shared));
            let frame = hello_frame_with(version, vec!["move_resize_window".to_owned()]);
            let reply =
                service.open_session(Some(":1.kwin".to_owned()), owned_by(":1.kwin", 0), &frame);
            assert_eq!(
                reply,
                KWinReply::HelloAck(HelloAck {
                    protocol_version: version,
                    session_epoch: 1,
                })
            );
            let state = shared.state();
            assert!(state.session.is_some());
            assert!(state.last_refused_hello.is_none());
            assert!(
                state
                    .announced
                    .contains(tessera_backend::capabilities::BackendOperation::WindowMove)
            );
        }
    }

    /// Protocol 6 may send a window without its size and sticky facts, and protocol 5 a window
    /// without its parent: both are refused, never served with a guess.
    #[test]
    fn a_hello_of_a_protocol_that_leaves_facts_out_is_refused() {
        for version in [5, 6] {
            let shared = Arc::new(Shared::with_origin(
                Timeouts::default(),
                Arc::new(AdmitOwner),
            ));
            let service = KWinService::new(Arc::clone(&shared));
            let frame = hello_frame_with(version, vec![]);
            let reply =
                service.open_session(Some(":1.kwin".to_owned()), owned_by(":1.kwin", 0), &frame);
            assert!(matches!(reply, KWinReply::Refused { .. }), "{reply:?}");
        }
    }

    #[test]
    fn a_malformed_hello_notifies_the_sink_and_closes_the_session() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let (sink, seen) = recording_sink();
        shared.set_hello_refusal_sink(sink);
        let service = KWinService::new(Arc::clone(&shared));
        let ack = service.open_session(
            Some(":1.kwin".to_owned()),
            owned_by(":1.kwin", 0),
            &hello_frame(),
        );
        assert!(matches!(ack, KWinReply::HelloAck(_)));
        let reply = service.open_session(
            Some(":1.kwin".to_owned()),
            owned_by(":1.kwin", 1),
            "\x7bnot a hello",
        );
        assert!(matches!(reply, KWinReply::Refused { .. }));
        assert!(
            shared.state().session.is_none(),
            "the old session is closed"
        );
        let seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            matches!(
                seen.as_slice(),
                [HelloRefusalNotice { peer, refusal: HelloRefusal::Incompatible(_) }] if peer == ":1.kwin"
            ),
            "{seen:?}"
        );
    }
}

#[cfg(test)]
mod hello_status_and_lifecycle_tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn a_non_owner_hello_is_refused_without_changing_the_status() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let reply = service.open_session(
            Some(":1.stranger".to_owned()),
            OwnerAnswer::new(Ok(Some(":1.kwin".to_owned())), 0),
            &hello_frame(),
        );
        assert!(matches!(reply, KWinReply::Refused { .. }));
        assert!(shared.state().last_refused_hello.is_none());
    }

    #[test]
    fn without_a_sink_a_refusal_is_still_answered_and_recorded() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(UnverifiableOrigin),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let reply = service.open_session(
            Some(":1.kwin".to_owned()),
            OwnerAnswer::new(Ok(Some(":1.kwin".to_owned())), 0),
            &hello_frame(),
        );
        assert!(matches!(reply, KWinReply::Refused { .. }));
        assert!(matches!(
            shared.state().last_refused_hello,
            Some(HelloRefusal::Unverified(_))
        ));
    }

    #[test]
    fn a_non_owner_hello_during_a_live_session_leaves_the_status_alone() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let hello = hello_frame();
        let ack = service.open_session(Some(":1.kwin".to_owned()), owned_by(":1.kwin", 0), &hello);
        assert!(matches!(ack, KWinReply::HelloAck(_)));
        shared.state().last_refused_hello = Some(HelloRefusal::Incompatible(
            "earlier owner refusal".to_owned(),
        ));

        let reply =
            service.open_session(Some(":1.evil".to_owned()), owned_by(":1.kwin", 1), &hello);
        assert!(matches!(reply, KWinReply::Refused { .. }));
        assert_eq!(
            shared.state().last_refused_hello,
            Some(HelloRefusal::Incompatible(
                "earlier owner refusal".to_owned()
            ))
        );
    }

    #[test]
    fn an_accepted_hello_clears_the_refusal_an_earlier_one_left() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let refused = service.open_session(
            Some(":1.kwin".to_owned()),
            owned_by(":1.kwin", 0),
            "not a hello",
        );
        assert!(matches!(refused, KWinReply::Refused { .. }));
        assert!(matches!(
            shared.state().last_refused_hello,
            Some(HelloRefusal::Incompatible(_))
        ));

        let ack = service.open_session(
            Some(":1.kwin".to_owned()),
            owned_by(":1.kwin", 0),
            &hello_frame(),
        );
        assert!(matches!(ack, KWinReply::HelloAck(_)));
        assert_eq!(shared.state().last_refused_hello, None);
    }
}

#[cfg(test)]
mod authorization_cache_tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn an_admitted_owner_is_asked_once_until_owner_or_epoch_changes() {
        let (origin, shared) = counted();
        for _ in 0..3 {
            assert!(shared.authorize(&owned_by(":1.ok", 1), ":1.ok").is_ok());
        }
        assert_eq!(asked(&origin), 1, "same owner and epoch is cached");
        assert!(shared.authorize(&owned_by(":1.ok", 2), ":1.ok").is_ok());
        assert_eq!(asked(&origin), 2, "a new epoch re-authorizes");
        assert!(shared.authorize(&owned_by(":2.ok", 2), ":2.ok").is_ok());
        assert_eq!(asked(&origin), 3, "a changed owner re-authorizes");
    }

    #[test]
    fn a_refused_owner_is_never_cached_as_admitted() {
        let (origin, shared) = counted();
        for _ in 0..2 {
            assert!(shared.authorize(&owned_by(":1.bad", 1), ":1.bad").is_err());
        }
        assert_eq!(asked(&origin), 2, "a refusal is asked again every time");
        assert!(shared.authorize(&owned_by(":1.ok", 1), ":1.ok").is_ok());
        assert!(shared.authorize(&owned_by(":1.bad", 1), ":1.bad").is_err());
    }

    #[test]
    fn hello_admits_the_epoch_it_opens_so_the_next_poll_is_not_asked_again() {
        let (origin, shared) = counted();
        let shared = Arc::new(shared);
        let service = KWinService::new(Arc::clone(&shared));
        let hello = hello_frame();
        let ack = service.open_session(Some(":1.ok".to_owned()), owned_by(":1.ok", 0), &hello);
        assert!(matches!(ack, KWinReply::HelloAck(a) if a.session_epoch == 1));
        assert!(shared.authorize(&owned_by(":1.ok", 1), ":1.ok").is_ok());
        assert_eq!(asked(&origin), 1, "Hello is the only consultation");
    }
}

#[cfg(test)]
mod session_frames_and_dispatch_tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn an_unauthorized_sender_is_refused_before_its_frame_is_parsed() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let hello = hello_frame();
        let ack = service.open_session(Some(":1.kwin".to_owned()), owned_by(":1.kwin", 0), &hello);
        assert!(matches!(ack, KWinReply::HelloAck(_)));

        let garbage = near_cap_garbage();
        for peer in [None, Some(":1.evil".to_owned())] {
            let reply = service.precheck_session_call(peer.as_deref(), &garbage);
            assert!(
                matches!(&reply, Some(KWinReply::Refused { reason }) if reason == UNAUTHORIZED_PEER),
                "stranger {peer:?} must be refused as unauthorized, got {reply:?}"
            );
            let push = service.ingest(peer.clone(), owned_by(":1.kwin", 1), &garbage);
            assert!(
                matches!(&push, KWinReply::Refused { reason } if reason == UNAUTHORIZED_PEER),
                "push must refuse before parse, got {push:?}"
            );
        }
        assert!(
            service
                .precheck_session_call(Some(":1.kwin"), "{}")
                .is_none(),
            "the session's own peer passes the cheap check"
        );
    }

    #[test]
    fn closing_a_session_drops_what_the_script_announced_and_reported() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let names: Vec<String> = CommandKind::ALL
            .into_iter()
            .map(|kind| kind.wire_name().to_owned())
            .collect();
        let frame = hello_frame_with(PROTOCOL_VERSION, names);
        let ack = service.open_session(Some(":1.kwin".to_owned()), owned_by(":1.kwin", 0), &frame);
        assert!(matches!(ack, KWinReply::HelloAck(_)));
        let mut state = shared.state();
        assert!(
            state.announced != OperationSet::empty(),
            "Hello announced operations"
        );
        state
            .metadata
            .insert(WindowId::new(1), WindowMetadata::from_app_id(None, None));
        state.output_geometries.insert(
            OutputId::new(0),
            KWinOutputGeometry {
                work_area: None,
                scale: None,
            },
        );
        close_session(&mut state);
        assert!(state.announced == OperationSet::empty());
        assert!(state.metadata.is_empty());
        assert!(state.output_geometries.is_empty());
    }

    #[test]
    fn a_frame_of_exactly_the_size_limit_is_read_and_one_byte_more_is_refused() {
        let padded = |len: usize| {
            let mut frame = String::from(r#"{"epoch":7}"#);
            frame.push_str(&" ".repeat(len - frame.len()));
            frame
        };
        let at_limit =
            parse::<PollRequest>(&padded(MAX_FRAME_BYTES)).expect("the limit is allowed");
        assert_eq!(at_limit.epoch, 7);
        let over = parse::<PollRequest>(&padded(MAX_FRAME_BYTES + 1)).unwrap_err();
        assert_eq!(
            over,
            KWinIpcError::FrameTooLarge {
                bytes: MAX_FRAME_BYTES + 1,
                limit: MAX_FRAME_BYTES,
            }
        );
    }

    #[test]
    fn a_response_stamped_with_any_epoch_but_the_sessions_is_refused() {
        let shared = Arc::new(Shared::with_origin(
            Timeouts::default(),
            Arc::new(AdmitOwner),
        ));
        let service = KWinService::new(Arc::clone(&shared));
        let ack = service.open_session(
            Some(":1.kwin".to_owned()),
            owned_by(":1.kwin", 0),
            &hello_frame(),
        );
        assert!(matches!(ack, KWinReply::HelloAck(a) if a.session_epoch == 1));
        for stale in [0, 2] {
            let push = serde_json::to_string(&KWinPush::Response {
                epoch: stale,
                response: KWinResponse::OperationOutcome(
                    crate::protocol::OperationReply::Applied {
                        operation_id: 1,
                        observed_frame: None,
                        signal_monotonic_us: None,
                    },
                ),
            })
            .expect("serialize Push");
            let reply = service.ingest(Some(":1.kwin".to_owned()), owned_by(":1.kwin", 1), &push);
            assert!(
                matches!(&reply, KWinReply::Refused { reason } if reason.contains("stale response epoch")),
                "epoch {stale}: {reply:?}"
            );
        }
    }
}
