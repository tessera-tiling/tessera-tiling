// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut worker: the thread that answers shortcut queries off the session loop.

use super::*;

/// Port that spawns the background keymap-query worker job.
pub trait ShortcutWorkerSpawner: Send + Sync {
    /// Starts `job` asynchronously; the handle is dropped because completion flows through the
    /// worker's completion slot rather than a join.
    fn spawn(&self, job: Box<dyn FnOnce() + Send>) -> std::io::Result<()>;
}

impl<F> ShortcutWorkerSpawner for F
where
    F: Fn(Box<dyn FnOnce() + Send>) -> std::io::Result<()> + Send + Sync,
{
    fn spawn(&self, job: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
        self(job)
    }
}

/// Production worker spawner that starts an OS thread via [`std::thread::Builder`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ThreadWorkerSpawner;

impl ShortcutWorkerSpawner for ThreadWorkerSpawner {
    fn spawn(&self, job: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
        std::thread::Builder::new().spawn(job).map(drop)
    }
}

pub type PendingShortcutQuery = ShortcutQueryResult<Vec<keyboard::OccupiedBinding>>;

pub type PendingShortcutOutcome = Result<OperationResult<HotkeyRegisterOutcome>, BackendError>;

pub(super) struct WorkerState {
    pub(super) queries: ShortcutQueryState<Vec<keyboard::OccupiedBinding>>,
    pub(super) outcome: Option<PendingShortcutOutcome>,
}

/// The relay's gate, shared by the relay thread and the loop's drain.
///
/// `pending` holds the mutex: while it is set, a bridge byte may still be
/// unread, so the relay waits on `idle` instead of re-announcing
/// level-triggered readiness, and the drain clears it once the loop consumed
/// the wake-up. Holding the mutex also orders an announcement against a
/// drain: readiness the drain already consumed is never announced after it.
pub(super) struct RelayGate {
    pub(super) pending: std::sync::Mutex<bool>,
    pub(super) idle: std::sync::Condvar,
}

pub struct ShortcutWorker {
    pub(super) state: std::sync::Mutex<WorkerState>,
    pub(super) completions: WakePipe,
    /// The socket the event loop watches. The relay turns the epoll's
    /// readiness into a byte on it: a provider can watch a socket — the GTK
    /// one hands the descriptor to `gio::Socket` — but never an epoll
    /// descriptor, whose construction failure aborts the daemon.
    pub(super) bridge: WakePipe,
    pub(super) gate: Arc<RelayGate>,
    pub(super) stop: Arc<std::sync::atomic::AtomicBool>,
    pub(super) relay: Option<std::thread::JoinHandle<()>>,
    /// Stamps every deadline the xfconf query takes.
    pub(super) clock: Arc<dyn Clock>,
    pub(super) inventory: Arc<dyn ShortcutInventory>,
    pub(super) spawner: Arc<dyn ShortcutWorkerSpawner>,
    /// Logs a list that cannot be read once in a session, not at each keymap change.
    unread_list: std::sync::Once,
    /// The relay thread's `/proc` task directory, for the idle-wakeup test.
    #[cfg(test)]
    pub(super) relay_task: Arc<std::sync::OnceLock<std::io::Result<std::path::PathBuf>>>,
    #[cfg(test)]
    relay_parked: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
}

impl ShortcutWorker {
    /// Builds a shortcut worker wired to the X connection's socket and an internal
    /// completion pipe.
    ///
    /// Its [`wake_fd`](Self::wake_fd) exposes a socket readable when either the X
    /// server sends an event/reply or a background worker query finishes: a relay
    /// thread announces the epoll's readiness on that socket, so the session's
    /// driver waits on a single handle without losing completions.
    pub fn new(x_socket: BorrowedFd<'_>, clock: Arc<dyn Clock>) -> std::io::Result<Self> {
        Self::with_ports(
            x_socket,
            clock,
            Arc::new(XfconfQueryInventory),
            Arc::new(ThreadWorkerSpawner),
        )
    }

    /// Builds a shortcut worker with injectable inventory and spawner ports.
    pub fn with_ports(
        x_socket: BorrowedFd<'_>,
        clock: Arc<dyn Clock>,
        inventory: Arc<dyn ShortcutInventory>,
        spawner: Arc<dyn ShortcutWorkerSpawner>,
    ) -> std::io::Result<Self> {
        let completions = WakePipe::new()?;
        let epoll = epoll::create(epoll::CreateFlags::CLOEXEC)?;
        epoll::add(
            &epoll,
            x_socket,
            epoll::EventData::new_u64(1),
            epoll::EventFlags::IN,
        )?;
        epoll::add(
            &epoll,
            completions.wake_fd(),
            epoll::EventData::new_u64(2),
            epoll::EventFlags::IN,
        )?;
        let bridge = WakePipe::new()?;
        let gate = Arc::new(RelayGate {
            pending: std::sync::Mutex::new(false),
            idle: std::sync::Condvar::new(),
        });
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        #[cfg(test)]
        let relay_task = Arc::new(std::sync::OnceLock::new());
        #[cfg(test)]
        let (parked, relay_parked) = std::sync::mpsc::sync_channel(1);
        let relay = std::thread::Builder::new()
            .name("xfwm4-wake-relay".to_owned())
            .spawn({
                let gate = Arc::clone(&gate);
                let stop = Arc::clone(&stop);
                let sender = bridge.sender();
                #[cfg(test)]
                let relay_task = Arc::clone(&relay_task);
                move || {
                    #[cfg(test)]
                    let _ = relay_task.set(std::fs::read_link("/proc/thread-self").map(|task| {
                        std::path::Path::new("/proc/self/task")
                            .join(task.file_name().expect("relay task id"))
                    }));
                    let mut events = [std::mem::MaybeUninit::<epoll::Event>::uninit(); 4];
                    // No timeout: `Drop` sets `stop` and then writes the
                    // completion pipe, which is in the epoll, so the wait
                    // ends even if `stop` was set after the loop's check.
                    let no_wait = rustix::event::Timespec {
                        tv_sec: 0,
                        tv_nsec: 0,
                    };
                    while !stop.load(Ordering::Relaxed) {
                        let ready = match epoll::wait(&epoll, &mut events, None) {
                            Ok((ready, _)) => !ready.is_empty(),
                            Err(error) if error == rustix::io::Errno::INTR => continue,
                            // The wait descriptor is gone with the worker.
                            Err(_) => return,
                        };
                        if !ready {
                            continue;
                        }
                        let mut pending = gate
                            .pending
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        while *pending && !stop.load(Ordering::Relaxed) {
                            #[cfg(test)]
                            let _ = parked.try_send(());
                            pending = gate
                                .idle
                                .wait(pending)
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                        }
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        // Announce only readiness that is current under the
                        // gate: a drain that ran meanwhile consumed it, and
                        // waking for it again would spin the loop.
                        let current = match epoll::wait(&epoll, &mut events, Some(&no_wait)) {
                            Ok((ready, _)) => !ready.is_empty(),
                            Err(_) => false,
                        };
                        if current {
                            sender.wake();
                            *pending = true;
                        }
                    }
                }
            })?;
        Ok(Self {
            state: std::sync::Mutex::new(WorkerState {
                queries: ShortcutQueryState::default(),
                outcome: None,
            }),
            completions,
            bridge,
            gate,
            stop,
            relay: Some(relay),
            clock,
            inventory,
            spawner,
            unread_list: std::sync::Once::new(),
            #[cfg(test)]
            relay_task,
            #[cfg(test)]
            relay_parked: std::sync::Mutex::new(relay_parked),
        })
    }
    /// The worker state; a poisoned lock is read through, not ignored.
    pub(super) fn state(&self) -> std::sync::MutexGuard<'_, WorkerState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn cancel_pending(&self) {
        let mut state = self.state();
        state.queries.cancel();
        state.outcome = None;
    }

    pub fn request_query(&self, bindings: Vec<KeyBinding>) -> Option<ShortcutQueryRequest> {
        let mut state = self.state();
        state.outcome = None;
        state.queries.request(bindings)
    }

    pub fn has_ready_query(&self) -> bool {
        self.state().queries.has_ready()
    }

    pub fn take_ready_query(&self) -> Option<PendingShortcutQuery> {
        let mut pending = self
            .gate
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.completions.drain();
        self.settle(&mut pending);
        drop(pending);
        self.state().queries.take_ready()
    }

    /// Settles the wake once the driver's own X reads have run.
    ///
    /// The relay announces X socket readiness before the read that consumes
    /// it, so the byte it left is stale once the read returns. Clearing it
    /// under the gate is safe: the relay re-checks readiness under the gate,
    /// so an event that arrived after the read is announced again.
    pub fn settle_after_read(&self) {
        let mut pending = self
            .gate
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.settle(&mut pending);
    }

    /// Clears the wake byte and releases the relay.
    ///
    /// `pending` must be reset here: the relay sets it when it writes a byte
    /// and waits on it, and nothing else clears it. Without the reset the relay
    /// would wait for a drain that already happened and never announce again.
    pub(super) fn settle(&self, pending: &mut bool) {
        self.bridge.drain();
        *pending = false;
        self.gate.idle.notify_all();
    }

    pub fn complete(
        &self,
        request: ShortcutQueryRequest,
        occupied: Result<Vec<keyboard::OccupiedBinding>, BackendError>,
    ) -> Option<ShortcutQueryRequest> {
        let (next, ready) = {
            let mut state = self.state();
            let next = state.queries.finish(request, occupied);
            (next, state.queries.has_ready())
        };
        if ready {
            self.wake();
        }
        next
    }

    /// Fails newest request when spawning or running worker fails.
    pub fn abandon_keymap_query(&self, request: ShortcutQueryRequest, reason: BackendError) {
        let ready = {
            let mut state = self.state();
            state.queries.abandon(request, reason);
            state.queries.has_ready()
        };
        if ready {
            self.wake();
        }
    }

    /// Starts inventory work unless one is active; then core parks newest request.
    pub fn start_query(self: &Arc<Self>, bindings: Vec<KeyBinding>) {
        let Some(request) = self.request_query(bindings) else {
            return;
        };
        let worker = Arc::clone(self);
        let spawned = self.spawner.spawn(Box::new({
            let request = request.clone();
            move || worker.run_keymap_queries(request)
        }));
        if let Err(error) = spawned {
            self.abandon_keymap_query(
                request,
                BackendError::fault(
                    tessera_backend::BackendOperation::GlobalHotkeyRegister,
                    tessera_backend::FaultKind::Internal,
                    error.to_string(),
                ),
            );
        }
    }

    /// Runs keymap queries until core has no newer request parked.
    pub fn run_keymap_queries(&self, request: ShortcutQueryRequest) {
        struct Claim<'a> {
            worker: &'a ShortcutWorker,
            request: ShortcutQueryRequest,
            armed: bool,
        }
        impl Drop for Claim<'_> {
            fn drop(&mut self) {
                if self.armed {
                    self.worker.abandon_keymap_query(
                        self.request.clone(),
                        BackendError::fault(
                            tessera_backend::BackendOperation::GlobalHotkeyRegister,
                            tessera_backend::FaultKind::Internal,
                            "keymap query worker panicked",
                        ),
                    );
                }
            }
        }
        let mut claim = Claim {
            worker: self,
            request,
            armed: true,
        };
        loop {
            // Without the list the keys are still taken: the X server refuses each one that
            // another client holds, and that refusal is reported as a collision.
            let occupied = match self.inventory.read_inventory(self.clock.as_ref()) {
                Ok(raw) => keyboard::occupied_from_inventory(&raw),
                Err(error) => {
                    self.unread_list.call_once(|| {
                        tessera_backend::trace::log_lost_integration(
                            crate::adapter::XFWM4_SLUG,
                            &format_args!(
                                "the XFCE shortcuts cannot be read; the X server alone tells which key is in use error={error}"
                            ),
                        );
                    });
                    Vec::new()
                }
            };
            match self.complete(claim.request.clone(), Ok(occupied)) {
                Some(next) => claim.request = next,
                None => {
                    claim.armed = false;
                    return;
                }
            }
        }
    }

    pub fn store_outcome(&self, outcome: PendingShortcutOutcome) {
        self.state().outcome = Some(outcome);
    }

    pub fn take_outcome(&self) -> Option<PendingShortcutOutcome> {
        self.state().outcome.take()
    }

    /// Signals the completion pipe.
    pub(crate) fn wake(&self) {
        self.completions.wake();
    }

    /// Announces pending work on the descriptor the session's caller watches, at once: the
    /// session queued an event that no X traffic and no worker completion will announce.
    pub(crate) fn announce(&self) {
        self.bridge.wake();
    }

    /// The socket exposed to the session driver: readable when either the X
    /// socket or the background shortcut completion pipe is ready, as
    /// announced by the relay.
    pub fn wake_fd(&self) -> BorrowedFd<'_> {
        self.bridge.wake_fd()
    }
}

impl Drop for ShortcutWorker {
    /// Stops the relay while the descriptors it waits on are still open.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Taking the gate closes the window where the relay read the stop
        // flag just before it was set: it can only reach the condvar after
        // this acquisition, and is notified below.
        drop(
            self.gate
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        self.gate.idle.notify_all();
        // A byte on the completion pipe ends the relay's epoll wait, which
        // has no timeout.
        self.completions.wake();
        if let Some(relay) = self.relay.take() {
            let _ = relay.join();
        }
    }
}

#[cfg(test)]
pub(super) mod worker_tests {
    use super::super::*;
    use rustix::event::{PollFd, PollFlags, Timespec};
    use std::io::{Read, Write};
    use std::os::fd::AsFd;
    use std::os::unix::net::UnixStream;
    use tessera_backend::operation::SystemClock;

    struct BoundedWorker(Option<ShortcutWorker>);

    impl std::ops::Deref for BoundedWorker {
        type Target = ShortcutWorker;

        fn deref(&self) -> &ShortcutWorker {
            self.0.as_ref().expect("worker is alive until dropped")
        }
    }

    impl Drop for BoundedWorker {
        fn drop(&mut self) {
            let Some(worker) = self.0.take() else { return };
            let (done, finished) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                drop(worker);
                let _ = done.send(());
            });
            if finished.recv_timeout(Duration::from_secs(5)).is_err() && !std::thread::panicking() {
                panic!("dropping the worker did not stop the relay within 5 s");
            }
        }
    }

    fn worker_over_socket() -> (BoundedWorker, UnixStream, UnixStream) {
        let (x_side, peer) = UnixStream::pair().expect("socket pair");
        let worker =
            ShortcutWorker::new(x_side.as_fd(), Arc::new(SystemClock)).expect("shortcut worker");
        (BoundedWorker(Some(worker)), x_side, peer)
    }

    fn wake_fd_readable(worker: &ShortcutWorker, timeout: Duration) -> bool {
        let fd = worker.wake_fd();
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        let timeout = Timespec::try_from(timeout).expect("poll timeout");
        let ready = rustix::event::poll(&mut fds, Some(&timeout)).expect("poll the wake socket");
        ready > 0 && fds[0].revents().contains(PollFlags::IN)
    }

    fn becomes_ready(worker: &ShortcutWorker) -> bool {
        wake_fd_readable(worker, Duration::from_secs(1))
    }

    const SILENCE_WINDOW: Duration = Duration::from_millis(50);

    fn stays_silent(worker: &ShortcutWorker) -> bool {
        !wake_fd_readable(worker, SILENCE_WINDOW)
    }

    fn wait_for_relay_park(worker: &ShortcutWorker) {
        worker
            .relay_parked
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(1))
            .expect("the relay parked on the pending announcement");
    }

    #[test]
    fn relay_released_by_a_drain_does_not_announce_the_readiness_it_consumed() {
        let (worker, _x_side, mut peer) = worker_over_socket();
        let request = worker.request_query(vec![]).expect("query request");
        worker.complete(request, Ok(vec![]));
        assert!(becomes_ready(&worker));
        wait_for_relay_park(&worker);
        assert!(worker.take_ready_query().is_some(), "the query was ready");

        assert!(
            stays_silent(&worker),
            "the relay announced readiness the drain had already consumed"
        );
        peer.write_all(&[1]).expect("write to x socket");
        assert!(becomes_ready(&worker));
    }

    #[test]
    fn relay_released_by_a_settle_does_not_announce_the_read_it_consumed() {
        let (worker, mut x_side, mut peer) = worker_over_socket();
        peer.write_all(&[1]).expect("write to x socket");
        assert!(becomes_ready(&worker));
        wait_for_relay_park(&worker);
        let mut consumed = [0u8; 1];
        x_side.read_exact(&mut consumed).expect("read the x socket");
        worker.settle_after_read();

        assert!(
            stays_silent(&worker),
            "the relay announced data the read had already consumed"
        );
        peer.write_all(&[1]).expect("write to x socket");
        assert!(becomes_ready(&worker));
    }

    fn relay_status(worker: &ShortcutWorker) -> String {
        let path = worker
            .relay_task
            .wait()
            .as_ref()
            .expect("the relay task path");
        std::fs::read_to_string(path.join("status")).expect("task status")
    }

    fn relay_context_switches(worker: &ShortcutWorker) -> u64 {
        relay_status(worker)
            .lines()
            .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
            .and_then(|count| count.trim().parse().ok())
            .expect("voluntary_ctxt_switches")
    }

    #[test]
    fn an_idle_relay_does_not_wake_on_a_timer() {
        let (worker, _x_side, _peer) = worker_over_socket();
        let sleeping = || {
            relay_status(&worker).lines().any(|line| {
                line.strip_prefix("State:")
                    .is_some_and(|state| state.trim_start().starts_with('S'))
            })
        };
        // Startup switches are not timer wakes: measure only once the relay sleeps and stays put.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut before = relay_context_switches(&worker);
        loop {
            assert!(stays_silent(&worker), "an idle relay announced readiness");
            let now = relay_context_switches(&worker);
            if sleeping() && now == before {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the relay never settled idle"
            );
            before = now;
        }
        // The measured window is a wait on the wake socket, which an idle relay leaves silent.
        assert!(!wake_fd_readable(&worker, Duration::from_millis(200)));
        let woke = relay_context_switches(&worker) - before;
        assert_eq!(woke, 0, "an idle relay woke {woke} times without events");
    }
}
