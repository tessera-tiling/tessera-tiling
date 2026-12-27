// SPDX-License-Identifier: GPL-3.0-or-later
//! The service state: the open sessions, the shared wake pipe and the session close.

use super::*;

/// One script session. Both channel ends are kept so either side can close them.
pub(crate) struct Session {
    pub(crate) epoch: u64,
    /// The unique bus name that opened the session: once the name moves, this association is stale.
    pub(crate) peer: String,
    pub(crate) command_tx: Sender<KWinCommand>,
    pub(crate) command_rx: Receiver<KWinCommand>,
    pub(crate) response_tx: Sender<KWinResponse>,
    pub(crate) response_rx: Receiver<KWinResponse>,
}

/// What a command that is settling listens for, and the signals heard for it since it was
/// armed (before the command went out, so none is lost to the race with the answer).
#[derive(Debug)]
pub(crate) struct Watch {
    pub(crate) on: Watched,
    pub(crate) heard: std::collections::VecDeque<Heard>,
}

/// The signals one settling command waits on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Watched {
    /// The frame signals of one window in direct IPC tests.
    #[cfg(feature = "test-doubles")]
    Frame { window_id: u64 },
    /// The observations the script reports for one state command.
    Operation { operation_id: u64 },
}

/// One signal a settling command heard.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Heard {
    #[cfg(feature = "test-doubles")]
    Frame(tessera_core::geometry::Rect),
    State(crate::protocol::Observation),
}

impl Watch {
    pub(crate) fn new(on: Watched) -> Self {
        Self {
            on,
            heard: std::collections::VecDeque::new(),
        }
    }

    /// Keeps `event` when it is a signal this watch listens for; whether it did.
    pub(crate) fn offer(&mut self, event: &KWinEvent) -> bool {
        let heard = match (self.on, event) {
            #[cfg(feature = "test-doubles")]
            (
                Watched::Frame { window_id },
                KWinEvent::WindowFrameChanged {
                    window_id: id,
                    frame,
                    ..
                },
            ) if *id == window_id => frame.and_then(|frame| frame.to_rect()).map(Heard::Frame),
            (
                Watched::Operation { operation_id },
                KWinEvent::OperationObserved {
                    operation_id: id,
                    observed,
                    ..
                },
            ) if *id == operation_id => Some(Heard::State(observed.clone())),
            _ => None,
        };
        heard.map(|heard| self.heard.push_back(heard)).is_some()
    }
}

impl Session {
    pub(crate) fn new(epoch: u64, peer: String) -> Self {
        let (command_tx, command_rx) = bounded(1);
        let (response_tx, response_rx) = bounded(1);
        Self {
            epoch,
            peer,
            command_tx,
            command_rx,
            response_tx,
            response_rx,
        }
    }
}

pub(crate) enum Awaiting {
    Other,
    Frame { window_id: u64, operation_id: u64 },
}

pub(crate) struct State {
    /// Monotonic counter; bumped by every accepted `Hello`.
    pub(crate) epoch: u64,
    pub(crate) session: Option<Arc<Session>>,
    pub(crate) reports_mouse_resize: bool,
    /// What the script announced in its `Hello`, as canonical operations.
    pub(crate) announced: OperationSet,
    /// Classification of the windows of the latest complete snapshot, replaced whole with it.
    pub(crate) metadata: HashMap<WindowId, WindowMetadata>,
    pub(crate) pids: HashMap<WindowId, u32>,
    /// Per-output geometry parsed from the latest complete snapshot.
    pub(crate) output_geometries: HashMap<OutputId, KWinOutputGeometry>,
    /// The pages of the latest complete snapshot, as the script sent them, for `Inspect`; empty
    /// until one is read and again once the session closes.
    pub(crate) latest_pages: Vec<KWinSnapshotPage>,
    /// Sequence check, resnapshot verdict, event backlog and last known frames (snapshot, then
    /// pushed ones: what a move is compared against).
    pub(crate) gate: EventGate<KWinEvent>,
    #[cfg(feature = "test-doubles")]
    pub(crate) wire_sequence: Option<Vec<(u64, u64)>>,
    /// A command was delivered to the script and its response is still outstanding.
    pub(crate) awaiting: Option<Awaiting>,
    pub(crate) last_seen: Option<Instant>,
    /// The signals the command now settling listens for; none between commands.
    pub(crate) watch: Option<Watch>,
    /// Why the last `Hello` was refused, until a `Hello` is accepted.
    pub(crate) last_refused_hello: Option<HelloRefusal>,
    /// `(peer, owner, epoch)` the origin last admitted: the owner pid is resolved over the bus
    /// only when this key changes. Refusals are never stored.
    pub(super) admitted: Option<(String, String, u64)>,
    /// The shortcut that woke the script, while its event can still arrive.
    pub(crate) woken: crate::client::wake::WokenShortcut,
    /// The session bus, once the layout is followed.
    pub(crate) bus: Option<zbus::Connection>,
    /// What the keys type in the layout in use; `None` until KWin has given its keymap.
    pub(crate) layout: Option<Arc<[tessera_backend::facets::LayoutKey]>>,
    /// The layout changed since the app last read the events.
    pub(crate) layout_changed: bool,
    /// The daemon quits: no `Hello` opens a session any more.
    pub(crate) leaving: bool,
    /// A session call was refused since the daemon began to quit.
    pub(crate) dismissed: bool,
}

impl State {
    pub(super) fn new() -> Self {
        Self {
            epoch: 0,
            session: None,
            reports_mouse_resize: false,
            announced: OperationSet::empty(),
            metadata: HashMap::new(),
            pids: HashMap::new(),
            output_geometries: HashMap::new(),
            latest_pages: Vec::new(),
            gate: EventGate::new(),
            #[cfg(feature = "test-doubles")]
            wire_sequence: None,

            awaiting: None,
            last_seen: None,
            watch: None,
            last_refused_hello: None,
            admitted: None,
            woken: Default::default(),
            bus: None,
            layout: None,
            layout_changed: false,
            leaving: false,
            dismissed: false,
        }
    }

    /// Whether `session` is still the active one; a newer `Hello` may have replaced it.
    pub(crate) fn owns(&self, session: &Arc<Session>) -> bool {
        self.session
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, session))
    }
}

pub(super) type PipeFactory = Box<dyn Fn() -> io::Result<(UnixStream, UnixStream)> + Send + Sync>;

/// The stream factory used by the shared wake pipe.
pub(super) fn default_pipe_factory() -> PipeFactory {
    Box::new(UnixStream::pair)
}

/// State shared between the D-Bus service and the synchronous client facade.
pub(crate) struct Shared {
    pub(super) state: Mutex<State>,
    /// Notified whenever a pushed event reaches a settling command's watch, or the session
    /// closes.
    pub(crate) heard: std::sync::Condvar,
    pub(crate) timeouts: Timeouts,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) origin: Arc<dyn PeerOrigin>,
    pub(super) pipe: OnceLock<Option<tessera_backend::WakePipe>>,
    pub(super) pipe_factory: PipeFactory,
    /// Where refusals of a `Hello` are told, for the daemon to log in the user's language.
    pub(super) hello_refusal_sink: OnceLock<HelloRefusalSink>,
}

impl Shared {
    /// The origin verdict, asked of the bus only when `(peer, owner, epoch)` differs from the one
    /// last admitted. Runs before the state lock is held across the bus round trip.
    pub(super) fn authorize(&self, answer: &OwnerAnswer, peer: &str) -> Result<(), KWinIpcError> {
        if let Ok(Some(owner)) = &answer.owner {
            let key = (peer.to_owned(), owner.clone(), answer.observed_epoch);
            if self.state().admitted.as_ref() == Some(&key) {
                return Ok(());
            }
            authorize_owner(answer, peer, self.origin.as_ref())?;
            self.state().admitted = Some(key);
        }
        Ok(())
    }

    /// The shared state with the given origin verifier. The production path uses
    /// [`UnverifiableOrigin`] in the library default, which refuses every peer.
    #[cfg(test)]
    pub(crate) fn with_origin(timeouts: Timeouts, origin: Arc<dyn PeerOrigin>) -> Self {
        Self::with_origin_and_clock(timeouts, origin, Arc::new(SystemClock))
    }

    pub(crate) fn with_origin_and_clock(
        timeouts: Timeouts,
        origin: Arc<dyn PeerOrigin>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self::with_pipe_factory_and_origin_and_clock(
            timeouts,
            default_pipe_factory(),
            origin,
            clock,
        )
    }
    #[cfg(test)]
    pub(crate) fn with_pipe_factory(timeouts: Timeouts, factory: PipeFactory) -> Self {
        Self::with_pipe_factory_and_origin(timeouts, factory, Arc::new(UnverifiableOrigin))
    }

    #[cfg(test)]
    pub(super) fn with_pipe_factory_and_origin(
        timeouts: Timeouts,
        factory: PipeFactory,
        origin: Arc<dyn PeerOrigin>,
    ) -> Self {
        Self::with_pipe_factory_and_origin_and_clock(
            timeouts,
            factory,
            origin,
            Arc::new(SystemClock),
        )
    }

    pub(super) fn with_pipe_factory_and_origin_and_clock(
        timeouts: Timeouts,
        factory: PipeFactory,
        origin: Arc<dyn PeerOrigin>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            state: Mutex::new(State::new()),
            heard: std::sync::Condvar::new(),
            timeouts,
            clock,
            origin,
            pipe: OnceLock::new(),
            pipe_factory: factory,
            hello_refusal_sink: OnceLock::new(),
        }
    }

    /// Installs the sink told of every refused `Hello`; the first sink installed stays.
    pub(crate) fn set_hello_refusal_sink(&self, sink: HelloRefusalSink) {
        let _ = self.hello_refusal_sink.set(sink);
    }

    /// Tells the sink, if any, that `peer`'s `Hello` was refused for `refusal` (the bare cause,
    /// without the wire prefix). The state lock is held: the sink must not call back in.
    pub(super) fn notify_hello_refusal(&self, peer: &str, refusal: HelloRefusal) {
        if let Some(sink) = self.hello_refusal_sink.get() {
            sink(&HelloRefusalNotice {
                peer: peer.to_owned(),
                refusal,
            });
        }
    }

    pub(super) fn wake_pipe(&self) -> Option<&tessera_backend::WakePipe> {
        self.pipe
            .get_or_init(|| {
                match tessera_backend::WakePipe::with_factory(&self.pipe_factory) {
                    Ok(pipe) => Some(pipe),
                    Err(error) => {
                        tessera_backend::trace::log_handshake_refused(crate::adapter::KWIN_WAYLAND_SLUG, &format_args!("failed to create the KWin wake self-pipe; serving will be refused error={}", error));
                        None
                    }
                }
            })
            .as_ref()
    }

    /// Ensures the wake pipe is created; returns a typed error on failure.
    pub(crate) fn ensure_wake_pipe(&self) -> Result<(), crate::error::KWinIpcError> {
        if self.wake_pipe().is_some() {
            Ok(())
        } else {
            Err(crate::error::KWinIpcError::WakePipe(
                "file descriptor exhaustion or pipe creation error".to_owned(),
            ))
        }
    }

    /// Whether this process serves the script endpoint (its wake pipe exists). Unlike
    /// [`Self::wake_fd`] it never creates the pipe, so asking does not make a dialling process
    /// look like the daemon.
    pub(crate) fn serves_endpoint(&self) -> bool {
        matches!(self.pipe.get(), Some(Some(_)))
    }

    pub(crate) fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.wake_pipe().map(tessera_backend::WakePipe::wake_fd)
    }

    pub(crate) fn drain_wake(&self) {
        if let Some(pipe) = self.wake_pipe() {
            pipe.drain();
        }
    }

    /// Signals the wakeup pipe with a single byte, waking the sleeping session loop.
    pub(crate) fn wake(&self) {
        if let Some(pipe) = self.wake_pipe() {
            pipe.wake();
        }
    }

    /// Takes one event of the active session: a settling command that watches for it hears it,
    /// and the app gets every event but an observation. A gap drops the event and gates
    /// mutations until a snapshot is read; the script has nothing to retry either way.
    pub(crate) fn accept_event(&self, state: &mut State, event: KWinEvent) {
        self.wake();
        match state.gate.ingest(event.clone()) {
            Ok(intake) => {
                if state
                    .watch
                    .as_mut()
                    .is_some_and(|watch| watch.offer(&event))
                {
                    self.heard.notify_all();
                }
                if intake == tessera_backend::Intake::Overflowed {
                    tessera_backend::trace::log_lost_integration(
                        crate::adapter::KWIN_WAYLAND_SLUG,
                        &format_args!(
                            "KWin event backlog overflowed: oldest dropped, resnapshot required"
                        ),
                    );
                }
            }
            Err(gap) => {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::KWIN_WAYLAND_SLUG,
                    &format_args!("KWin event sequence gap: resnapshot required error={}", gap),
                );
            }
        }
    }

    /// Locks the state. A poisoned lock means a panic interrupted an exchange, so the
    /// session may hold a stale reply: close it (the script reopens with its next `Hello`)
    /// and clear the poison instead of reusing it.
    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| {
            self.state.clear_poison();
            let mut guard = poisoned.into_inner();
            close_session(&mut guard);
            guard
        })
    }

    /// Poisons the state lock as a panic inside an exchange would.
    #[cfg(test)]
    pub(crate) fn poison_for_test(&self) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut state = self.state.lock().expect("fresh lock");
            state.awaiting = Some(Awaiting::Other);
            panic!("interrupt the exchange");
        }));
    }

    #[cfg(test)]
    pub(crate) fn is_poisoned(&self) -> bool {
        self.state.is_poisoned()
    }

    #[cfg(test)]
    pub(crate) fn state_is_locked(&self) -> bool {
        matches!(
            self.state.try_lock(),
            Err(std::sync::TryLockError::WouldBlock)
        )
    }
}

/// Closes the active session's channels and drops per-session state: nothing the script announced
/// or reported outlives it.
pub(crate) fn close_session(state: &mut State) {
    if let Some(old) = state.session.take() {
        old.command_tx.close();
        old.response_tx.close();
    }
    state.gate.restart(true);
    state.awaiting = None;
    state.watch = None;
    state.reports_mouse_resize = false;
    state.announced = OperationSet::empty();
    state.metadata.clear();
    state.pids.clear();
    state.output_geometries.clear();
    state.latest_pages.clear();
}
