// SPDX-License-Identifier: GPL-3.0-or-later
//! The inputs of the settings pages: sides and rows.

use super::*;

impl<P: Profile> SettingsState<P> {
    /// The "adjust each side" switch of the Spacing page: a state of the screen. Turning
    /// it off makes the four sides the distance that holds, so the one distance and the
    /// fields never disagree. The switch changes only once the session took that distance: a
    /// refusal comes back and the fields stay.
    pub(super) fn sides_input(&mut self, node: &NodeId, input: &Edit) -> Option<Vec<PageEffect>> {
        if node != &spacing::sides_id(&self.parent) {
            return None;
        }
        let Edit::Toggle(sides) = input else {
            return None;
        };
        if !sides {
            let top = self.draft.model.preferences.general.screen_padding.top;
            let row = node.key("row").map(str::to_owned);
            return Some(self.send(
                PreferencesChange::SetPadding(top),
                row.as_deref(),
                Some(node),
                |state| {
                    state.sides = false;
                    Vec::new()
                },
            ));
        }
        self.sides = true;
        Some(Vec::new())
    }

    /// A row of the page: the shared rule turns the input into the change it asks for, and an
    /// input the control refuses stays under the row until the next valid one. A button runs
    /// the action the core declares for it, so no library keeps that rule.
    pub(super) fn row_input(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let (Some(target), Some(id)) = (self.tree.get(node), node.key("row")) else {
            return Vec::new();
        };
        if let (Edit::Press, Some(section)) = (&input, target.opens) {
            return vec![PageEffect::Settings(SettingsRequest::OpenSection(section))];
        }
        let id = id.to_owned();
        if let (Edit::Press, NodeKind::Button) = (&input, target.kind)
            && let Some((_, change)) = action_of(&id)
        {
            self.refusals.remove(&id);
            let change = change.clone();
            let noticed = change.clone();
            return self.send(change, Some(&id), Some(node), move |state| {
                state
                    .notice_of(&noticed)
                    .map(|request| vec![PageEffect::Settings(request)])
                    .unwrap_or_default()
            });
        }
        let typed = match &input {
            Edit::Text(text) if matches!(target.kind, NodeKind::Entry | NodeKind::Number) => {
                Some(text.clone())
            }
            _ => None,
        };
        let Some(answer) = control_change(
            target,
            input,
            &self.draft.model.preferences,
            &self.localizer,
        ) else {
            return Vec::new();
        };
        if let Some(text) = typed {
            self.typed.insert(id.clone(), text);
        }
        let change = match answer {
            Ok(change) => change,
            Err(error) => {
                self.refusals.insert(id, TextRef::new(error.message));
                return Vec::new();
            }
        };
        self.refusals.remove(&id);
        self.send(change, Some(&id), Some(node), |_| Vec::new())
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

    /// Asks the session for the change; the answer comes back through
    /// [`change_answered`](Self::change_answered). A session that refuses keeps the failure
    /// under the row that asked for it, where the page shows it. A value the session could not
    /// write is the window's band: the page shows no line under the row, so the band is the one
    /// place that says it, and the value the reader typed stays for the retry. `on_ok` says
    /// what else follows an answer that took the change.
    pub(super) fn send(
        &mut self,
        change: PreferencesChange,
        row: Option<&str>,
        node: Option<&NodeId>,
        on_ok: impl FnOnce(&mut Self) -> Vec<PageEffect> + 'static,
    ) -> Vec<PageEffect> {
        let row = row.map(str::to_owned);
        let node = node.cloned();
        let asked = change.clone();
        vec![self.awaiting.ask(change, move |state, outcome| {
            state.sent = Some((asked.clone(), outcome.clone()));
            let mut effects = Vec::new();
            let mut revert = None;
            match &outcome {
                Err(failure) if failure.is_not_saved() => {
                    crate::preferences::capture::keep(&mut state.draft.model.preferences, &asked);
                }
                Err(failure) => {
                    if let Some(row) = &row {
                        state.typed.remove(row);
                        state
                            .refusals
                            .insert(row.clone(), TextRef::verbatim(failure.message()));
                    }
                    revert = node.clone();
                }
                Ok(()) => {
                    if let Some(row) = &row {
                        state.typed.remove(row);
                    }
                    state.look_saved |= matches!(asked, PreferencesChange::SetUiStyle(_));
                    state.draft = (state.snapshot)();
                    effects = on_ok(state);
                }
            }
            let rebuilt = match &node {
                Some(node) => state.settled(node),
                None => state.rebuild(),
            };
            effects.insert(
                0,
                rebuilt.map_or_else(
                    |error| PageEffect::ShowError(error.to_string()),
                    |()| PageEffect::Realize,
                ),
            );
            effects.extend(revert.map(PageEffect::RefreshControl));
            effects
        })]
    }
}
