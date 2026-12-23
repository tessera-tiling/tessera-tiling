// SPDX-License-Identifier: Elastic-2.0
//! Session-change followers: the registry of live subscribers and the stream each
//! one reads.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::access::Access;
use tessera_config::AppConfig;
use tessera_core::mcp::ConnId;
use tessera_i18n::Localizer;
use tessera_mcp::ipc::IpcError;
use tessera_mcp::policy::Policy;
use tessera_mcp::server::{AUDIT_TARGET, Activity};
use tessera_settings::McpMode;
use tessera_ui::preferences::McpListenerState;
use tokio::sync::Notify;

use tessera_app::{AppError, message_ids};

use super::{McpHost, McpHostError, policy_from_config};

/// One admitted connection, as the listener ranks it for eviction.
struct Live {
    id: u64,
    pid: u32,
    activity: Activity,
    evict: Arc<Notify>,
}

/// The admitted connections, shared between the accept loop (admits, evicts)
/// and the connection tasks (remove themselves when they end).
#[derive(Clone, Default)]
pub(super) struct Registry(Arc<std::sync::Mutex<(u64, Vec<Live>)>>);

impl Registry {
    pub(super) fn admit(&self, pid: u32, activity: Activity) -> (u64, Arc<Notify>) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.0 += 1;
        let id = state.0;
        let evict = Arc::new(Notify::new());
        state.1.push(Live {
            id,
            pid,
            activity,
            evict: Arc::clone(&evict),
        });
        (id, evict)
    }

    pub(super) fn remove(&self, id: u64) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.1.retain(|live| live.id != id);
    }

    /// The connection that has gone longest without a request, and how long
    /// at `now` (the injected clock, the same one that stamps activity).
    pub(super) fn idlest(&self, now: tokio::time::Instant) -> Option<(ConnId, Duration)> {
        let state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state
            .1
            .iter()
            .min_by_key(|live| live.activity.last())
            .map(|live| {
                (
                    ConnId(live.id),
                    now.saturating_duration_since(live.activity.last()),
                )
            })
    }

    /// Signals the connection to yield and forgets it, so a second newcomer
    /// picks another one.
    pub(super) fn evict(&self, id: ConnId, idle: Duration) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(index) = state.1.iter().position(|live| live.id == id.0) else {
            return;
        };
        let live = state.1.remove(index);
        tracing::info!(
            target: AUDIT_TARGET, pid = live.pid, idle_ms = idle.as_millis() as u64, outcome = "evicted"
        );
        live.evict.notify_one();
    }
}

/// At most one agent-count notice per this long.
pub const AGENT_NOTICE_INTERVAL: Duration = Duration::from_secs(5);

/// What the last tick acted on, so an unchanged tick does nothing (a failed
/// start is not retried until the configuration or the profile changes, or the
/// user asks with [`McpFollower::retry`]).
///
/// The raw configuration values, not the [`Policy`] built from them: building
/// one warns about unknown allow-list names, and that is owed once per change.
struct Applied {
    enabled: bool,
    access: Access,
    mode: McpMode,
    allowed: Vec<String>,
}

/// Follows the configuration tick by tick: starts, re-policies or stops the
/// listener only when what is asked changed, and reports what it observes.
#[derive(Default)]
pub struct McpFollower {
    host: Option<McpHost>,
    applied: Option<Applied>,
    state: McpListenerState,
    /// Why the last start failed; `None` unless the state is `Failed`.
    failure: Option<AppError>,
    announced: usize,
    last_notice: Option<Instant>,
}

impl McpFollower {
    /// What the listener is observed to do (not what the configuration asks).
    pub fn state(&self) -> McpListenerState {
        self.state
    }

    /// Why the listener is `Failed`; `None` in every other state.
    pub fn failure(&self) -> Option<&AppError> {
        self.failure.as_ref()
    }

    /// Lets the next tick try a failed start again; nothing to do in any other state.
    pub fn retry(&mut self) {
        if self.state == McpListenerState::Failed {
            self.applied = None;
        }
    }

    /// The listener, while one runs.
    pub fn host(&self) -> Option<&McpHost> {
        self.host.as_ref()
    }

    /// Takes the running listener out, so it can be stopped in order; the next
    /// tick acts as if nothing had been applied.
    pub fn take_host(&mut self) -> Option<McpHost> {
        self.applied = None;
        self.announced = 0;
        self.host.take()
    }

    /// One tick. `start` runs only when a listener must come into being: MCP is
    /// enabled and `access` (the session's access to MCP) is available. The
    /// error, if any, is the one notice this change of configuration earns.
    pub fn follow(
        &mut self,
        config: &AppConfig,
        access: Access,
        localizer: &Localizer,
        start: impl FnOnce(Policy) -> Result<McpHost, McpHostError>,
    ) -> Option<AppError> {
        let enabled = config.mcp_enabled();
        let requested = enabled && access == Access::Available;
        let (mode, allowed) = (config.mcp_mode(), config.mcp_allowed_tools());
        let unchanged = self.applied.as_ref().is_some_and(|applied| {
            applied.enabled == enabled
                && applied.access == access
                && applied.mode == mode
                && applied.allowed == allowed
        });
        if unchanged {
            return None;
        }
        self.applied = Some(Applied {
            enabled,
            access,
            mode,
            allowed,
        });
        self.failure = None;
        if !requested {
            self.host = None;
            self.announced = 0;
            self.state = match (enabled, access) {
                (false, _) | (true, Access::Available) => McpListenerState::Stopped,
                (true, Access::Locked) => McpListenerState::Locked,
                (true, Access::Unsupported) => McpListenerState::Unsupported,
            };
            return None;
        }
        let policy = policy_from_config(config, localizer);
        if let Some(host) = &self.host {
            host.update_policy(policy);
            return None;
        }
        match start(policy) {
            Ok(host) => {
                self.host = Some(host);
                self.state = McpListenerState::Running;
                None
            }
            Err(error) => {
                self.state = McpListenerState::Failed;
                let id = match error {
                    McpHostError::Ipc(IpcError::UnsafeDirectory(_)) => {
                        message_ids::MCP_SOCKET_UNSAFE
                    }
                    _ => message_ids::MCP_LISTEN_FAILED,
                };
                self.failure = Some(AppError::with_detail(id, error.to_string()));
                self.failure.clone()
            }
        }
    }

    /// The agent count to announce now: it changed since the last notice and
    /// the last notice is at least [`AGENT_NOTICE_INTERVAL`] old.
    pub fn agent_notice(&mut self, now: Instant) -> Option<usize> {
        let count = self.host.as_ref()?.agents();
        let recent = self
            .last_notice
            .is_some_and(|last| now.duration_since(last) < AGENT_NOTICE_INTERVAL);
        if count == self.announced || recent {
            return None;
        }
        self.announced = count;
        self.last_notice = Some(now);
        Some(count)
    }
}
