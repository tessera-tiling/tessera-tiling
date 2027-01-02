// SPDX-License-Identifier: GPL-3.0-or-later
//! Focus: the requested and recorded focus, per-area focus history and the
//! most-recently-used window order.

use std::collections::VecDeque;

use super::{OutputId, Session, WorkspaceId};
use crate::error::CoreError;
use crate::layout::WindowId;
use crate::observed::{FocusIntent, FocusOrigin, Intent, Window, WindowIntentKind, WindowMove};

/// Focus memory is isolated by physical output and global workspace.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FocusHistory {
    pub current: Option<WindowId>,
    pub previous: Option<WindowId>,
}

/// Maximum number of entries retained in the session-wide MRU focus ring.
pub const MAX_MRU_LEN: usize = 64;

impl Session {
    /// A monitor with minimized windows can be selected without activating
    /// a window. A genuinely empty monitor still gets the usual refusal.
    pub fn has_only_minimized_windows(&self, output: OutputId) -> bool {
        let mut windows = self
            .windows
            .values()
            .filter(|w| w.output() == output)
            .peekable();
        windows.peek().is_some() && windows.all(|w| !self.is_focus_candidate(w))
    }

    /// A screen key can select an output without changing desktop focus.
    pub(crate) fn selected_minimized_output(&self) -> Option<OutputId> {
        self.intent
            .active_window
            .as_ref()
            .filter(|intent| intent.value.is_none())?;
        self.focus_choice.filter(|&output| {
            self.has_only_minimized_windows(output) && self.work_areas().contains_key(&output)
        })
    }

    /// A click reaffirms desktop focus even if the active window never changed.
    pub fn observe_window_click(&mut self, window: WindowId) {
        if self.active_window == Some(window) && self.selected_minimized_output().is_some() {
            self.intent.active_window = None;
            self.focus_choice = self.window(window).map(Window::output);
        }
    }

    /// Records a focus intent without mutating the observed active window.
    pub fn request_focus(&mut self, window: Option<WindowId>) -> Result<(), CoreError> {
        self.request_focus_from(window, FocusOrigin::Independent)
    }

    /// Records which command owns this focus request.
    pub(crate) fn request_focus_from(
        &mut self,
        window: Option<WindowId>,
        origin: FocusOrigin,
    ) -> Result<(), CoreError> {
        if let Some(id) = window {
            let snapshot = self.window(id).ok_or(CoreError::UnknownWindow(id))?;
            let key = self.focus_key(snapshot);
            self.focus_choice = Some(key.0);
        }
        self.intent.active_window = Some(FocusIntent {
            value: window,
            issued_after: self.observed_seq,
            origin,
        });
        Ok(())
    }

    /// Records a minimize/restore intent for `window` without mutating observed state.
    pub fn request_minimized(&mut self, window: WindowId, minimized: bool) {
        let seq = self.observed_seq;
        if let Some(snapshot) = self.window_mut(window) {
            snapshot.intent.minimized = Some(Intent {
                value: minimized,
                issued_after: seq,
            });
        }
    }

    /// Drops a pending intent on `window` (for example when the conciliator gives up).
    /// Returns `true` if an intent was present and cleared.
    pub fn drop_intent(&mut self, window: WindowId, kind: WindowIntentKind) -> bool {
        let Some(snapshot) = self.window_mut(window) else {
            return false;
        };
        match kind {
            WindowIntentKind::Membership => snapshot.intent.membership.take().is_some(),
            WindowIntentKind::Minimized => snapshot.intent.minimized.take().is_some(),
            WindowIntentKind::Workspace => snapshot.intent.workspace.take().is_some(),
            WindowIntentKind::Output => snapshot.intent.output.take().is_some(),
        }
    }

    /// Drops only the pending move identified by this operation, without rolling back focus.
    pub fn drop_move_intent(&mut self, movement: &WindowMove) -> bool {
        let window = movement.window();
        let same = self.window(window).is_some_and(|snapshot| match movement {
            WindowMove::Workspace { operation, .. } => snapshot
                .intent
                .workspace
                .as_ref()
                .is_some_and(|intent| intent.operation == *operation),
            WindowMove::Output { operation, .. } => snapshot
                .intent
                .output
                .as_ref()
                .is_some_and(|intent| intent.operation == *operation),
        });
        same && self.drop_intent(window, movement.intent_kind())
    }

    /// A released old order cannot drop the intent of a newer move.
    pub fn release_order_intent(
        &mut self,
        window: WindowId,
        kind: WindowIntentKind,
        movement: Option<&WindowMove>,
    ) -> bool {
        match kind {
            WindowIntentKind::Workspace | WindowIntentKind::Output => {
                movement.is_some_and(|movement| self.drop_move_intent(movement))
            }
            _ => self.drop_intent(window, kind),
        }
    }

    /// Withdraws only the refused operation and its own focus, never a newer request.
    pub fn withdraw_refused_intent(&mut self, movement: &WindowMove) -> bool {
        let dropped = self.drop_move_intent(movement);
        let window = movement.window();
        if dropped
            && matches!(movement, WindowMove::Workspace { .. })
            && self.scratchpad_window == Some(window)
        {
            self.scratchpad_visible = self
                .window(window)
                .is_some_and(|window| self.is_window_visible(window));
        }
        if self
            .intent
            .active_window
            .as_ref()
            .is_some_and(|focus| matches!(&focus.origin, FocusOrigin::Move(owner) if owner.operation() == movement.operation()))
        {
            self.intent.active_window = None;
            self.focus_choice = self
                .active_window
                .and_then(|id| self.window(id).map(Window::output));
        }
        dropped
    }

    /// Drops the focused window because the platform reports none. Unlike
    /// [`Self::record_focus`] it touches neither the focus history nor the
    /// focused output, so a later restore still finds where focus last was.
    pub fn clear_active_window(&mut self) {
        self.active_window = None;
    }

    /// Records observed or requested focus without issuing platform operations.
    /// `active_window` is crate-private: read it with `active_window()`, write it here.
    pub fn record_focus(&mut self, window: Option<WindowId>) -> Result<(), CoreError> {
        let target = window
            .map(|id| {
                let snapshot = self.window(id).ok_or(CoreError::UnknownWindow(id))?;
                Ok::<_, CoreError>((id, self.focus_key(snapshot)))
            })
            .transpose()?;
        // Seed history when `active_window` was set within the crate without history.
        if let Some(id) = self.active_window
            && let Some(snapshot) = self.window(id)
        {
            let key = self.focus_key(snapshot);
            self.note_focus(key, id);
        }
        if let Some((id, key)) = target {
            // Re-reading the same active window is not a new focus choice.
            if self.active_window != Some(id) || self.selected_minimized_output().is_none() {
                self.focus_choice = Some(key.0);
            }
            self.note_focus(key, id);
        }
        self.active_window = window;
        Ok(())
    }

    /// Makes `id` current under `key`, keeping the former current as previous.
    fn note_focus(&mut self, key: (OutputId, WorkspaceId), id: WindowId) {
        let history = &mut self
            .areas
            .entry(self.area_key(key.1, key.0))
            .or_default()
            .focus_history;
        if history.current != Some(id) {
            history.previous = history.current;
            history.current = Some(id);
        }
        self.note_mru(id);
    }

    /// Session-wide MRU focus ring, most recently focused window first.
    #[must_use]
    pub fn mru(&self) -> &VecDeque<WindowId> {
        &self.mru
    }

    /// Promotes `id` to the front of the bounded MRU ring.
    pub(crate) fn note_mru(&mut self, id: WindowId) {
        self.mru.retain(|w| *w != id);
        self.mru.push_front(id);
        while self.mru.len() > MAX_MRU_LEN {
            self.mru.pop_back();
        }
    }

    /// Removes `id` from the MRU ring when a window is closed or dropped.
    pub(crate) fn prune_mru(&mut self, id: WindowId) {
        self.mru.retain(|w| *w != id);
    }

    /// The focus-history key `window` is focused under. A sticky window
    /// reports its nominal workspace but is focused on the active one, which
    /// is where [`Self::focus_history_on`] looks.
    fn focus_key(&self, window: &Window) -> (OutputId, WorkspaceId) {
        let workspace = self
            .effective_membership(window)
            .workspace_or(self.workspace);
        (window.output(), workspace)
    }

    /// Focus history of `output` on the active workspace.
    pub(crate) fn focus_history_on(&self, output: OutputId) -> Option<&FocusHistory> {
        self.areas
            .get(&self.area_key(self.workspace, output))
            .map(|area| &area.focus_history)
    }

    /// Drops `window` from every area's focus history and `previous_main`.
    pub(crate) fn forget_window_focus(&mut self, window: WindowId) {
        for area in self.areas.values_mut() {
            if area.focus_history.current == Some(window) {
                area.focus_history.current = None;
            }
            if area.focus_history.previous == Some(window) {
                area.focus_history.previous = None;
            }
            if area.previous_main == Some(window) {
                area.previous_main = None;
            }
        }
    }
}
