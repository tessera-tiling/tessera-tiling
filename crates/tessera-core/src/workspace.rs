// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol-neutral workspace references.
//!
//! A [`WorkspaceRef`] pairs an opaque [`WorkspaceId`] with the scope that id
//! is meaningful in. The scope is not decoration: global workspaces, per
//! output workspaces, per display workspaces, visible-only sets, and
//! integration-managed spaces are different kinds of space, so they are
//! distinct variants rather than one flattened list of ids.
//!
//! The id itself stays opaque. It is stable only inside a
//! [`crate::handle::SessionEpoch`]: a change in workspace count or order
//! produces a new snapshot instead of silently renumbering existing ids.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

use crate::model::{DisplayId, OutputId, WorkspaceId};

/// Workspace ids for the keys (desktop GUID, index) an adapter reports as facts.
///
/// The core owns the ids: a key keeps the id it first got, an id is never given to another
/// key, and a forgotten key that comes back gets a fresh id. An adapter never builds a
/// [`WorkspaceId`] itself.
///
/// Pattern: none beyond a keyed registry (the table is data; one owner of the counter).
#[derive(Clone, Debug)]
pub struct WorkspaceRegistry<K> {
    ids: HashMap<K, WorkspaceId>,
    next: u32,
}

impl<K: Eq + Hash> WorkspaceRegistry<K> {
    /// An empty registry whose first id is `first`.
    #[must_use]
    pub fn starting_at(first: WorkspaceId) -> Self {
        Self {
            ids: HashMap::new(),
            next: first.raw(),
        }
    }

    /// The id of `key`, allocated on first sight.
    pub fn id_for(&mut self, key: K) -> WorkspaceId {
        let next = &mut self.next;
        *self.ids.entry(key).or_insert_with(|| {
            let id = WorkspaceId::new(*next);
            *next = next.saturating_add(1);
            id
        })
    }

    /// Forgets the keys `keep` rejects.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, WorkspaceId) -> bool) {
        self.ids.retain(|key, id| keep(key, *id));
    }

    /// The ids still held, ascending.
    #[must_use]
    pub fn live(&self) -> Vec<WorkspaceId> {
        let mut live: Vec<WorkspaceId> = self.ids.values().copied().collect();
        live.sort_unstable();
        live
    }
}

/// Keeps one name for every workspace without assigning presentation text.
/// An empty string marks an unnamed workspace for the application to label.
pub fn pad_workspace_names(mut names: Vec<String>, count: u32) -> Vec<String> {
    let count = count as usize;
    if names.len() < count {
        names.resize(count, String::new());
    }
    names
}

/// Guarantees an inventory of at least one workspace.
pub const fn workspace_count_or_one(count: u32) -> u32 {
    if count == 0 { 1 } else { count }
}

/// Uses the first workspace when the backend does not report an active one.
pub const fn active_workspace_or_first(active: Option<u32>) -> WorkspaceId {
    match active {
        Some(index) => WorkspaceId::new(index),
        None => WorkspaceId::new(0),
    }
}

/// The workspace target for a sticky change; `None` means every workspace.
pub const fn sticky_workspace_target(sticky: bool, active: WorkspaceId) -> Option<WorkspaceId> {
    if sticky { None } else { Some(active) }
}

/// The scope in which a workspace id is meaningful.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum WorkspaceScope {
    /// One workspace set shared by every output.
    ///
    /// XFCE workspaces behave this way today: switching to another workspace
    /// switches all outputs at once.
    Global,
    /// One workspace set per physical output.
    PerOutput(OutputId),
    /// One workspace set per display context.
    PerDisplay(DisplayId),
    /// Only the workspaces currently visible may be tiled.
    VisibleOnly,
    /// The spaces are managed by an integration and are not ours to tile.
    IntegrationManaged,
    /// No safe inventory is available, so tiling in this scope is not allowed.
    Unavailable,
}

/// A workspace id together with the scope it belongs to.
///
/// The id is opaque and stable only within a
/// [`crate::handle::SessionEpoch`]. A change in workspace count or order
/// yields a new snapshot; ids are never silently renumbered. An adapter that
/// cannot prove a safe inventory for the current scope publishes
/// [`WorkspaceScope::Unavailable`] instead of inventing a workspace.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct WorkspaceRef {
    id: WorkspaceId,
    scope: WorkspaceScope,
}

impl WorkspaceRef {
    /// Creates a reference for `id` inside `scope`.
    pub const fn new(id: WorkspaceId, scope: WorkspaceScope) -> Self {
        Self { id, scope }
    }

    /// Creates a reference to the single global workspace set.
    pub const fn global(id: WorkspaceId) -> Self {
        Self::new(id, WorkspaceScope::Global)
    }

    /// Creates a reference for the scope that cannot be tiled safely.
    pub const fn unavailable() -> Self {
        Self::new(WorkspaceId::new(0), WorkspaceScope::Unavailable)
    }

    /// Returns the referenced workspace id.
    pub const fn id(&self) -> WorkspaceId {
        self.id
    }

    /// Returns the scope the referenced workspace belongs to.
    pub const fn scope(&self) -> WorkspaceScope {
        self.scope
    }
}

impl From<WorkspaceId> for WorkspaceRef {
    /// Treats a bare workspace id as a global workspace reference.
    fn from(id: WorkspaceId) -> Self {
        Self::global(id)
    }
}

/// How many times a failed return is tried before it is dropped.
///
/// Fewer than the poll loop's failure limit, so a return that keeps failing
/// cannot end the controller on its own: its own retries stop before the
/// streak does.
pub const RETURN_ATTEMPTS: u8 = 3;

/// A scheduled return to the source workspace of a throw.
///
/// The user is brought back to the space the window came from after a delay.
/// The return is cancelled when the user leaves the destination space on
/// their own: they chose another space, so the throw does not drag them back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PendingReturn {
    workspace: WorkspaceId,
    waiting_on: WorkspaceId,
    deadline: Instant,
    attempts: u8,
}

impl PendingReturn {
    /// A return to `workspace`, due at `deadline`, while the user waits on `waiting_on`.
    pub const fn new(workspace: WorkspaceId, waiting_on: WorkspaceId, deadline: Instant) -> Self {
        Self {
            workspace,
            waiting_on,
            deadline,
            attempts: 0,
        }
    }

    /// When the return becomes due.
    pub const fn deadline(&self) -> Instant {
        self.deadline
    }
}

/// What the adapter learned about the return since the last step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReturnInput {
    /// The adapter's clock.
    pub now: Instant,
    /// The workspace the user is on.
    pub active: WorkspaceId,
    /// The answer to the last [`ReturnEffect::Activate`], if one was asked.
    pub outcome: Option<ReturnOutcome>,
}

/// The answer of the backend to a workspace activation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReturnOutcome {
    /// The backend applied the change.
    Activated,
    /// The backend answered and did not apply the change.
    Refused,
    /// The backend failed to answer.
    Failed,
}

/// What the adapter does for a return step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReturnEffect {
    /// Activate this workspace, then step again with the outcome.
    Activate(WorkspaceId),
    /// Report the refusal to the user. The return is dropped.
    Report,
    /// Surface the failure to the tick. The return may be tried again.
    Fail,
}

/// Advances a pending return. Returns the pending return that remains, if any,
/// and the effect to carry out.
///
/// Without an outcome, a due return asks for the activation and stays pending.
/// A refusal is the backend's answer: it is reported once and dropped. A
/// failure is tried again, up to [`RETURN_ATTEMPTS`] times.
pub fn step(
    pending: PendingReturn,
    input: ReturnInput,
) -> (Option<PendingReturn>, Option<ReturnEffect>) {
    if input.now < pending.deadline {
        return (Some(pending), None);
    }
    if input.active != pending.waiting_on {
        return (None, None);
    }
    match input.outcome {
        None => (
            Some(pending),
            Some(ReturnEffect::Activate(pending.workspace)),
        ),
        Some(ReturnOutcome::Activated) => (None, None),
        Some(ReturnOutcome::Refused) => (None, Some(ReturnEffect::Report)),
        Some(ReturnOutcome::Failed) => {
            let attempts = pending.attempts + 1;
            let retry = (attempts < RETURN_ATTEMPTS).then_some(PendingReturn {
                attempts,
                ..pending
            });
            (retry, Some(ReturnEffect::Fail))
        }
    }
}
#[cfg(test)]
mod name_tests {
    use super::pad_workspace_names;

    #[test]
    fn pads_missing_workspace_names_without_replacing_existing_names() {
        assert_eq!(
            pad_workspace_names(vec!["one".to_owned()], 3),
            vec!["one", "", ""],
        );
        assert_eq!(
            pad_workspace_names(vec!["one".to_owned(), "two".to_owned()], 1),
            vec!["one", "two"],
        );
    }
}
#[cfg(test)]
mod inventory_policy_tests {
    use super::{active_workspace_or_first, workspace_count_or_one};
    use crate::model::WorkspaceId;

    #[test]
    fn an_inventory_has_at_least_one_workspace() {
        assert_eq!(workspace_count_or_one(0), 1);
        assert_eq!(workspace_count_or_one(3), 3);
    }

    #[test]
    fn absent_active_workspace_defaults_to_the_first_id() {
        assert_eq!(active_workspace_or_first(None), WorkspaceId::new(0));
        assert_eq!(active_workspace_or_first(Some(2)), WorkspaceId::new(2),);
    }
}
#[cfg(test)]
mod sticky_target_tests {
    use super::sticky_workspace_target;
    use crate::model::WorkspaceId;

    #[test]
    fn sticky_windows_target_all_workspaces_and_unstuck_windows_target_active() {
        let active = WorkspaceId::new(4);
        assert_eq!(sticky_workspace_target(true, active), None);
        assert_eq!(sticky_workspace_target(false, active), Some(active));
    }
}
