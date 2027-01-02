// SPDX-License-Identifier: GPL-3.0-or-later
use super::{App, ArrangementSnapshot, PendingOps, Session};

impl PendingOps {
    /// Keeps what an agent action changed since `before` for the undo. An action that changed
    /// nothing the undo restores leaves the kept state as it is.
    pub(super) fn remember_change(
        &mut self,
        session: &mut App,
        before: Session,
        number: Option<u64>,
    ) {
        let snapshot = ArrangementSnapshot::of_change(before, session.state());
        if snapshot != ArrangementSnapshot::default() {
            self.layout_call = number;
            self.remember(session, Some(snapshot));
        }
    }

    /// Keeps `snapshot` as the arrangement an undo puts back and tells the session which call owns it.
    pub(super) fn remember(&mut self, session: &mut App, snapshot: Option<ArrangementSnapshot>) {
        use tessera_core::mcp::activity::AgentUndo;
        if snapshot.is_none() && self.last_arrangement_snapshot.is_none() {
            return;
        }
        session.set_agent_undo(if snapshot.is_some() {
            AgentUndo::Ready(self.layout_call)
        } else {
            AgentUndo::Undone(self.layout_call.take())
        });
        self.last_arrangement_snapshot = snapshot;
    }
}
