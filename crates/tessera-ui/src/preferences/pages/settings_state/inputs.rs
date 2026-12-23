// SPDX-License-Identifier: GPL-3.0-or-later
//! The inputs of the settings pages: sides and rows.

use super::*;

impl<P: Profile> SettingsState<P> {
    /// The "adjust each side" switch of the Spacing page: a state of the screen. Turning
    /// it off makes the four sides the distance that holds, so the one distance and the
    /// fields never disagree. The fields go only once the session took that distance; a refusal
    /// brings the switch back.
    pub(super) fn sides_input(&mut self, node: &NodeId, input: &Edit) -> Option<Vec<PageEffect>> {
        if node != &spacing::sides_id(&self.parent) {
            return None;
        }
        let Edit::Toggle(sides) = input else {
            return None;
        };
        if !sides {
            let shown = self.unsaved.over(&self.draft);
            let top = shown.model.preferences.general.screen_padding.top;
            if let Some(switch) = self.tree.get(node) {
                self.unsaved.keep(switch, input.clone());
            }
            return Some(self.send(PreferencesChange::SetPadding(top), node));
        }
        self.unsaved.take_back(node, &self.draft.model.preferences);
        self.sides = true;
        Some(self.unsaved.taken_back().collect())
    }

    /// A row of the page: the shared rule turns the input into the change it asks for, and an
    /// input the control refuses stays under the row until the next valid one. A button runs
    /// the action the core declares for it, so no library keeps that rule.
    pub(super) fn row_input(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        let (Some(target), Some(id)) = (self.tree.get(node), node.key("row")) else {
            return None;
        };
        if let (Edit::Press, Some(section)) = (&input, target.opens) {
            return Some(vec![PageEffect::Settings(SettingsRequest::OpenSection(
                section,
            ))]);
        }
        if matches!(input, Edit::Press)
            && id == crate::preferences::edit::ControlId::CheckNewVersion.id()
            && node.key("release") == Some("notes")
        {
            return Some(
                self.draft
                    .model
                    .preferences
                    .general
                    .updates
                    .url()
                    .map(|url| PageEffect::Open(crate::OpenTarget::Url(url)))
                    .into_iter()
                    .collect(),
            );
        }
        let id = id.to_owned();
        if let (Edit::Press, NodeKind::Button) = (&input, target.kind)
            && let Some((_, change)) = action_of(&id)
        {
            self.refusals.remove(&id);
            return Some(self.send(change.clone(), node));
        }
        let answer = control_change(
            target,
            input.clone(),
            &self.unsaved.over(&self.draft).model.preferences,
            &self.localizer,
        )?;
        // A refused text stays to be corrected, in place of a value that waits for its retry; any
        // other refused input goes back.
        if answer.is_err() && matches!(input, Edit::Text(_)) {
            self.unsaved.take_back(node, &self.draft.model.preferences);
        }
        if answer.is_ok() || matches!(input, Edit::Text(_)) {
            self.unsaved.keep(target, input);
        }
        let change = match answer {
            Ok(change) => change,
            Err(error) => {
                self.refusals.insert(id, TextRef::new(error.message));
                return Some(self.unsaved.taken_back().collect());
            }
        };
        self.refusals.remove(&id);
        Some(self.send(change, node))
    }

    /// What the window says after a change the session took: the test notice says where it
    /// showed, so the window does not decide it.
    pub(super) fn notice_of(&self, change: &PreferencesChange) -> Option<SettingsRequest> {
        if !matches!(change, PreferencesChange::TestNotification) {
            return None;
        }
        let style = self.draft.model.preferences.general.notification_style;
        Some(SettingsRequest::Notice(
            if notification_overlay_rows_shown(style) {
                tessera_i18n::ids::UI_TEST_NOTIFICATION_SHOWN
            } else {
                tessera_i18n::ids::UI_TEST_NOTIFICATION_SENT
            },
        ))
    }

    /// Asks the session for the change of the row of `node`; the answer comes back through
    /// [`change_answered`](Self::change_answered).
    pub(super) fn send(&mut self, change: PreferencesChange, node: &NodeId) -> Vec<PageEffect> {
        let (asked, node) = (change.clone(), node.clone());
        vec![self.awaiting.ask(change, move |state, outcome| {
            state.settle(&asked, &node, outcome)
        })]
    }

    /// What an answer of the session does to the row that asked. A session that refuses keeps
    /// the failure under that row, where the page shows it. A value the session could not write
    /// is the window's band: the page shows no line under the row, so the band is the one place
    /// that says it, and the value the reader gave stays for the retry.
    pub(super) fn settle(
        &mut self,
        change: &PreferencesChange,
        node: &NodeId,
        outcome: Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        self.sent = Some((change.clone(), outcome.clone()));
        let mut effects = Vec::new();
        let mut revert = None;
        match outcome {
            Err(failure) if failure.is_not_saved() => {
                self.unsaved.failed(node, change);
            }
            Err(failure) => {
                self.unsaved.remove(node);
                let row = node.key("row").unwrap_or_default();
                self.refusals
                    .insert(row.to_owned(), TextRef::verbatim(failure.message()));
                revert = Some(node.clone());
            }
            Ok(()) => {
                self.look_saved |= matches!(change, PreferencesChange::SetUiStyle(_));
                self.unsaved.saved(node, change);
                self.follow_session();
                if *node == spacing::sides_id(&self.parent) {
                    self.sides = false;
                }
                effects.extend(self.notice_of(change).map(PageEffect::Settings));
            }
        }
        effects.insert(
            0,
            self.settled(node).map_or_else(
                |error| PageEffect::ShowError(error.to_string()),
                |()| PageEffect::Realize,
            ),
        );
        effects.extend(revert.map(PageEffect::RefreshControl));
        effects
    }
}
