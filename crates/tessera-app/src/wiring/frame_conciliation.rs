// SPDX-License-Identifier: GPL-3.0-or-later
//! The session's bookkeeping around the conciliator: the frame plan, the
//! latest observation and the answers still unobserved.

use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

use tessera_core::conciliation::{
    Correction, LayoutConciliator, ObservedWindow, Reconciliation, RetryPolicy, SettleOutcome,
};
use tessera_core::layout::{Placement, WindowId};
use tessera_core::window_limit::LimitIconified;
use tessera_core::{OutputId, WorkspaceId};

/// What the session tells the conciliator and what it keeps of its answers.
///
/// It holds the plan
/// and the observation the conciliator is fed from, so the
/// decisions on them live here. It never touches the backend: the session
/// sends the corrections it returns (`App::reconcile_now`, the single
/// geometry executor).
pub(super) struct FrameConciliation {
    /// The single owner of geometry requests: every frame,
    /// iconify and workspace order Tessera gives is sent, retried and
    /// reported through it.
    pub(super) conciliator: LayoutConciliator,
    /// The conciliator's decision for the latest reconciliation.
    reconciliation: Reconciliation,
    /// The windows as the latest inventory read reported them, before the
    /// session overlays its own pending orders on the core state.
    observed: Vec<ObservedWindow>,
    /// conciliator learns them with the next read, so an answer is never
    /// judged against an observation older than itself.
    unobserved_outcomes: Vec<SettleOutcome>,
    /// The latest layout answer of each output on the active workspace.
    /// Together they are the frame plan the conciliator receives.
    planned: BTreeMap<OutputId, OutputPlan>,
    pub(super) rule_destinations:
        BTreeMap<WindowId, super::workspace::assignments::PendingDestination>,
    /// Windows the window limit ordered iconified and that got no tile
    /// since. The limit orders each one once: the core asks again on every
    /// re-tile while the window is over the limit, and a window the user
    /// restored from the taskbar is not minimized again. A
    /// window leaves the set when a layout places it, or when it is gone.
    window_limit_iconified: LimitIconified,
    /// The workspace and the windows the current plan covers: the windows
    /// the reconciler must place there. It alone tells whether the inventory
    /// brought or took one away since the plan was committed.
    membership: Option<(WorkspaceId, HashSet<WindowId>)>,
    /// A relayout the events of a tick without an inventory asked for. That
    /// tick could not observe the change, and its events are gone, so the
    /// next observed tick pays the debt.
    owed: Option<trace::RelayoutCause>,
    /// Since when the debt waits for the drop of a window the pointer moves.
    waits_since: Option<Instant>,
    /// Windows Tessera itself placed in real OS fullscreen through the
    /// fullscreen facet. Only these are taken out of it when they lose the
    /// zoom slot: a fullscreen the user entered (macOS green button, F11) is
    /// the window manager's and never exited by Tessera.
    pub(super) placed_fullscreen: HashSet<WindowId>,
    /// Debug evidence for suspected feedback loops.
    pub(super) feedback: feedback::FeedbackProbe,
}

/// The latest layout answer of one output.
struct OutputPlan {
    placements: Vec<Placement>,
    /// Key of the custom layout whose script gave the placements; `None` for a built-in layout.
    script: Option<String>,
}

impl Default for FrameConciliation {
    fn default() -> Self {
        Self {
            conciliator: LayoutConciliator::new(RetryPolicy::default()),
            reconciliation: Reconciliation::default(),
            observed: Vec::new(),
            unobserved_outcomes: Vec::new(),
            planned: BTreeMap::new(),
            rule_destinations: BTreeMap::new(),
            window_limit_iconified: LimitIconified::default(),
            membership: None,
            owed: None,
            waits_since: None,
            placed_fullscreen: HashSet::new(),
            feedback: feedback::FeedbackProbe::default(),
        }
    }
}

/// What one reconciliation step decided, for the session to carry out.
pub(super) struct Decision {
    /// The windows whose iconify or workspace order was given up in this
    /// step: their pending intent is dropped and they are placed again.
    pub(super) released: Vec<(
        WindowId,
        tessera_core::WindowIntentKind,
        Option<tessera_core::observed::WindowMove>,
    )>,
    /// The requests to send.
    pub(super) corrections: Vec<Correction>,
}

mod capture;
pub(in crate::wiring) mod feedback;
mod owed;
mod plan;
mod reconcile;
pub(in crate::wiring) mod trace;
