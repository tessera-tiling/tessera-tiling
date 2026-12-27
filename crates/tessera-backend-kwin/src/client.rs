// SPDX-License-Identifier: GPL-3.0-or-later
//! Daemon-side synchronous facade over the D-Bus service the KWin script talks to.
//!
//! KWin's script engine only has an outbound `callDBus`, so the daemon owns the bus name and the
//! script is a long-poll client (`Hello`, `Poll`, `Push`). A round trip queues one command on the
//! session and blocks the calling thread until the script pushes its response.

pub(crate) mod bridge;
mod layout;
mod pick;
mod settle;
mod snapshot;
mod submit;
pub(crate) mod wake;

pub use bridge::KwinBridgeClient;

use std::os::fd::BorrowedFd;
use std::sync::{Arc, Mutex, MutexGuard};
use tessera_backend::IpcFault;
use tessera_backend::timing::SCRIPT_FAREWELL;

use futures_lite::future;
use tessera_backend::Slot;
use tessera_backend::Unanswered;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::{OutputId, Snapshot, WindowMetadata};
use tessera_backend::operation::{Clock, DiagnosticCode, OperationId, SystemClock};
use tessera_core::geometry::{RationalScale, Rect};
use tessera_core::layout::WindowId;

use self::pick::PickState;
use crate::error::KWinIpcError;
use crate::origin::{PeerOrigin, UnverifiableOrigin};
use crate::protocol::{
    BUS_NAME, KWinCommand, KWinEvent, KWinResponse, OBJECT_PATH, OperationReply,
};
use crate::service::{KWinService, Session, Shared, State, Timeouts, close_session};

/// The daemon's end of the script IPC. Every method takes `&self`, so one client is shared with
/// `Arc` between the adapter and its session driver.
pub struct KWinIpcClient {
    shared: Arc<Shared>,
    /// One round trip at a time: a session has a single command slot and a single response slot.
    round_trip: Mutex<()>,
    pick: PickState,
    /// Set on a client that only inspects: the connection its `Inspect` calls go out on. Such a
    /// client never serves the endpoint and never has a script session of its own.
    inspect_bus: Option<zbus::Connection>,
    /// Where the kernel lists the ports: KWin gives no EDID number.
    kernel_ports: std::path::PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KWinOutputGeometry {
    pub work_area: Option<Rect>,
    pub scale: Option<RationalScale>,
}

impl KWinIpcClient {
    /// Creates a disconnected client with the default timeouts.
    pub fn new() -> Self {
        Self::with_timeouts(Timeouts::default())
    }

    /// Creates a disconnected client with explicit timeouts (tests shorten them).
    pub fn with_timeouts(timeouts: Timeouts) -> Self {
        Self::with_origin(timeouts, Arc::new(UnverifiableOrigin))
    }

    /// Creates a disconnected client whose peer gate is `origin`.
    ///
    /// The default gate ([`UnverifiableOrigin`]) admits nobody: nothing on this platform
    /// proves the compositor's executable identity, so an unproven peer is refused. Only a
    /// caller that can attest its peer installs another gate.
    pub fn with_origin(timeouts: Timeouts, origin: Arc<dyn PeerOrigin>) -> Self {
        Self::with_origin_and_clock(timeouts, origin, Arc::new(SystemClock))
    }

    /// Creates a client with an injected monotonic clock.
    pub fn with_origin_and_clock(
        timeouts: Timeouts,
        origin: Arc<dyn PeerOrigin>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            shared: Arc::new(Shared::with_origin_and_clock(timeouts, origin, clock)),
            round_trip: Mutex::new(()),
            pick: PickState::default(),
            inspect_bus: None,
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

    /// Creates a client that lists the windows of the daemon already serving [`BUS_NAME`] on
    /// `bus`, without claiming the name: its snapshot is the daemon's last one.
    pub fn inspecting(bus: zbus::Connection) -> Self {
        Self {
            inspect_bus: Some(bus),
            ..Self::new()
        }
    }

    /// [`Self::inspecting`] on the session bus.
    pub fn inspecting_session() -> Result<Self, KWinIpcError> {
        let bus = future::block_on(zbus::Connection::session())
            .map_err(|error| KWinIpcError::Bus(error.to_string()))?;
        Ok(Self::inspecting(bus))
    }

    /// Whether this client reads the daemon's inventory instead of a script of its own.
    pub fn is_inspecting(&self) -> bool {
        self.inspect_bus.is_some()
    }

    pub fn output_geometry_record(&self, output: OutputId) -> Option<KWinOutputGeometry> {
        self.live().output_geometries.get(&output).cloned()
    }

    /// Claims [`BUS_NAME`] on the bus `builder` connects to and serves the script endpoint there.
    ///
    /// Dropping the returned connection stops the service. A name another peer already owns fails
    /// with [`KWinIpcError::NameTaken`]: the KWin script cannot tell who owns the name (its
    /// `callDBus` returns no sender and the script holds no secret a same-user process could
    /// not read from the installed script), so it would talk to that peer instead of this
    /// daemon, and the only defence is that the daemon claims the name first and reports a
    /// squatter loudly. Residual risk: a same-user process that owns the name while the daemon
    /// is down is served the window inventory (titles, application ids, frames, workspaces)
    /// and can drive the script's closed operation set. The name is requested without
    /// `AllowReplacement` and without `ReplaceExisting` (zbus defaults to both), so neither can
    /// a peer take the name from the running daemon nor does the daemon take it from one.
    pub fn serve(
        &self,
        builder: zbus::connection::Builder<'static>,
    ) -> Result<zbus::Connection, KWinIpcError> {
        self.shared.ensure_wake_pipe()?;
        let service = KWinService::new(Arc::clone(&self.shared));
        future::block_on(async move {
            builder
                .allow_name_replacements(false)
                .replace_existing_names(false)
                .name(BUS_NAME)
                .serve_at(OBJECT_PATH, service)
                .build()
                .await
        })
        .map_err(|error| match error {
            zbus::Error::NameTaken => KWinIpcError::NameTaken,
            other => KWinIpcError::Bus(other.to_string()),
        })
    }

    /// Ends the script session for good and closes the `connection` of [`Self::serve`].
    ///
    /// The script hears nothing of a call that fails, and then keeps its session until the
    /// liveness window ends. So the call it has open, or the next one it makes, is refused before
    /// the connection closes. A script that makes none within [`SCRIPT_FAREWELL`] is not waited for.
    pub fn leave(&self, connection: zbus::Connection) {
        {
            let mut state = self.shared.state();
            state.leaving = true;
            if state.session.is_some() {
                close_session(&mut state);
                let _ = self
                    .shared
                    .heard
                    .wait_timeout_while(state, SCRIPT_FAREWELL, |state| !state.dismissed);
            }
        }
        future::block_on(future::or(connection.graceful_shutdown(), async {
            async_io::Timer::after(SCRIPT_FAREWELL).await;
        }));
    }

    /// Whether a script session is open. A script silent for longer than the liveness timeout
    /// is dropped here.
    pub fn is_connected(&self) -> bool {
        self.live().session.is_some()
    }

    pub(crate) fn reports_mouse_resize(&self) -> bool {
        self.live().reports_mouse_resize
    }

    /// Begin a new handshake after a confirmed repair.
    pub fn reset_refusal(&self) {
        self.shared.state().last_refused_hello = None;
    }
    /// Why the last `Hello` was refused, if any.
    pub fn last_refused_hello(&self) -> Option<crate::service::HelloRefusal> {
        self.shared.state().last_refused_hello.clone()
    }

    /// Tells `sink` of every refused `Hello` (see [`crate::HelloRefusalSink`]); the first sink
    /// installed stays. Without one the library logs nothing about refusals: the cause is still
    /// reported through [`Self::last_refused_hello`] when it applies.
    pub fn set_hello_refusal_sink(&self, sink: crate::service::HelloRefusalSink) {
        self.shared.set_hello_refusal_sink(sink);
    }

    /// What the keys type in the layout in use, once KWin has given its keymap.
    pub(crate) fn layout(&self) -> Option<Arc<[tessera_backend::facets::LayoutKey]>> {
        self.shared.state().layout.clone()
    }

    /// Epoch of the latest accepted `Hello`; `0` until the script first says hello.
    pub fn epoch(&self) -> u64 {
        self.shared.state().epoch
    }

    /// Test hook: poisons the state lock as a panic inside an exchange would.
    #[cfg(test)]
    pub(crate) fn poison_for_test(&self) {
        self.shared.poison_for_test();
    }

    /// Test hook: whether the state lock is poisoned.
    #[cfg(test)]
    pub(crate) fn is_poisoned(&self) -> bool {
        self.shared.is_poisoned()
    }

    /// Validates a connected session and clears the resnapshot gate before walking pages.
    pub(crate) fn begin_snapshot_walk(&self) -> Result<u64, KWinIpcError> {
        let epoch = self.connected_epoch()?;
        self.shared.state().gate.clear_resnapshot();
        Ok(epoch)
    }

    /// Marks the gate as requiring a clean resnapshot after a failed page walk.
    pub(crate) fn mark_resnapshot_required(&self) {
        self.shared.state().gate.require_resnapshot();
    }

    /// Configured timeout budget for a full paged snapshot walk.
    pub(crate) fn snapshot_walk_budget(&self) -> std::time::Duration {
        self.shared.timeouts.snapshot_walk
    }

    /// Fetches every page of the window inventory.
    pub fn fetch_snapshot(&self) -> Result<Snapshot, KWinIpcError> {
        if let Some(bus) = &self.inspect_bus {
            return self.inspect_remote(bus);
        }
        let epoch = self.connected_epoch()?;
        // Cleared first, so a gap that lands while the pages are read raises it again.
        self.shared.state().gate.clear_resnapshot();
        let snapshot = self.read_pages(epoch);
        if snapshot.is_err() {
            self.shared.state().gate.require_resnapshot();
        }
        snapshot
    }

    /// Takes the slots (including `Slot::Lost`) the script pushed since the last call, in order, draining the wake pipe.
    pub fn drain_slots(&self) -> Vec<Slot<KWinEvent>> {
        self.shared.drain_wake();
        self.shared.state().gate.drain()
    }

    /// Takes the events the script pushed since the last call, in order, draining the wake pipe.
    pub fn drain_events(&self) -> Vec<KWinEvent> {
        self.drain_slots()
            .into_iter()
            .filter_map(|slot| match slot {
                Slot::Event(event) => Some(event),
                Slot::Lost { .. } => None,
            })
            .collect()
    }

    /// Starts recording `(epoch, sequence)` for decoded pushes before the event gate.
    #[cfg(feature = "test-doubles")]
    pub fn capture_wire_sequence(&self) {
        self.shared.state().wire_sequence = Some(Vec::new());
    }

    /// Takes the capture without draining application events.
    #[cfg(feature = "test-doubles")]
    pub fn take_wire_sequence(&self) -> Option<Vec<(u64, u64)>> {
        self.shared.state().wire_sequence.take()
    }

    /// Whether this process serves the script endpoint; asking never creates the wake pipe.
    pub fn serves_endpoint(&self) -> bool {
        self.shared.serves_endpoint()
    }

    /// Borrows the read end of the wakeup pipe for polling.
    pub fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.shared.wake_fd()
    }

    /// Drains the wakeup pipe.
    pub fn drain_wake(&self) {
        self.shared.drain_wake();
    }

    /// What the latest complete snapshot said about `window`; `None` for a window it did not list.
    pub fn window_metadata(&self, window: WindowId) -> Option<WindowMetadata> {
        self.live().metadata.get(&window).cloned()
    }

    /// The process that owns `window`, as the latest complete snapshot reported it.
    pub fn window_pid(&self, window: WindowId) -> Option<u32> {
        self.live().pids.get(&window).copied()
    }

    /// What the script announced in its `Hello`, within what this adapter implements.
    pub fn announced_operations(&self) -> OperationSet {
        self.live().announced
    }

    /// Checks the session, queues `command` and returns the script's response to it, or why it
    /// never reached the script or the script refused it.
    fn dispatch_response(
        &self,
        epoch: u64,
        needs: &[BackendOperation],
        command: KWinCommand,
    ) -> Result<Result<KWinResponse, Unanswered>, KWinIpcError> {
        {
            let state = self.live();
            if epoch != state.epoch {
                return Err(KWinIpcError::Fault(IpcFault::StaleEpoch {
                    command_epoch: epoch,
                    active_epoch: state.epoch,
                }));
            }
            // The script never announced it, or is gone: not attempted.
            if state.session.is_none() || !needs.iter().all(|op| state.announced.contains(*op)) {
                return Ok(Err(Unanswered::Unavailable));
            }
            if state.gate.resnapshot_required() {
                return Err(KWinIpcError::Fault(IpcFault::ResnapshotRequired));
            }
        }

        let response = match self.exchange(epoch, command) {
            Ok(response) => response,
            // The script may still apply the change after we stop waiting (the session is already
            // dropped by `exchange`): unknown outcome, same contract as every other backend.
            Err(KWinIpcError::Timeout) => return Ok(Err(Unanswered::TimedOut)),
            Err(err) => return Err(err),
        };
        if matches!(response, KWinResponse::Refused { .. }) {
            return Ok(Err(Unanswered::Refused(DiagnosticCode::RequestFailed)));
        }
        Ok(Ok(response))
    }

    /// [`Self::dispatch_response`] for the commands the script answers with an operation outcome.
    fn dispatch(
        &self,
        epoch: u64,
        needs: &[BackendOperation],
        operation_id: OperationId,
        command: KWinCommand,
    ) -> Result<Result<OperationReply, Unanswered>, KWinIpcError> {
        let response = match self.dispatch_response(epoch, needs, command)? {
            Ok(response) => response,
            Err(unanswered) => return Ok(Err(unanswered)),
        };
        let KWinResponse::OperationOutcome(outcome) = response else {
            return Err(KWinIpcError::Fault(IpcFault::Serialization(format!(
                "unexpected operation response: {response:?}"
            ))));
        };
        if outcome.operation_id() != operation_id.0 {
            return Err(KWinIpcError::Fault(IpcFault::Serialization(format!(
                "outcome for operation {}, expected {}",
                outcome.operation_id(),
                operation_id.0
            ))));
        }
        Ok(Ok(outcome))
    }

    /// The state, with a script that went silent past the liveness timeout already dropped.
    fn live(&self) -> MutexGuard<'_, State> {
        let mut state = self.shared.state();
        let silent = state.last_seen.is_some_and(|seen| {
            self.shared.clock.now().saturating_duration_since(seen) > self.shared.timeouts.liveness
        });
        if silent {
            close_session(&mut state);
        }
        state
    }

    fn connected_epoch(&self) -> Result<u64, KWinIpcError> {
        let state = self.live();
        if state.session.is_some() {
            Ok(state.epoch)
        } else {
            Err(KWinIpcError::Fault(IpcFault::Disconnected))
        }
    }

    /// Closes `session` unless a newer `Hello` already replaced it.
    fn drop_session(&self, session: &Arc<Session>) {
        let mut state = self.shared.state();
        if state.owns(session) {
            close_session(&mut state);
        }
    }

    /// Sends `command`, stamped with `epoch`, to the script and waits for its response.
    ///
    /// A command that cannot be queued or gets no answer drops the session: the script reopens
    /// it with its next `Hello`, and the command is never replayed into the new one.
    fn exchange(&self, epoch: u64, command: KWinCommand) -> Result<KWinResponse, KWinIpcError> {
        let _turn = self.round_trip.lock().unwrap_or_else(|poisoned| {
            self.round_trip.clear_poison();
            close_session(&mut self.shared.state());
            poisoned.into_inner()
        });
        let session = self
            .shared
            .state()
            .session
            .clone()
            .ok_or(KWinIpcError::Fault(IpcFault::Disconnected))?;
        if session.epoch != epoch {
            return Err(KWinIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: epoch,
                active_epoch: session.epoch,
            }));
        }
        if session.command_tx.try_send(command).is_err() {
            self.drop_session(&session);
            return Err(KWinIpcError::Fault(IpcFault::Disconnected));
        }

        let timeout = self.shared.timeouts.command;
        let answer = future::block_on(future::or(
            async {
                session
                    .response_rx
                    .recv()
                    .await
                    .map_err(|_| KWinIpcError::Fault(IpcFault::Disconnected))
            },
            async {
                async_io::Timer::after(timeout).await;
                Err(KWinIpcError::Timeout)
            },
        ));
        if answer.is_err() {
            self.drop_session(&session);
        }
        answer
    }
}

impl Default for KWinIpcClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Short enough that a command nobody answers fails the test quickly.
    const UNANSWERED_COMMAND_TIMEOUT: Duration = Duration::from_millis(50);

    // `dispatch` and `read_pages` read the epoch before taking the round-trip turn, so a `Hello`
    // can supersede the session in between: only the session-bound check keeps the old command
    // out of the new session.
    #[test]
    fn an_exchange_stamped_with_a_superseded_epoch_never_reaches_the_new_session() {
        let client = KWinIpcClient::with_timeouts(Timeouts {
            command: UNANSWERED_COMMAND_TIMEOUT,
            ..Timeouts::default()
        });
        let session = Arc::new(Session::new(2, ":1.42".to_owned()));
        {
            let mut state = client.shared.state();
            state.epoch = 2;
            state.session = Some(Arc::clone(&session));
        }

        let result = client.exchange(
            1,
            KWinCommand::RequestSnapshotPage {
                epoch: 1,
                page_index: 0,
                include_workspace_keys: true,
            },
        );

        assert_eq!(
            result.unwrap_err(),
            KWinIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: 1,
                active_epoch: 2
            })
        );
        assert!(session.command_rx.try_recv().is_err());
        assert!(client.shared.state().owns(&session));
    }
}
