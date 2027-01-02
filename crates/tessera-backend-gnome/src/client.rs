// SPDX-License-Identifier: GPL-3.0-or-later
//! Client endpoint for GNOME Shell Wayland IPC communication.

use std::collections::HashMap;
use std::io;
use std::net::Shutdown;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tessera_backend::IpcFault;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::normalize::physical_size_from_report;
use tessera_backend::facets::{OutputId, OutputInfo, Snapshot, WindowInfo, WindowMetadata};
use tessera_backend::operation::{Clock, DiagnosticCode, OperationId, SystemClock, TraceInstant};
use tessera_backend::timing::IPC_COMMAND_DEADLINE;
use tessera_backend::{EVENT_QUEUE_LIMIT, EdidIdentity, EventGate, Intake};
use tessera_backend_bridge::WireRect;
use tessera_backend_bridge::{Page, read_pages};
use tessera_core::SessionEpoch;
use tessera_core::WorkspaceId;
use tessera_core::geometry::{RationalScale, Rect};
use tessera_core::layout::WindowId;
use tessera_core::{PhysicalSize, PhysicalUnknown};

use crate::error::GnomeIpcError;
use crate::protocol::{
    EXTENSION_UUID, GnomeCommand, GnomeEvent, GnomeOutputDto, GnomeResponse, GnomeSnapshotPage,
    HandshakePayload, HandshakeRole, Observation, OperationReply, PROTOCOL_VERSION,
    REASON_CONTROLLER_BUSY, REASON_EXTENSION_DISABLED, REASON_STALE_EPOCH, REASON_WINDOW_NOT_FOUND,
    REASON_WORKSPACE_NOT_FOUND, WindowStateAction,
};
use crate::transport::{PeerVerifier, UnixTransport};

pub mod bridge;
mod hotkey_exchange;
mod indicator_exchange;
pub use hotkey_exchange::HotkeyReply;

mod snapshot;
mod submit;

mod link;
use link::*;

/// GNOME Shell and this clock both use Linux CLOCK_MONOTONIC.
pub struct GnomeTraceClock;

impl Clock for GnomeTraceClock {
    fn now(&self) -> Instant {
        SystemClock.now()
    }

    /// Dates are whole microseconds and never repeat: two events dated one after the other
    /// (the signal, then the re-read) keep that order when read back from their dates.
    fn trace_now(&self) -> TraceInstant {
        static LAST_MICROS: AtomicU64 = AtomicU64::new(0);
        let at = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let now = u64::try_from(at.tv_sec).expect("monotonic seconds") * 1_000_000
            + u64::try_from(at.tv_nsec / 1_000).expect("monotonic microseconds");
        let mut dated = now;
        let _ = LAST_MICROS.try_update(Ordering::SeqCst, Ordering::SeqCst, |last| {
            dated = now.max(last + 1);
            Some(dated)
        });
        TraceInstant::Monotonic(Duration::from_micros(dated))
    }
}

/// Self-pipe waking the session driver when new events arrive. Without one (descriptor
/// exhaustion) wake-ups are lost, so `connect` refuses with the permanent `WakePipe` error.
#[derive(Debug)]
pub struct GnomeWakePipe {
    pipe: Option<tessera_backend::WakePipe>,
}

impl GnomeWakePipe {
    pub fn new() -> Self {
        Self::with_factory(UnixStream::pair)
    }

    pub(crate) fn with_factory(
        factory: impl FnOnce() -> io::Result<(UnixStream, UnixStream)>,
    ) -> Self {
        let pipe = tessera_backend::WakePipe::with_factory(factory)
            .inspect_err(|error| {
                tessera_backend::trace::log_handshake_refused(crate::adapter::GNOME_WAYLAND_SLUG, &format_args!("failed to create the GNOME wake self-pipe; connecting will be refused error={}", error));
            })
            .ok();
        Self { pipe }
    }

    pub fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.pipe.as_ref().map(tessera_backend::WakePipe::wake_fd)
    }

    pub fn drain(&self) {
        if let Some(pipe) = &self.pipe {
            pipe.drain();
        }
    }

    pub fn wake(&self) {
        if let Some(pipe) = &self.pipe {
            pipe.wake();
        }
    }
}

impl Default for GnomeWakePipe {
    fn default() -> Self {
        Self::new()
    }
}

/// Client state managing connection, epoch binding, sequence numbers, and mutation gating.
pub struct GnomeIpcClient {
    /// The peer is an extension of another release, connected in its own protocol version.
    pub(crate) older_protocol: bool,
    link: Option<ClientLink>,
    epoch: u64,
    supported_operations: Vec<String>,
    /// Set by the first handshake that announced the indicator, and kept.
    indicator_once: bool,
    /// Sequence check, resnapshot verdict, event backlog and last known frames (snapshot, then
    /// pushed ones: what a move is compared against).
    gate: EventGate<GnomeEvent>,
    #[cfg(feature = "test-doubles")]
    wire_sequence: Option<Vec<(u64, u64)>>,
    /// Classification of the windows of the latest complete snapshot, replaced whole with it.
    metadata: HashMap<WindowId, WindowMetadata>,
    wake_pipe: Arc<GnomeWakePipe>,
    /// Why the latest `connect` failed; cleared by a successful one. Lets the probe tell an
    /// incompatible or unproven extension from an absent one.
    last_connect_failure: Option<GnomeIpcError>,
    /// Why the latest `connect` was refused by the extension's handshake; cleared on each attempt.
    last_refused_hello: Option<String>,
    /// The session token the extension issued in its ack: sent with every request after the
    /// handshake, gone with the connection.
    session_token: Option<String>,
    /// Whether this client handshakes as a read-only observer (no controller slot, no token).
    observer: bool,
    outputs: HashMap<OutputId, OutputGeometryRecord>,
    /// Where the entries picked in the extension's panel indicator are reported.
    indicator_sink: Option<crate::indicator::ActivationSink>,
    /// The id of the latest indicator command; each one takes a fresh id.
    indicator_operation: u64,
    /// While a lost extension is dialed again, the instant that ends every exchange of the dial.
    pub(crate) dial_until: Option<Instant>,
    /// Where the kernel lists the ports: Mutter gives no EDID number.
    pub(crate) kernel_ports: std::path::PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OutputGeometryRecord {
    pub info: OutputInfo,
    pub work_area: Rect,
    pub scale: RationalScale,
    pub spans_workspaces: bool,
}

/// The name the kernel gives to the port that Mutter calls `connector`: `HDMI-A-1` for `HDMI-1`.
fn kernel_port(connector: &str) -> std::borrow::Cow<'_, str> {
    match connector.strip_prefix("HDMI-") {
        Some(number) if number.bytes().all(|digit| digit.is_ascii_digit()) => {
            format!("HDMI-A-{number}").into()
        }
        _ => connector.into(),
    }
}

/// The identity and frame of one wire output; `None` (logged) when its geometry is invalid.
/// Inspection lists an output with a bad work area or scale, since showing it is the point.
pub(crate) fn output_info(
    o: &GnomeOutputDto,
    kernel_ports: &std::path::Path,
) -> Option<OutputInfo> {
    let Some(frame) = o.geometry.to_rect() else {
        tessera_backend::trace::log_lost_integration(
            crate::adapter::GNOME_WAYLAND_SLUG,
            &format_args!(
                "skipping output with invalid geometry frame connector={}",
                o.connector
            ),
        );
        return None;
    };
    let identity = tessera_backend_bridge::kernel_edid(kernel_ports, &kernel_port(&o.connector));
    Some(OutputInfo {
        output: OutputId::from_stable_key(&o.connector),
        // The connector Mutter reports for the output.
        connector: Some(o.connector.clone()),
        name: EdidIdentity::name_on_screen(identity.as_ref(), &o.connector),
        identity,
        frame: Some(frame),
        physical_size: match (o.size_mm, o.scale.to_scale()) {
            (Some([width_mm, height_mm]), Some(scale)) => {
                physical_size_from_report(frame, scale, width_mm, height_mm)
            }
            _ => PhysicalSize::Unknown(PhysicalUnknown::NotProvided),
        },
        primary: o.primary,
        connected: true,
    })
}

/// Converts one wire output; `None` (logged) when its geometry, work area or scale is invalid.
pub(crate) fn output_record(
    o: GnomeOutputDto,
    kernel_ports: &std::path::Path,
) -> Option<OutputGeometryRecord> {
    let info = output_info(&o, kernel_ports)?;
    let Some(work_area) = o.work_area.to_rect() else {
        tessera_backend::trace::log_lost_integration(
            crate::adapter::GNOME_WAYLAND_SLUG,
            &format_args!(
                "skipping output with invalid work area connector={}",
                o.connector
            ),
        );
        return None;
    };
    let Some(scale) = o.scale.to_scale() else {
        tessera_backend::trace::log_lost_integration(
            crate::adapter::GNOME_WAYLAND_SLUG,
            &format_args!(
                "skipping output with invalid scale connector={} scale={}",
                o.connector, o.scale.0
            ),
        );
        return None;
    };
    Some(OutputGeometryRecord {
        info,
        work_area,
        scale,
        spans_workspaces: o.spans_workspaces,
    })
}

impl GnomeIpcClient {
    fn next_session_epoch(previous: u64) -> Result<u64, GnomeIpcError> {
        let previous = SessionEpoch::from_raw(previous).unwrap_or_else(SessionEpoch::initial);
        let clock_micros = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros();
        let clock_micros = u64::try_from(clock_micros).unwrap_or(u64::MAX);
        previous
            .next_after(clock_micros)
            .map(SessionEpoch::get)
            .ok_or_else(|| {
                GnomeIpcError::Fault(IpcFault::Serialization(
                    "session epoch exhausted".to_owned(),
                ))
            })
    }
    /// Creates a disconnected client.
    pub fn new() -> Self {
        Self::with_wake_pipe(GnomeWakePipe::new())
    }

    /// Creates a disconnected client that handshakes as a read-only observer: it never takes the
    /// extension's controller slot, so it can read the Shell next to the running daemon.
    pub fn observer() -> Self {
        Self {
            observer: true,
            ..Self::new()
        }
    }

    pub(crate) fn with_wake_pipe(wake_pipe: GnomeWakePipe) -> Self {
        Self {
            link: None,
            epoch: 1,
            supported_operations: Vec::new(),
            indicator_once: false,
            gate: EventGate::new(),
            #[cfg(feature = "test-doubles")]
            wire_sequence: None,
            metadata: HashMap::new(),
            wake_pipe: Arc::new(wake_pipe),
            older_protocol: false,
            last_connect_failure: None,
            last_refused_hello: None,
            session_token: None,
            observer: false,
            outputs: HashMap::new(),
            indicator_sink: None,
            indicator_operation: 0,
            dial_until: None,
            kernel_ports: tessera_backend_bridge::KERNEL_PORTS.into(),
        }
    }

    /// The client with another folder in place of the one of the kernel, for a compositor whose
    /// ports are not the ones of this computer.
    #[must_use]
    pub fn with_kernel_ports(self, folder: std::path::PathBuf) -> Self {
        Self {
            kernel_ports: folder,
            ..self
        }
    }

    /// Returns a reference to the shared wake pipe.
    pub fn wake_pipe(&self) -> std::sync::Arc<GnomeWakePipe> {
        std::sync::Arc::clone(&self.wake_pipe)
    }

    /// Whether the client is currently connected and handshaked.
    pub fn is_connected(&self) -> bool {
        self.link.is_some()
    }

    /// Current session epoch.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// The error of the latest failed `connect`, if the last attempt failed.
    pub fn last_connect_failure(&self) -> Option<&GnomeIpcError> {
        self.last_connect_failure.as_ref()
    }

    /// The reason the latest `connect` was refused by the extension's handshake, if it was.
    pub fn last_refused_hello(&self) -> Option<&str> {
        self.last_refused_hello.as_deref()
    }

    /// Starts recording `(epoch, sequence)` for decoded events before the event gate.
    #[cfg(feature = "test-doubles")]
    pub fn capture_wire_sequence(&mut self) {
        self.wire_sequence = Some(Vec::new());
    }

    /// Takes the capture, including events already queued by the socket reader.
    #[cfg(feature = "test-doubles")]
    pub fn take_wire_sequence(&mut self) -> Option<Vec<(u64, u64)>> {
        self.pump_link();
        self.wire_sequence.take()
    }

    /// Ingests an event and validates its sequence number.
    pub fn ingest_event(&mut self, event: GnomeEvent) -> Result<(), GnomeIpcError> {
        #[cfg(feature = "test-doubles")]
        if let Some(sequence) = &mut self.wire_sequence {
            sequence.push((event.epoch(), event.seq()));
        }
        if event.epoch() != self.epoch {
            // An event of another epoch is a stream this client never acknowledged: whatever
            // the peer changed under it is unseen, so mutations wait for a snapshot.
            self.gate.require_resnapshot();
            return Err(GnomeIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: event.epoch(),
                active_epoch: self.epoch,
            }));
        }

        // A gap is handed up as the fault: the event is dropped and a resnapshot is demanded.
        if self.gate.ingest(event).map_err(IpcFault::from)? == Intake::Overflowed {
            tessera_backend::trace::log_lost_integration(
                crate::adapter::GNOME_WAYLAND_SLUG,
                &format_args!(
                    "GNOME event backlog overflowed: oldest event dropped, resnapshot required"
                ),
            );
        }
        Ok(())
    }

    pub(crate) fn reports_mouse_resize(&self) -> bool {
        self.is_connected()
            && self
                .supported_operations
                .iter()
                .any(|name| name == tessera_backend_bridge::POINTER_RESIZE_EVENT)
    }

    /// What the peer announced at the handshake, within what this adapter implements.
    pub fn announced_operations(&self) -> OperationSet {
        OperationSet::announced(
            adapter_operations(),
            self.supported_operations.iter().map(String::as_str),
        )
    }

    /// Takes the events the extension pushed since the last call, in order, draining the wake pipe.
    pub fn drain_events(&mut self) -> Vec<GnomeEvent> {
        self.drain_slots()
            .into_iter()
            .filter_map(|slot| match slot {
                tessera_backend::Slot::Event(event) => Some(event),
                tessera_backend::Slot::Lost { .. } => None,
            })
            .collect()
    }

    fn drain_slots(&mut self) -> Vec<tessera_backend::Slot<GnomeEvent>> {
        self.drain_wake();
        self.pump_link();
        self.gate.drain()
    }

    /// Borrows the read end of the wakeup pipe for polling.
    pub fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.wake_pipe.wake_fd()
    }

    /// Drains the wakeup pipe until the descriptor is not readable.
    pub fn drain_wake(&self) {
        self.wake_pipe.drain();
    }

    /// Signals the wakeup pipe with a single byte, waking the sleeping session loop.
    pub fn wake(&self) {
        self.wake_pipe.wake();
    }
}

/// What this adapter implements: the operations of the shared bridges plus the reads only the
/// GNOME extension answers (the workspaces, the inspection behind `--debug-info`, the pointer).
pub(crate) fn implemented_operations() -> OperationSet {
    use tessera_backend::Facet;
    OperationSet::serving(&[
        Facet::WorkspaceEnumeration,
        Facet::Inspection,
        Facet::PointerPosition,
    ])
    .iter()
    .fold(
        tessera_backend_bridge::BRIDGE_OPERATIONS,
        OperationSet::with,
    )
}

/// The operations only this extension offers on top of the bridge ones: the global hotkeys (the
/// KWin script has none).
pub(crate) const HOTKEY_OPERATIONS: [BackendOperation; 2] = [
    BackendOperation::GlobalHotkeyRegister,
    BackendOperation::GlobalHotkeyUnregister,
];

/// Everything this adapter handles: the bridge operations plus the hotkeys.
fn adapter_operations() -> OperationSet {
    HOTKEY_OPERATIONS
        .into_iter()
        .fold(implemented_operations(), OperationSet::with)
}

/// True when an exchange ended without the peer's answer (the deadline passed, or too many events
/// came first): the peer may still act on the command, so the outcome is unknown.
fn is_unanswered(error: &GnomeIpcError) -> bool {
    tessera_backend::facets::command_outcome_unknown(
        matches!(error, GnomeIpcError::Timeout),
        matches!(error, GnomeIpcError::InterleavedEventLimit { .. }),
    )
}

/// The typed diagnostic of a wire refusal reason.
fn denial_code(reason: &str) -> DiagnosticCode {
    match reason {
        REASON_EXTENSION_DISABLED => DiagnosticCode::ExtensionDisabled,
        REASON_STALE_EPOCH => DiagnosticCode::StaleEpoch,
        REASON_WINDOW_NOT_FOUND => DiagnosticCode::WindowNotFound,
        REASON_WORKSPACE_NOT_FOUND => DiagnosticCode::WorkspaceNotFound,
        _ => DiagnosticCode::RequestFailed,
    }
}

impl Default for GnomeIpcClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    fn fake(frames: Vec<Inbound>) -> impl FnMut() -> Result<Inbound, GnomeIpcError> {
        let mut queue = VecDeque::from(frames);
        move || queue.pop_front().ok_or(GnomeIpcError::Timeout)
    }

    fn late_event() -> Inbound {
        Inbound::Event(GnomeEvent::WindowAppeared {
            seq: 1,
            epoch: 1,
            window_id: 9,
        })
    }

    #[test]
    fn late_event_after_outcome_is_queued_and_next_response_is_read() {
        let outcome = Inbound::Response(GnomeResponse::OperationOutcome(OperationReply::Applied {
            operation_id: 1,
            observed_frame: None,
            signal_monotonic_us: None,
        }));
        let mut next = fake(vec![outcome]);
        let (resp, interleaved) = read_matching(
            &mut next,
            "OperationOutcome",
            &|r| matches!(r, GnomeResponse::OperationOutcome(o) if o.operation_id() == 1),
        )
        .unwrap();
        assert!(matches!(resp, GnomeResponse::OperationOutcome(_)));
        assert!(interleaved.is_empty());

        // The late event arrives before the next command's response.
        let applied = |operation_id| OperationReply::Applied {
            operation_id,
            observed_frame: None,
            signal_monotonic_us: None,
        };
        let mut next = fake(vec![
            late_event(),
            Inbound::Response(GnomeResponse::OperationOutcome(applied(7))),
        ]);
        let (resp, interleaved) = read_matching(
            &mut next,
            "OperationOutcome",
            &|r| matches!(r, GnomeResponse::OperationOutcome(o) if o.operation_id() == 7),
        )
        .unwrap();
        assert_eq!(resp, GnomeResponse::OperationOutcome(applied(7)));
        assert_eq!(interleaved.len(), 1);
    }

    #[test]
    fn outcome_with_wrong_operation_id_is_a_typed_protocol_error() {
        let wrong = Inbound::Response(GnomeResponse::OperationOutcome(OperationReply::Applied {
            operation_id: 2,
            observed_frame: None,
            signal_monotonic_us: None,
        }));
        let mut next = fake(vec![wrong]);
        let err = read_matching(
            &mut next,
            "OperationOutcome",
            &|r| matches!(r, GnomeResponse::OperationOutcome(o) if o.operation_id() == 1),
        )
        .unwrap_err();
        assert!(matches!(err, GnomeIpcError::UnexpectedResponse { .. }));
    }

    #[test]
    fn unexpected_response_type_is_a_typed_protocol_error() {
        let mut next = fake(vec![Inbound::Response(GnomeResponse::OperationOutcome(
            OperationReply::Applied {
                operation_id: 3,
                observed_frame: None,
                signal_monotonic_us: None,
            },
        ))]);
        let err = read_matching(&mut next, "SnapshotPage", &|r| {
            matches!(r, GnomeResponse::SnapshotPage(_))
        })
        .unwrap_err();
        assert!(matches!(err, GnomeIpcError::UnexpectedResponse { .. }));
    }
}
