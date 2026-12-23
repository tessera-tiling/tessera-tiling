// SPDX-License-Identifier: Elastic-2.0
//! The MCP listener thread: one socket, a few connections, one shared bridge.
//!
//! It owns a current-thread tokio runtime on its own thread, so it never runs
//! on (or blocks) the GLib loop. Every accepted peer is checked with
//! `verify_peer` before a server is built for it. Dropping the host stops the
//! thread and removes the socket.

use std::os::unix::net::UnixListener as StdListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use tessera_config::AppConfig;
use tessera_control::peer::{PeerError, verify_peer};
use tessera_core::mcp::{Admit, IDLE_EVICTION_FLOOR, Mode, RateLimits, TokenBucket, admit};
use tessera_i18n::Localizer;
use tessera_mcp::ipc::{self, IpcError};
use tessera_mcp::policy::{Policy, SharedLimiter, SharedPolicy, tick};
use tessera_mcp::port::{ControlPort, SessionChangeTopic};
use tessera_mcp::server::{AUDIT_TARGET, Clock, TesseraServer, Timeouts, serve};
use tessera_settings::McpMode;
use tokio::net::UnixListener;
use tokio::sync::{Semaphore, broadcast, oneshot};
use tokio::task::JoinSet;

use tessera_app::AppError;
use tessera_app::control::{ControlJob, PendingOps};
use tessera_app::platform::LoopWaker;
use tessera_app::wiring::App;

use super::McpBridge;
mod follower;
use follower::Registry;
pub use follower::{AGENT_NOTICE_INTERVAL, McpFollower};

/// Agents that may be connected at once.
pub const MAX_CONNECTIONS: usize = 4;

/// Listener-wide queue capacity: the listener-wide ceiling's whole burst (reads
/// and mutations, `RateLimits::global_factor` connections' worth), so the rate
/// limiter refuses before the queue fills. A full queue answers `busy`
/// immediately; per-tick draining uses the same bound.
pub const QUEUE_CAPACITY: usize = RateLimits::STANDARD.queue_capacity();

/// How long a listener stopped for lost Pro access keeps its connections open
/// to write the answers it owes.
pub const STOP_GRACE: Duration = Duration::from_millis(250);

/// The credential check run on every accepted connection; production uses
/// `verify_peer`, tests substitute a counter or a refusing fake.
pub type PeerCheck =
    Arc<dyn Fn(&std::os::unix::net::UnixStream) -> Result<u32, PeerError> + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum McpHostError {
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The loop has no wake channel, so the listener cannot start.
    #[error(transparent)]
    Wake(#[from] tessera_app::runtime::wakeup::WakeUnavailable),
}

const LOG_MCP_ALLOWED_TOOL_UNKNOWN: &str = "log-warning-mcp-allowed-tool-unknown";

/// The policy the configuration asks for: the mode, narrowed by the allow-list.
pub fn policy_from_config(config: &AppConfig, localizer: &Localizer) -> Policy {
    let allowed = config.mcp_allowed_tools();
    let policy = Policy {
        mode: match config.mcp_mode() {
            McpMode::ReadOnly => Mode::ReadOnly,
            McpMode::Control => Mode::Control,
        },
        allow: (!allowed.is_empty()).then(|| allowed.into_iter().collect()),
    };
    for unknown in policy.unknown_names() {
        tracing::warn!(
            tool = unknown,
            "{}",
            localizer.text(LOG_MCP_ALLOWED_TOOL_UNKNOWN)
        );
    }
    policy
}

/// The policy the listener must run with, or `None` when it must not exist:
/// `mcp-enabled` is off (the default). The module exists on Unix only.
pub fn wanted_policy(config: &AppConfig, localizer: &Localizer) -> Option<Policy> {
    config
        .mcp_enabled()
        .then(|| policy_from_config(config, localizer))
}

/// The running listener.
pub struct McpHost {
    log: tessera_mcp::agent_log::AgentLog,
    /// Carries how long the connections may finish writing before they are cut.
    stop: Option<oneshot::Sender<Duration>>,
    thread: Option<JoinHandle<()>>,
    policy: SharedPolicy,
    requests: Receiver<ControlJob>,
    socket: PathBuf,
    /// One permit per connected agent: the host reads the count from it.
    slots: Arc<Semaphore>,
    /// Signalled each time an agent connects or leaves, for [`McpHost::wait_agents`].
    changed: Arc<AgentsChanged>,
    events: broadcast::Sender<SessionChangeTopic>,
}

/// What the accept loop shares with the host about the connected agents: one permit per agent and
/// the signal raised when that count changes.
#[derive(Clone)]
struct Agents {
    log: tessera_mcp::agent_log::AgentLog,
    slots: Arc<Semaphore>,
    changed: Arc<AgentsChanged>,
}

/// A lock and a condvar notified when the number of connected agents changes.
#[derive(Default)]
struct AgentsChanged {
    lock: std::sync::Mutex<()>,
    changed: std::sync::Condvar,
}

impl AgentsChanged {
    fn notify(&self) {
        // Taking the lock orders the notification after a waiter's predicate check.
        drop(self.lock.lock().unwrap_or_else(|e| e.into_inner()));
        self.changed.notify_all();
    }
}

/// Dropped after the permit of a connection: tells the waiters the slot is free.
struct Released(Arc<AgentsChanged>);

impl Drop for Released {
    fn drop(&mut self) {
        self.0.notify();
    }
}

impl McpHost {
    /// Binds the user-only socket under `runtime_dir` and starts serving.
    pub fn start(
        runtime_dir: Option<&Path>,
        policy: Policy,
        waker: LoopWaker,
    ) -> Result<Self, McpHostError> {
        Self::start_with(
            runtime_dir,
            policy,
            waker,
            Arc::new(verify_peer),
            LoopOptions::default(),
        )
    }

    /// `start` with explicit peer-credential check and loop options (for tests).
    pub fn start_with(
        runtime_dir: Option<&Path>,
        policy: Policy,
        waker: LoopWaker,
        check: PeerCheck,
        opts: LoopOptions,
    ) -> Result<Self, McpHostError> {
        Self::start_logged(runtime_dir, policy, waker, check, opts, Default::default())
    }
    pub(super) fn start_logged(
        runtime_dir: Option<&Path>,
        policy: Policy,
        waker: LoopWaker,
        check: PeerCheck,
        opts: LoopOptions,
        log: tessera_mcp::agent_log::AgentLog,
    ) -> Result<Self, McpHostError> {
        let socket = ipc::socket_path(runtime_dir)?;
        let listener = ipc::bind(&socket)?;
        listener.set_nonblocking(true)?;
        let (queue, requests) = sync_channel(QUEUE_CAPACITY);
        let bridge = Arc::new(McpBridge::new(queue, waker));
        let events = bridge.events_sender();
        let port: Arc<dyn ControlPort> = bridge;
        let policy = SharedPolicy::new(policy);
        let (stop, stopped) = oneshot::channel();
        let shared = policy.clone();
        let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        let changed = Arc::new(AgentsChanged::default());
        let announcing = Agents {
            log: log.clone(),
            slots: Arc::clone(&slots),
            changed: Arc::clone(&changed),
        };
        let thread = std::thread::Builder::new()
            .name("tessera-mcp".into())
            .spawn(move || run(listener, port, shared, stopped, check, announcing, opts))?;
        Ok(Self {
            log,
            stop: Some(stop),
            thread: Some(thread),
            policy,
            requests,
            socket,
            slots,
            changed,
            events,
        })
    }

    pub fn activity(&self) -> tessera_core::mcp::activity::AgentActivity {
        self.log.snapshot()
    }
    /// Returns the broadcast sender used to publish session change topics.
    pub fn events(&self) -> &broadcast::Sender<SessionChangeTopic> {
        &self.events
    }

    /// Publishes a session change topic to any subscribed MCP connections.
    pub fn notify_change(&self, topic: SessionChangeTopic) {
        let _ = self.events.send(topic);
    }

    /// How many agents are connected now.
    pub fn agents(&self) -> usize {
        MAX_CONNECTIONS - self.slots.available_permits()
    }

    /// Blocks until exactly `agents` are connected or `timeout` passed; whether they are.
    pub fn wait_agents(&self, agents: usize, timeout: Duration) -> bool {
        let guard = self.changed.lock.lock().unwrap_or_else(|e| e.into_inner());
        let (_guard, wait) = self
            .changed
            .changed
            .wait_timeout_while(guard, timeout, |()| self.agents() != agents)
            .unwrap_or_else(|e| e.into_inner());
        !wait.timed_out()
    }

    /// Applies a reloaded policy to every live and future connection.
    pub fn update_policy(&self, policy: Policy) {
        self.policy.set(policy);
    }

    /// The jobs the connections queued for the GLib tick.
    pub fn requests(&self) -> &Receiver<ControlJob> {
        &self.requests
    }

    /// The policy as it stands now: a queued job is checked against it.
    pub fn policy(&self) -> Policy {
        self.policy.get()
    }

    /// Stops accepting at once, lets the connections write what they were
    /// answered for at most `grace`, then stops and removes the socket.
    pub fn shutdown_graceful(mut self, grace: Duration) {
        self.stop(grace);
    }

    fn stop(&mut self, grace: Duration) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(grace);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for McpHost {
    fn drop(&mut self) {
        self.stop(Duration::ZERO);
        let _ = std::fs::remove_file(&self.socket);
    }
}

/// Stops a listener whose Pro access ended: every pending mutation and every
/// queued call is answered with `error`, the licence's own refusal (the queued
/// ones without running), then the listener stops after giving the connections
/// [`STOP_GRACE`] to write those answers.
pub fn stop_on_loss(host: McpHost, pending: &mut PendingOps, session: &App, error: &AppError) {
    pending.refuse_all(session, host.requests().try_iter(), error);
    host.shutdown_graceful(STOP_GRACE);
}

/// What one tick may take from a queue of MCP jobs: [`QUEUE_CAPACITY`] of them,
/// so a queue that refills while the session works cannot hold this thread.
/// Nothing beyond the bound is dropped; it waits for the next tick.
pub fn tick_jobs(requests: &Receiver<ControlJob>) -> Vec<ControlJob> {
    requests.try_iter().take(QUEUE_CAPACITY).collect()
}

/// Options injected by tests (timeouts, clock, eviction idle floor).
#[derive(Clone, Copy)]
pub struct LoopOptions {
    pub timeouts: Timeouts,
    pub clock: Clock,
    pub evict_floor: Duration,
}

impl Default for LoopOptions {
    fn default() -> Self {
        Self {
            timeouts: Timeouts::default(),
            clock: tokio::time::Instant::now,
            evict_floor: IDLE_EVICTION_FLOOR,
        }
    }
}

fn run(
    listener: StdListener,
    port: Arc<dyn ControlPort>,
    policy: SharedPolicy,
    stopped: oneshot::Receiver<Duration>,
    check: PeerCheck,
    agents: Agents,
    opts: LoopOptions,
) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(target: AUDIT_TARGET, %error, outcome = "runtime_failed");
            return;
        }
    };
    runtime.block_on(accept_loop(
        listener, port, policy, stopped, check, agents, opts,
    ));
}

async fn accept_loop(
    listener: StdListener,
    port: Arc<dyn ControlPort>,
    policy: SharedPolicy,
    mut stopped: oneshot::Receiver<Duration>,
    check: PeerCheck,
    agents: Agents,
    opts: LoopOptions,
) {
    let Agents {
        slots,
        changed,
        log,
    } = agents;
    let timeouts = opts.timeouts;
    let clock = opts.clock;
    let listener = match UnixListener::from_std(listener) {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!(target: AUDIT_TARGET, %error, outcome = "listener_failed");
            return;
        }
    };
    let origin = clock();
    let limiter = SharedLimiter::new(TokenBucket::global(
        RateLimits::STANDARD,
        tick(origin, origin),
    ));
    let registry = Registry::default();
    let mut connections = JoinSet::new();
    let grace = loop {
        let stream = tokio::select! {
            grace = &mut stopped => break grace.unwrap_or_default(),
            Some(_) = connections.join_next(), if !connections.is_empty() => continue,
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                Err(error) => {
                    // EMFILE/ENFILE would otherwise spin this thread at 100% CPU.
                    const ACCEPT_RETRY_PAUSE: Duration = Duration::from_millis(100);
                    tracing::warn!(target: AUDIT_TARGET, %error, outcome = "accept_failed");
                    tokio::time::sleep(ACCEPT_RETRY_PAUSE).await;
                    continue;
                }
            },
        };
        let stream = match stream.into_std() {
            Ok(stream) => stream,
            Err(error) => {
                tracing::warn!(target: AUDIT_TARGET, %error, outcome = "stream_failed");
                continue;
            }
        };
        // Checked before a slot is taken: a foreign peer must never evict anyone.
        let pid = match check(&stream) {
            Ok(pid) => pid,
            Err(error) => {
                tracing::warn!(target: AUDIT_TARGET, %error, outcome = "peer_refused");
                continue;
            }
        };
        // Full: the pure `admit` decides between a free slot, the most idle
        // connection yielding to the newcomer, and refusing the newcomer.
        let idlest = registry.idlest(clock());
        let permit = match admit(slots.available_permits(), idlest, opts.evict_floor) {
            Admit::Take => match Arc::clone(&slots).try_acquire_owned() {
                Ok(permit) => permit,
                Err(_) => continue,
            },
            Admit::Evict(id) => {
                registry.evict(id, idlest.map_or(Duration::ZERO, |(_, idle)| idle));
                match Arc::clone(&slots).acquire_owned().await {
                    Ok(permit) => permit,
                    Err(_) => continue,
                }
            }
            Admit::Refuse => {
                tracing::warn!(target: AUDIT_TARGET, pid, outcome = "refused_busy");
                continue;
            }
        };
        changed.notify();
        let stream = match tokio::net::UnixStream::from_std(stream) {
            Ok(stream) => stream,
            Err(error) => {
                tracing::warn!(target: AUDIT_TARGET, %error, outcome = "stream_failed");
                continue;
            }
        };
        let (read, write) = stream.into_split();
        let server = TesseraServer::new(Arc::clone(&port), policy.get())
            .with_log(&log)
            .with_shared_policy(policy.clone())
            .with_shared_limiter(limiter.clone())
            .with_clock(clock)
            .with_origin(origin)
            .with_peer_pid(Some(pid));
        let (id, evicted) = registry.admit(pid, server.activity());
        tracing::info!(target: AUDIT_TARGET, pid, outcome = "connected");
        let registry = registry.clone();
        let released = Released(Arc::clone(&changed));
        connections.spawn(async move {
            // Declared before the permit, so it drops after it: the slot is free when it fires.
            let _released = released;
            let _permit = permit;
            tokio::select! {
                () = evicted.notified() => {}
                served = serve(server, read, write, timeouts) => match served {
                    Ok(()) => tracing::info!(target: AUDIT_TARGET, pid, outcome = "disconnected"),
                    Err(error) => {
                        tracing::warn!(target: AUDIT_TARGET, %error, pid, outcome = "connection_failed");
                    }
                },
            }
            registry.remove(id);
        });
    };
    drop(listener);
    let finished = async { while connections.join_next().await.is_some() {} };
    let _ = tokio::time::timeout(grace, finished).await;
}
