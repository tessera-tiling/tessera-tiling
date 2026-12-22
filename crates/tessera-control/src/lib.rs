// SPDX-License-Identifier: GPL-3.0-or-later
//! The contract between a client of the daemon's control (the `tessera` CLI on the
//! control socket, or an extension's agent server) and the daemon (GLib thread).
//! Nothing here is `Rc`/`RefCell`: only plain data crosses.
//!
//! The outcome vocabulary (`Outcome`, `RejectCode`) is the core's: the backend
//! delivers it classified and this crate only puts it on the wire. The wire
//! shapes live in `view`, a mutation's pre-check and confirmation in
//! `confirm`, and the peer check of a local socket in `peer`.
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![deny(unsafe_code)] // one audited exception: `peer::peer_credentials` off Linux

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Serialize;
use tessera_core::commands::Command;
use tessera_core::conciliation::{
    Divergence, DivergenceKind, Order, OrderView, OrderWait, Reconciliation, SettleOutcome,
    SettleStatus,
};
use tessera_core::geometry::Rect;
use tessera_core::mcp::{Outcome, RejectCode};
use tessera_core::model::{LayoutAddress, OutputId, Session, SlotLayout};
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};

mod confirm;
#[cfg(unix)]
pub mod peer;
mod view;

pub use confirm::{EffectNeed, Expectation, required_operation};
pub use view::{
    FloatingRuleView, Frame, OutputLayoutView, PresetView, REDACTED, RulesView, StateView,
    TitlePatterns, WindowView,
};

/// The wire answer to `get_reconciliation`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReconciliationResponse {
    pub divergences: Vec<ReconciliationDivergence>,
    pub explained: Vec<ReconciliationExplanation>,
    pub pending: Vec<u64>,
    pub orders: Vec<ReconciliationOrder>,
    pub resync_required: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReconciliationDivergence {
    pub window: u64,
    pub kind: ReconciliationDivergenceKind,
    pub attempts: u8,
    pub exhausted: bool,
    pub requested: Option<Frame>,
    pub observed: Option<Frame>,
    pub expected_workspace: Option<u32>,
    pub observed_workspace: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconciliationDivergenceKind {
    FrameMismatch,
    StillMapped,
    WrongWorkspace,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReconciliationExplanation {
    pub window: u64,
    pub status: ReconciliationStatus,
    pub requested: Frame,
    pub effective: Frame,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReconciliationOrder {
    pub window: u64,
    pub order: ReconciliationOrderKind,
    pub frame: Option<Frame>,
    pub workspace: Option<u32>,
    pub generation: u64,
    pub attempts: u8,
    pub wait: ReconciliationWait,
    pub due_in_ms: Option<u64>,
    pub outcome: Option<ReconciliationStatus>,
    pub given_up: bool,
    pub slow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconciliationOrderKind {
    Frame,
    Iconify,
    Workspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconciliationWait {
    Unsent,
    Running,
    Paused,
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconciliationStatus {
    Applied,
    Clamped,
    Rejected,
    Suppressed,
}

/// How long a mutation waits for the backend to show its effect.
pub const CONFIRM_DEADLINE: Duration = Duration::from_millis(2000);

/// One sentence per refusal, for a client that only reads the message: the
/// `code` in the error data is the authoritative reason.
pub fn reject_text(code: RejectCode) -> &'static str {
    match code {
        RejectCode::PolicyDenied => "refused by the policy",
        RejectCode::RateLimited => "the rate limit is spent",
        RejectCode::ResyncRequired => "the session needs a resync",
        RejectCode::InvalidArgument => "the argument was refused",
        RejectCode::UnknownWindow => "no such window",
        RejectCode::UnknownOutput => "no such output",
        RejectCode::NoActiveWindow => "no active window",
        RejectCode::NoTiledWindows => "no tiled windows",
        RejectCode::NoWindowInDirection => "no window in that direction",
        RejectCode::InvalidMainPaneCount => "invalid main pane count",
        RejectCode::EmptyConfiguredLayouts => "no layout is configured",
        RejectCode::InvalidResizeStep => "invalid resize step",
        RejectCode::InvalidScreenIndex => "invalid screen index",
        RejectCode::NoOutputs => "no outputs",
        RejectCode::WorkspaceTopologyUnavailable => "the workspace topology is unavailable",
        RejectCode::InvalidWorkspace => "invalid workspace",
        RejectCode::Layout => "the layout refused the request",
        RejectCode::BackendFailed => "the backend refused or failed the request",
        RejectCode::Unavailable => "the daemon did not answer",
        RejectCode::Busy => "the daemon is busy",
    }
}

/// Maximum number of commands accepted in a single [`AgentRequest::MutateBatch`].
pub const MAX_MUTATE_BATCH: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Read(ReadRequest),
    Local(LocalRequest),
    Agent(AgentRequest),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReadRequest {
    ReadState,
    ReadWindows,
    ReadActiveWindow,
    ReadWorkspaces,
    ReadOutputs,
    ReadCapabilities,
    ReadReconciliation,
    ReadRules,
    ReadConfig,
    ReadPresets,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AgentRequest {
    Mutate {
        tool: &'static str,
        command: Command,
    },
    /// Execute up to [`MAX_MUTATE_BATCH`] core commands atomically with one pre-batch snapshot.
    /// Each command names the tool that grants it.
    MutateBatch(Vec<(&'static str, Command)>),
    /// Activate the discovered custom (JS) layout with this key: it is not a
    /// core `Command`, so the daemon resolves the key against its discovered scripts.
    SelectCustomLayout(String),
    /// Restore the arrangement snapshot captured before the previous MCP mutation.
    RestoreLastArrangement,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LocalRequest {
    /// Reload configuration and active custom layout scripts.
    Reload,
    /// Execute a canonical action id (`cycle-layout`, `focus-cw`, ...).
    RunAction(String),
    /// Read the folder-sync state: folder, label, conflicts, incomplete snapshots.
    ReadSync,
    /// Sync through this folder (an absolute path) and turn sync on.
    SetSyncFolder(String),
    /// Turn sync off; the files in the folder stay.
    DisableSync,
    /// Read the other machines' snapshots and export now.
    SyncNow,
    /// Settle a recorded conflict: take the other machine's value, or keep this one.
    ResolveSyncConflict { key: String, take_remote: bool },
    /// Per output: its class, what is known of its width, and the pending
    /// layout suggestion or why there is none.
    ReadLayoutSuggestions,
    /// Apply the pending layout suggestion of the output with this storage key.
    ApplyLayoutSuggestion(String),
    /// Read the context profiles, the active one and why it is active.
    ReadProfiles,
    /// Set the user's explicit profile choice; `None` returns to automatic selection.
    UseProfile(Option<String>),
    /// Read the licence file again and report the access it gives.
    ReloadAccess,
    /// Save the current windows as the window session `name`; an existing one only with `replace`.
    SaveSession { name: String, replace: bool },
    /// Restore the window session `name`; with `launch`, missing applications are started.
    RestoreSession { name: String, launch: bool },
    /// Read the saved window sessions and whether a restore is running.
    ReadSessions,
    /// Delete the window session `name`; `force` also removes a file that does not read.
    DeleteSession { name: String, force: bool },
    /// Rename the window session `from` to `to`.
    RenameSession { from: String, to: String },
}

/// What one agent action changed in the arrangement: the values before it and the ones it left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArrangementSnapshot {
    /// The layout entries the action changed, each on its workspace and monitor: as they were
    /// before the action and as it left them.
    pub entries: BTreeMap<LayoutAddress, (SlotLayout, SlotLayout)>,
    /// The tiling switch, when the action changed it.
    pub tiling_enabled: Option<bool>,
}

impl ArrangementSnapshot {
    /// What differs between `before` and `after` an action.
    #[must_use]
    pub fn of_change(before: Session, after: &Session) -> Self {
        let entries = after
            .layouts()
            .iter()
            .filter(|(slot, entry)| before.layouts().get(slot) != Some(entry))
            .map(|(slot, entry)| (*slot, entry.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(slot, left)| {
                // A slot the action created showed the shared layout until then.
                let previous = before
                    .layouts()
                    .get(&slot)
                    .cloned()
                    .unwrap_or_else(|| before.effective(slot.output));
                (slot, (previous, left))
            })
            .collect();
        let was_tiling = before.policy.tiling_enabled;
        Self {
            entries,
            tiling_enabled: (was_tiling != after.policy.tiling_enabled).then_some(was_tiling),
        }
    }

    /// Save hidden monitors separately so ordinary restore commands still require
    /// an addressable slot. Both the preview and the commit use this partition.
    pub fn restore_hidden(&self, state: &mut Session) {
        if state.policy.arrangement == tessera_core::ArrangementMode::Shared {
            let undone: Vec<_> = self.undone(state).collect();
            for (slot, entry) in undone {
                if slot.output.is_some() {
                    state.store_layout(slot.workspace, slot.output, entry);
                }
            }
        }
    }

    /// The entries the undo puts in `now`: a value that somebody changed after the action stays.
    pub fn undone(&self, now: &Session) -> impl Iterator<Item = (LayoutAddress, SlotLayout)> {
        self.entries.iter().filter_map(|(slot, (before, left))| {
            Some((*slot, undone(now.layouts().get(slot)?, before, left)))
        })
    }

    /// The commands that undo the visible part of the action in `now`.
    #[must_use]
    pub fn commands(&self, now: &Session) -> Vec<Command> {
        let entries = self
            .undone(now)
            .filter(|(slot, _)| {
                slot.output.is_none()
                    || now.policy.arrangement != tessera_core::ArrangementMode::Shared
            })
            .map(|(slot, entry)| Command::RestoreSlot {
                workspace: slot.workspace,
                output: slot.output,
                entry,
            });
        let tiling = self.tiling_enabled.map(|enabled| {
            if enabled {
                Command::EnableTiling
            } else {
                Command::DisableTiling
            }
        });
        entries.chain(tiling).collect()
    }
}

/// `now` without what an action changed: every value that still is as the action `left` it gets
/// back the one from `before`.
fn undone(now: &SlotLayout, before: &SlotLayout, left: &SlotLayout) -> SlotLayout {
    // One pick sets the layout and the custom choice, so they go back together.
    let picked_since = (now.layout(), now.custom_key()) != (left.layout(), left.custom_key());
    let mut entry = if picked_since { now } else { before }.clone();
    entry.options = now.options;
    let (options, before, set) = (&mut entry.options, before.options, left.options);
    // Each layout has its own ratio: under another layout this is not the action's.
    if now.layout() == left.layout() {
        put_back(
            &mut options.main_pane_ratio,
            before.main_pane_ratio,
            set.main_pane_ratio,
        );
    }
    put_back(
        &mut options.main_pane_count,
        before.main_pane_count,
        set.main_pane_count,
    );
    put_back(&mut options.margins, before.margins, set.margins);
    entry
}

/// Sets `value` back to `before` when it still is as the action `left` it.
fn put_back<T: PartialEq>(value: &mut T, before: T, left: T) {
    if *value == left {
        *value = before;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Response {
    State(StateView),
    Windows(Vec<WindowView>),
    ActiveWindow(Option<WindowView>),
    Rules(RulesView),
    /// Daemon-shaped reads (workspaces, outputs, capabilities, reconciliation,
    /// config): their schema belongs to the daemon, not to this crate.
    Json(serde_json::Value),
    Mutation(Outcome, StateView),
    /// The daemon refused the request, a read or a change, and does not answer it later.
    Refused(Outcome),
    /// The daemon could not answer: shut down, dropped the request, or the
    /// read is not served yet.
    Unavailable,
    /// The job queue to the daemon is full: the request was refused at once,
    /// nothing was queued and nothing was dropped.
    Busy,
}

/// What the daemon's session shows the protocol: the reads it answers and the
/// observations a pending mutation is confirmed against. The daemon implements
/// it; this crate never names a backend or a session type.
pub trait SessionFacts {
    fn state(&self) -> &Session;
    /// The key of the active custom layout, if one owns the arrangement.
    fn custom_layout_key(&self) -> Option<&str>;
    /// Output ids and names as the backend reports them (untrusted text).
    fn output_names(&self) -> Vec<(OutputId, String)>;
    /// Names of the placement operations the backend lacks.
    fn missing_tiling_operations(&self) -> Vec<&'static str>;
    fn available_custom_layouts(&self) -> Vec<String>;
    /// One flag per backend operation, keyed by the operation's wire name.
    fn operation_flags(&self) -> Vec<(&'static str, bool)>;
    /// The latest reconciliation: divergences, explained frames, pending windows.
    fn reconciliation(&self) -> Reconciliation;
    /// The orders the conciliator holds now, read only.
    fn orders_view(&self) -> Vec<OrderView>;
    fn resync_required(&self) -> bool;
    fn floating_is_blacklist(&self) -> bool;
    /// Each floating rule's id with its window-title patterns.
    fn floating_rules(&self) -> Vec<(&str, &[String])>;
    /// The effective preferences, or `None` when they do not decode.
    fn preferences_json(&self) -> Option<serde_json::Value>;
}

/// The answer to a read request. Mutations take the reducer path in the
/// daemon, never a read.
pub fn read_response(facts: &impl SessionFacts, request: &ReadRequest) -> Response {
    let state = facts.state();
    match request {
        ReadRequest::ReadState => Response::State(StateView::new(state)),
        ReadRequest::ReadWindows => Response::Windows(
            state
                .windows
                .values()
                .map(|w| WindowView::in_session(state, w))
                .collect(),
        ),
        ReadRequest::ReadActiveWindow => Response::ActiveWindow(
            state
                .active_window()
                .and_then(|id| state.window(id))
                .map(|w| WindowView::in_session(state, w)),
        ),
        ReadRequest::ReadWorkspaces => Response::Json(serde_json::json!({
            "active": state.workspace.raw(),
            "count": state.workspace_count(),
        })),
        ReadRequest::ReadOutputs => Response::Json(serde_json::Value::Array(
            facts
                .output_names()
                .into_iter()
                .map(|(id, name)| {
                    // The name comes from the monitor or AirPlay receiver: untrusted.
                    let name = sanitize_text(&name, WINDOW_LABEL_MAX_CHARS);
                    serde_json::json!({ "id": id.raw(), "name": name })
                })
                .collect(),
        )),
        // `missing_tiling_operations`, then one boolean per backend operation
        // keyed by its wire name. The three keys earlier clients read
        // (`window_focus_request`, `window_sticky`, `window_workspace_move`)
        // are among them, unchanged; every other operation is new.
        ReadRequest::ReadCapabilities => {
            let mut report = serde_json::Map::new();
            report.insert(
                "missing_tiling_operations".into(),
                facts.missing_tiling_operations().into(),
            );
            report.insert(
                "custom_layouts".into(),
                // A key `select_custom_layout` matches exactly; one that would
                // change under sanitizing is withheld rather than shown altered.
                facts
                    .available_custom_layouts()
                    .into_iter()
                    .filter(|key| sanitize_text(key, WINDOW_LABEL_MAX_CHARS) == *key)
                    .collect::<Vec<_>>()
                    .into(),
            );
            for (operation, offered) in facts.operation_flags() {
                report.insert(operation.into(), offered.into());
            }
            Response::Json(report.into())
        }
        ReadRequest::ReadReconciliation => {
            let reconciliation = facts.reconciliation();
            Response::Json(
                serde_json::to_value(ReconciliationResponse {
                    divergences: reconciliation
                        .divergences
                        .iter()
                        .map(divergence_view)
                        .collect(),
                    explained: reconciliation
                        .explained
                        .iter()
                        .map(explanation_view)
                        .collect(),
                    pending: reconciliation
                        .pending
                        .iter()
                        .map(|window| window.raw())
                        .collect(),
                    orders: facts.orders_view().iter().map(order_view).collect(),
                    resync_required: facts.resync_required(),
                })
                .expect("reconciliation response is serializable"),
            )
        }
        ReadRequest::ReadRules => Response::Rules(RulesView {
            floating_is_blacklist: facts.floating_is_blacklist(),
            floating: facts
                .floating_rules()
                .into_iter()
                .map(|(id, titles)| FloatingRuleView {
                    id: id.to_owned(),
                    window_titles: TitlePatterns::redacting(titles),
                })
                .collect(),
        }),
        ReadRequest::ReadConfig => facts
            .preferences_json()
            .map_or(Response::Unavailable, Response::Json),
        ReadRequest::ReadPresets => {
            let presets: Vec<PresetView> = state
                .presets
                .iter()
                .map(|(name, preset)| PresetView {
                    name: name.to_owned(),
                    layout: preset.layout.key().to_owned(),
                    main_pane_ratio: preset.main_pane_ratio,
                    main_pane_count: preset.main_pane_count,
                })
                .collect();
            Response::Json(serde_json::json!({ "presets": presets }))
        }
    }
}

fn frame_view(rect: Rect) -> Frame {
    Frame {
        x: rect.x(),
        y: rect.y(),
        width: rect.width(),
        height: rect.height(),
    }
}

fn divergence_view(divergence: &Divergence) -> ReconciliationDivergence {
    let (kind, requested, observed, expected_workspace, observed_workspace) = match divergence.kind
    {
        DivergenceKind::FrameMismatch {
            requested,
            observed,
        } => (
            ReconciliationDivergenceKind::FrameMismatch,
            Some(frame_view(requested)),
            Some(frame_view(observed)),
            None,
            None,
        ),
        DivergenceKind::StillMapped => (
            ReconciliationDivergenceKind::StillMapped,
            None,
            None,
            None,
            None,
        ),
        DivergenceKind::WrongWorkspace { expected, observed } => (
            ReconciliationDivergenceKind::WrongWorkspace,
            None,
            None,
            Some(expected.raw()),
            Some(observed.raw()),
        ),
        DivergenceKind::Missing => (
            ReconciliationDivergenceKind::Missing,
            None,
            None,
            None,
            None,
        ),
    };
    ReconciliationDivergence {
        window: divergence.window.raw(),
        kind,
        attempts: divergence.attempts,
        exhausted: divergence.exhausted,
        requested,
        observed,
        expected_workspace,
        observed_workspace,
    }
}

fn status_view(status: SettleStatus) -> ReconciliationStatus {
    match status {
        SettleStatus::Applied => ReconciliationStatus::Applied,
        SettleStatus::Clamped => ReconciliationStatus::Clamped,
        SettleStatus::Rejected => ReconciliationStatus::Rejected,
        SettleStatus::Suppressed => ReconciliationStatus::Suppressed,
    }
}

fn explanation_view(outcome: &SettleOutcome) -> ReconciliationExplanation {
    ReconciliationExplanation {
        window: outcome.window.raw(),
        status: status_view(outcome.status),
        requested: frame_view(outcome.requested),
        effective: frame_view(outcome.effective),
    }
}

fn order_view(view: &OrderView) -> ReconciliationOrder {
    let (order, frame, workspace) = match view.order {
        Order::Frame(frame) => (
            ReconciliationOrderKind::Frame,
            Some(frame_view(frame)),
            None,
        ),
        Order::Iconify => (ReconciliationOrderKind::Iconify, None, None),
        Order::Workspace(workspace) => (
            ReconciliationOrderKind::Workspace,
            None,
            Some(workspace.raw()),
        ),
    };
    let (wait, due_in_ms) = match view.wait {
        OrderWait::Unsent => (ReconciliationWait::Unsent, None),
        OrderWait::Running { due_in } => {
            (ReconciliationWait::Running, Some(due_in.as_millis() as u64))
        }
        OrderWait::Paused { left } => (ReconciliationWait::Paused, Some(left.as_millis() as u64)),
        OrderWait::Over => (ReconciliationWait::Over, None),
    };
    ReconciliationOrder {
        window: view.window.raw(),
        order,
        frame,
        workspace,
        generation: view.generation,
        attempts: view.attempts,
        wait,
        due_in_ms,
        outcome: view.outcome.map(|outcome| status_view(outcome.status)),
        given_up: view.given_up,
        slow: view.slow,
    }
}
