// SPDX-License-Identifier: GPL-3.0-or-later
//! The extension link: the reader thread, the matching of replies to requests, and the exchange deadline.

use super::*;

/// Predicate selecting the response a command is waiting for.
pub(super) type Matcher<'a> = &'a dyn Fn(&GnomeResponse) -> bool;

/// Sends one command and reads frames until the matching response arrives, bounded by `deadline`.
/// Events preceding it are returned in arrival order for ordered ingestion.
pub(super) fn exchange_until(
    link: &mut ClientLink,
    json: &[u8],
    deadline: Instant,
    expected: &'static str,
    matches: Matcher<'_>,
) -> Result<(GnomeResponse, Vec<GnomeEvent>), GnomeIpcError> {
    link.send_before(json, deadline)?;
    read_matching(|| link.receive_before(deadline), expected, matches)
}

/// A frame classified by the reader thread.
#[derive(Debug)]
pub(super) enum Inbound {
    Response(GnomeResponse),
    Event(GnomeEvent),
}

/// Decodes a raw frame into either a response or an event; non-fatal decode errors leave the
/// stream framing intact.
pub(super) fn decode_inbound(bytes: &[u8]) -> Result<Inbound, GnomeIpcError> {
    match serde_json::from_slice::<GnomeResponse>(bytes) {
        Ok(resp) => Ok(Inbound::Response(resp)),
        Err(response_err) => match serde_json::from_slice::<GnomeEvent>(bytes) {
            Ok(event) => Ok(Inbound::Event(event)),
            Err(_) => Err(GnomeIpcError::Fault(IpcFault::Serialization(
                response_err.to_string(),
            ))),
        },
    }
}

/// Guard joining the reader thread when the link is dropped.
pub(super) struct ReaderGuard {
    pub(super) handle: Option<JoinHandle<()>>,
}

impl Drop for ReaderGuard {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Connection state: writer half on the calling thread, background reader thread delivering
/// decoded frames and signalling the wake pipe.
pub(super) struct ClientLink {
    pub(super) transport: UnixTransport,
    /// Held so drop can shut down the socket to unblock the reader thread.
    pub(super) stream_clone: UnixStream,
    // Declared before `receiver`: fields drop in order, so only the explicit `receiver.take()` in
    // `Drop for ClientLink` frees a reader blocked in `send()` before this guard joins it.
    pub(super) _reader: ReaderGuard,
    pub(super) receiver: Option<Receiver<Result<Inbound, GnomeIpcError>>>,
}

impl ClientLink {
    pub(super) fn start(
        transport: UnixTransport,
        wake_pipe: Arc<GnomeWakePipe>,
    ) -> Result<Self, GnomeIpcError> {
        let stream_clone = transport
            .stream()
            .try_clone()
            .map_err(|e| GnomeIpcError::Io(e.to_string()))?;
        let mut reader_stream = transport
            .stream()
            .try_clone()
            .map_err(|e| GnomeIpcError::Io(e.to_string()))?;
        // Reader thread runs blocking I/O: clear any leftover timeouts from previous usage.
        let _ = reader_stream.set_nonblocking(false);
        let _ = reader_stream.set_read_timeout(None);

        let (tx, rx) = sync_channel::<Result<Inbound, GnomeIpcError>>(EVENT_QUEUE_LIMIT);

        let handle = thread::Builder::new()
            .name("tessera-gnome-reader".to_owned())
            .spawn(move || {
                run_reader_loop(&mut reader_stream, &wake_pipe, tx);
            })
            .map_err(|e| GnomeIpcError::Io(e.to_string()))?;

        Ok(Self {
            transport,
            stream_clone,
            _reader: ReaderGuard {
                handle: Some(handle),
            },
            receiver: Some(rx),
        })
    }

    pub(super) fn send_before(
        &mut self,
        json: &[u8],
        deadline: Instant,
    ) -> Result<(), GnomeIpcError> {
        let left = remaining(deadline)?;
        self.transport.send_within(json, Some(left))
    }

    pub(super) fn receive_before(&mut self, deadline: Instant) -> Result<Inbound, GnomeIpcError> {
        let rx = self
            .receiver
            .as_ref()
            .ok_or(GnomeIpcError::Fault(IpcFault::Disconnected))?;
        let left = remaining(deadline)?;
        match rx.recv_timeout(left) {
            Ok(item) => item,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(GnomeIpcError::Timeout),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err(GnomeIpcError::Fault(IpcFault::Disconnected))
            }
        }
    }

    pub(super) fn try_receive(&mut self) -> Option<Result<Inbound, GnomeIpcError>> {
        let rx = self.receiver.as_ref()?;
        match rx.try_recv() {
            Ok(item) => Some(item),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Err(GnomeIpcError::Fault(IpcFault::Disconnected)))
            }
        }
    }
}

impl Drop for ClientLink {
    fn drop(&mut self) {
        // 1. Shut down the socket so a reader blocked in read_frame sees EOF.
        let _ = self.stream_clone.shutdown(Shutdown::Both);
        // 2. Drop the receiver so a reader blocked in send() sees disconnected and exits.
        drop(self.receiver.take());
        // 3. ReaderGuard will join the thread.
    }
}

pub(super) fn run_reader_loop(
    stream: &mut UnixStream,
    wake_pipe: &GnomeWakePipe,
    sender: SyncSender<Result<Inbound, GnomeIpcError>>,
) {
    loop {
        match crate::transport::read_frame(stream) {
            Ok(bytes) => match decode_inbound(&bytes) {
                Ok(inbound) => {
                    let is_event = matches!(inbound, Inbound::Event(_));
                    if sender.send(Ok(inbound)).is_err() {
                        break;
                    }
                    if is_event {
                        wake_pipe.wake();
                    }
                }
                Err(err) => {
                    if sender.send(Err(err)).is_err() {
                        break;
                    }
                }
            },
            Err(err) => {
                let _ = sender.send(Err(err));
                // A hangup, reset, or broken pipe is terminal: wake the session loop once so
                // an idle driver notices the lost peer promptly, then exit the thread.
                wake_pipe.wake();
                break;
            }
        }
    }
}

/// The single read loop: events are queued (bounded), the matching response is returned, and any
/// other response is a typed protocol error. `Refused` always passes so callers can map it.
pub(super) fn read_matching(
    mut next: impl FnMut() -> Result<Inbound, GnomeIpcError>,
    expected: &'static str,
    matches: Matcher<'_>,
) -> Result<(GnomeResponse, Vec<GnomeEvent>), GnomeIpcError> {
    let mut interleaved = Vec::new();
    loop {
        match next()? {
            Inbound::Response(resp)
                if matches(&resp) || matches!(resp, GnomeResponse::Refused { .. }) =>
            {
                return Ok((resp, interleaved));
            }
            Inbound::Response(other) => {
                return Err(GnomeIpcError::UnexpectedResponse {
                    expected,
                    got: format!("{other:?}"),
                });
            }
            Inbound::Event(event) => {
                if interleaved.len() == EVENT_QUEUE_LIMIT {
                    return Err(GnomeIpcError::InterleavedEventLimit {
                        limit: EVENT_QUEUE_LIMIT,
                    });
                }
                interleaved.push(event);
            }
        }
    }
}

/// Time left until `deadline`; zero is not a valid socket timeout, so an expired deadline is `Timeout`.
pub(super) fn remaining(deadline: Instant) -> Result<Duration, GnomeIpcError> {
    deadline
        .checked_duration_since(SystemClock.now())
        .filter(|left| !left.is_zero())
        .ok_or(GnomeIpcError::Timeout)
}

impl GnomeIpcClient {
    /// Connects to a Unix transport, verifies peer UID, and performs the handshake.
    pub fn connect(
        &mut self,
        transport: UnixTransport,
        verifier: &dyn PeerVerifier,
        expected_uid: u32,
    ) -> Result<HandshakePayload, GnomeIpcError> {
        self.connect_as(PROTOCOL_VERSION, transport, verifier, expected_uid)
    }

    /// [`Self::connect`] in the version of an extension from another release.
    pub(crate) fn connect_as(
        &mut self,
        version: u32,
        transport: UnixTransport,
        verifier: &dyn PeerVerifier,
        expected_uid: u32,
    ) -> Result<HandshakePayload, GnomeIpcError> {
        self.last_refused_hello = None;
        let result = self.try_connect(version, transport, verifier, expected_uid);
        self.last_connect_failure = result.as_ref().err().cloned();
        result
    }

    fn try_connect(
        &mut self,
        version: u32,
        transport: UnixTransport,
        verifier: &dyn PeerVerifier,
        expected_uid: u32,
    ) -> Result<HandshakePayload, GnomeIpcError> {
        if self.wake_pipe.wake_fd().is_none() {
            return Err(GnomeIpcError::WakePipe(
                "file descriptor exhaustion or pipe creation error".to_owned(),
            ));
        }
        // Authenticate peer
        verifier.verify(transport.stream(), expected_uid)?;

        let proposed_epoch = Self::next_session_epoch(self.epoch)?;
        self.epoch = proposed_epoch;
        let deadline = self.exchange_deadline();
        let mut link = ClientLink::start(transport, Arc::clone(&self.wake_pipe))?;
        let handshake_req = GnomeCommand::Handshake(HandshakePayload {
            protocol_version: version,
            extension_uuid: EXTENSION_UUID.to_string(),
            session_epoch: proposed_epoch,
            session_token: None,
            role: self.observer.then_some(HandshakeRole::Observer),
            supported_operations: adapter_operations()
                .iter()
                .map(|op| op.as_str().to_owned())
                .collect(),
        });

        let json = serde_json::to_vec(&handshake_req)
            .map_err(|e| GnomeIpcError::Fault(IpcFault::Serialization(e.to_string())))?;

        let (response, interleaved) =
            exchange_until(&mut link, &json, deadline, "HandshakeAck", &|r| {
                matches!(r, GnomeResponse::HandshakeAck(_))
            })?;
        match response {
            GnomeResponse::HandshakeAck(ack) => {
                if ack.protocol_version != version {
                    self.disconnect();
                    return Err(GnomeIpcError::Fault(IpcFault::IncompatibleVersion {
                        found: ack.protocol_version,
                        expected: PROTOCOL_VERSION,
                    }));
                }
                if ack.session_epoch != proposed_epoch {
                    self.disconnect();
                    return Err(GnomeIpcError::Fault(IpcFault::StaleEpoch {
                        command_epoch: ack.session_epoch,
                        active_epoch: proposed_epoch,
                    }));
                }
                let token = ack.session_token.clone().filter(|token| !token.is_empty());
                if token.is_none() && !self.observer {
                    self.disconnect();
                    return Err(GnomeIpcError::MissingSessionToken);
                }
                self.older_protocol = version != PROTOCOL_VERSION;
                self.link = Some(link);
                self.supported_operations = ack.supported_operations.clone();
                self.indicator_once |= self.indicator_announced();
                self.epoch = ack.session_epoch;
                self.session_token = token;
                // Nothing of the previous connection survives: no replay of its events or frames.
                self.gate.restart(false);
                self.ingest_all(interleaved)?;
                self.wake();
                Ok(ack)
            }
            GnomeResponse::Refused {
                reason,
                protocol_version,
            } => {
                self.last_refused_hello = Some(reason.clone());
                self.disconnect();
                if reason == REASON_CONTROLLER_BUSY {
                    Err(GnomeIpcError::ControllerBusy)
                } else if let Some(expected) = protocol_version {
                    Err(GnomeIpcError::Fault(IpcFault::IncompatibleVersion {
                        found: PROTOCOL_VERSION,
                        expected,
                    }))
                } else {
                    Err(GnomeIpcError::Fault(IpcFault::Serialization(format!(
                        "handshake refused: {reason}"
                    ))))
                }
            }
            other => {
                self.disconnect();
                Err(GnomeIpcError::Fault(IpcFault::Serialization(format!(
                    "unexpected handshake response: {other:?}"
                ))))
            }
        }
    }

    /// Disconnects transport and invalidates connection state.
    pub fn disconnect(&mut self) {
        self.link = None;
        self.supported_operations.clear();
        self.session_token = None;
        self.gate.require_resnapshot();
    }

    /// Reads events until `signal` picks one, or `deadline` passes: the wait of the shared
    /// settle engine (`tessera_backend::confirm`), which owns the deadline. Every event is
    /// ingested, so none is lost to the session driver. A response here, or a lost peer,
    /// disconnects.
    pub(super) fn next_signal<R>(
        &mut self,
        deadline: Instant,
        mut signal: impl FnMut(&GnomeEvent) -> Option<R>,
    ) -> Option<R> {
        loop {
            let item = self.link.as_mut()?.receive_before(deadline);
            match item {
                Ok(Inbound::Event(event)) => {
                    let found = if event.epoch() == self.epoch {
                        signal(&event)
                    } else {
                        None
                    };
                    if let Err(err) = self.ingest_event(event) {
                        tessera_backend::trace::log_handshake_refused(
                            crate::adapter::GNOME_WAYLAND_SLUG,
                            &format_args!("GNOME event refused, resnapshot required error={}", err),
                        );
                    }
                    if found.is_some() {
                        return found;
                    }
                }
                Err(GnomeIpcError::Timeout) => return None,
                Err(GnomeIpcError::Fault(IpcFault::Serialization(err))) => {
                    tessera_backend::trace::log_lost_integration(
                        crate::adapter::GNOME_WAYLAND_SLUG,
                        &format_args!("dropping undecodable GNOME IPC frame error={}", err),
                    );
                }
                // An unsolicited response is a protocol violation; any other error ends the peer.
                Ok(Inbound::Response(_)) | Err(_) => {
                    self.disconnect();
                    return None;
                }
            }
        }
    }

    /// Ingests all events the reader thread has queued so far, without waiting for more.
    pub(super) fn pump_link(&mut self) {
        while let Some(link) = self.link.as_mut() {
            let item = link.try_receive();
            match item {
                Some(Ok(Inbound::Event(event))) => {
                    // Every refusal of `ingest_event` already demands a resnapshot (a gap or a
                    // foreign epoch) before it is reported, so the verdict is the gate's; the
                    // error itself only needs to be seen.
                    if let Err(err) = self.ingest_event(event) {
                        tessera_backend::trace::log_handshake_refused(
                            crate::adapter::GNOME_WAYLAND_SLUG,
                            &format_args!("GNOME event refused, resnapshot required error={}", err),
                        );
                    }
                }
                Some(Ok(Inbound::Response(_))) => {
                    // An unsolicited response arriving while no exchange is waiting is a protocol
                    // violation; disconnect so the next dial starts clean.
                    self.disconnect();
                    break;
                }
                Some(Err(GnomeIpcError::Fault(IpcFault::Serialization(err)))) => {
                    tessera_backend::trace::log_lost_integration(
                        crate::adapter::GNOME_WAYLAND_SLUG,
                        &format_args!("dropping undecodable GNOME IPC frame error={}", err),
                    );
                }
                None => break,
                Some(Err(_)) => {
                    // The reader thread met a terminal error (EOF, reset, closed socket), and
                    // everything queued before it was ingested above. The peer is gone, for
                    // instance dropped by the extension's idle deadline: disconnect, so
                    // `is_connected` turns false and the driver redials.
                    self.disconnect();
                    break;
                }
            }
        }
    }

    fn exchange_deadline(&self) -> Instant {
        let command = SystemClock.now() + IPC_COMMAND_DEADLINE;
        self.dial_until.map_or(command, |dial| command.min(dial))
    }

    /// Sends one command and returns its matching response, ingesting events that precede it.
    /// A timeout, event flood, unexpected response, EOF or socket I/O error disconnects: the stream is
    /// out of sync (or the peer is gone), so the next dial starts clean.
    pub(crate) fn exchange(
        &mut self,
        cmd: &GnomeCommand,
        expected: &'static str,
        matches: Matcher<'_>,
    ) -> Result<GnomeResponse, GnomeIpcError> {
        let deadline = self.exchange_deadline();
        let json = cmd
            .to_frame(self.session_token.as_deref())
            .map_err(|e| GnomeIpcError::Fault(IpcFault::Serialization(e.to_string())))?;
        let (resp, interleaved) = {
            let link = self
                .link
                .as_mut()
                .ok_or(GnomeIpcError::Fault(IpcFault::Disconnected))?;
            match exchange_until(link, &json, deadline, expected, matches) {
                Ok(exchange) => exchange,
                Err(
                    err @ (GnomeIpcError::Timeout
                    | GnomeIpcError::InterleavedEventLimit { .. }
                    | GnomeIpcError::UnexpectedResponse { .. }
                    | GnomeIpcError::Fault(IpcFault::Disconnected)
                    | GnomeIpcError::Io(_)),
                ) => {
                    self.disconnect();
                    return Err(err);
                }
                Err(err) => return Err(err),
            }
        };
        self.ingest_all(interleaved)?;
        Ok(resp)
    }

    pub(super) fn ingest_all(&mut self, events: Vec<GnomeEvent>) -> Result<(), GnomeIpcError> {
        for event in events {
            // A sequence gap already demands a resnapshot; the response is still valid.
            match self.ingest_event(event) {
                Ok(()) | Err(GnomeIpcError::Fault(IpcFault::SequenceGap { .. })) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }
}
