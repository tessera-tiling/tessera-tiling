// SPDX-License-Identifier: GPL-3.0-or-later
//! What the reader did on the Rules page and in the editor dialog.

use super::*;

impl RulesPageState {
    pub(super) fn dispatch(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let Some(message) = self.bindings.0.get(node).copied() else {
            return Vec::new();
        };
        let press = input == Edit::Press;
        match message {
            Message::New => {
                if press {
                    self.open_new(node.clone(), None, None);
                }
            }
            Message::Test => {
                if let Edit::Choice(index) = input {
                    self.tested =
                        Some(index.min(self.state.open_window_choices().len().saturating_sub(1)));
                }
            }
            Message::Default(blacklist) => {
                if input == Edit::Toggle(true) {
                    // The two radios set one value: they keep it together.
                    let radios = page_id(&self.content()).child("others");
                    return self.set(radios, PreferencesChange::SetFloatingIsBlacklist(blacklist));
                }
            }
            Message::Small => {
                if let Edit::Toggle(on) = input {
                    return self.set_small_windows(on, self.model.floating.small_window_threshold);
                }
            }
            Message::Threshold => return self.set_limit(input),
            Message::Undo => {
                if press {
                    return match self.state.ask_undo() {
                        Some(ask) => self.ask_rule(ask, |page, outcome| {
                            if outcome.is_ok() {
                                page.restored();
                            }
                            Vec::new()
                        }),
                        None => Vec::new(),
                    };
                }
            }

            Message::Verdict => {
                if press {
                    self.open_verdict_rule(node);
                }
            }
            Message::Rule(place, action) => return self.on_rule(node, place, action, input),
            Message::Close => {
                if press {
                    self.focus_return = self.close_editor();
                }
            }
            Message::Save => {
                if press {
                    return self.save();
                }
            }
            Message::Pick => {
                if press {
                    return vec![PageEffect::Rules(RulesRequest::PickWindow)];
                }
            }
            Message::Field(field) => self.edit_field(node, field, input),
        }
        Vec::new()
    }

    /// The limit the reader typed or turned: a number in the bounds goes to the session; any
    /// other text stays as the draft of the box and asks nothing.
    pub(super) fn set_limit(&mut self, input: Edit) -> Vec<PageEffect> {
        let typed = match input {
            Edit::Number(limit) => limit.to_string(),
            Edit::Text(text) => text,
            _ => return Vec::new(),
        };
        let (low, high) = NumericField::SmallWindowThreshold.bounds();
        match typed.trim().parse::<u32>() {
            Ok(limit) if (low..=high).contains(&limit) => {
                self.threshold_draft = None;
                self.set_small_windows(self.model.floating.float_small_windows, limit)
            }
            _ => {
                self.threshold_draft = Some(typed);
                Vec::new()
            }
        }
    }

    /// The small-window rule. Its switch and its limit set one value: they keep it together.
    pub(super) fn set_small_windows(&mut self, float: bool, limit: u32) -> Vec<PageEffect> {
        let change =
            PreferencesChange::SetRules(floating_rule_fields(&self.model.floating, (float, limit)));
        self.set(self.small_windows_ids().0, change)
    }

    /// One rule row: its switch, its edit, remove and move buttons.
    fn on_rule(
        &mut self,
        node: &NodeId,
        place: usize,
        action: RuleAction,
        input: Edit,
    ) -> Vec<PageEffect> {
        let rows = self.state.rows();
        let Some(row) = rows.get(place) else {
            return Vec::new();
        };
        if !matches!(action, RuleAction::Enabled) && input != Edit::Press {
            return Vec::new();
        }
        match action {
            RuleAction::Enabled => {
                if let Edit::Toggle(on) = input
                    && let Some(ask) = self.state.ask_set_enabled(place, on)
                {
                    // The rows of one rule, a row for each title, have one switch between them.
                    let rule = self.content().keyed("rule", format!("{:?}", row.source));
                    return self.set(rule, ask.change);
                }
            }
            RuleAction::Edit => {
                let mut editor =
                    RuleEditor::new(RuleForm::from_rule(row), Some(place), node.clone());
                editor.app_display = Some(self.state.app_display_name(&row.app));
                self.editor = Some(editor);
            }
            RuleAction::Remove => {
                // The place is kept before the removal: a removal the session writes later is
                // undone in the place it left.
                self.removed_at = Some(place);
                let source = row.source;
                if let Some(ask) = self.state.ask_remove(place) {
                    return self.ask_rule(ask, move |page, outcome| {
                        if outcome.is_ok() {
                            page.toast_revision = page.toast_revision.wrapping_add(1);
                            page.announcement =
                                Some(TextRef::new(tessera_i18n::ids::UI_RULES_REMOVED));
                            page.focus_return = Some(page.row_after_removal(place, source));
                        }
                        Vec::new()
                    });
                }
            }
            RuleAction::Move(earlier) => {
                if let RuleSource::Assignment { index } = row.source {
                    return self.queue_move(
                        index,
                        if earlier {
                            MoveTo::Earlier
                        } else {
                            MoveTo::Later
                        },
                    );
                }
            }
        }
        Vec::new()
    }

    /// The editor: its fields, its apply switch and its buttons.
    fn edit_field(&mut self, node: &NodeId, field: Field, input: Edit) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        editor.error = None;
        match field {
            Field::App => {
                if let Edit::Text(text) = input {
                    editor.form.app = text;
                    editor.app_display = None;
                }
            }
            Field::Title => {
                if let Edit::Text(text) = input {
                    editor.form.title = text;
                }
            }
            Field::Float => {
                if let Edit::Toggle(on) = input {
                    editor.form.floats = on;
                }
            }
            Field::Main => {
                if let Edit::Toggle(on) = input {
                    editor.form.open_in_main = on;
                }
            }
            Field::Sticky => {
                if let Edit::Toggle(on) = input {
                    editor.form.sticky = on;
                }
            }
            Field::Fullscreen => {
                if let Edit::Toggle(on) = input {
                    editor.form.open_fullscreen = on;
                }
            }
            Field::Area => {
                if let Edit::Toggle(on) = input {
                    editor.form.area = on.then_some(0);
                }
            }
            Field::Match(kind) => {
                if input == Edit::Toggle(true) {
                    editor.form.match_by = kind;
                }
            }
            Field::Apply => {
                if let Edit::Toggle(on) = input {
                    editor.form.apply_existing = on;
                }
            }
            Field::Destination => {
                if let Edit::Choice(index) = input {
                    let chosen = self
                        .dialog
                        .as_ref()
                        .and_then(|dialog| dialog.get(node))
                        .and_then(|choice| choice.options.get(index))
                        .and_then(|option| option.key.parse().ok());
                    // An index the list does not offer changes nothing.
                    editor.form.area = chosen.or(editor.form.area);
                }
            }
            Field::Monitor => {
                if let Edit::Choice(index) = input {
                    match index.checked_sub(1) {
                        None => editor.form.monitor = tessera_core::DestinationMonitor::Any,
                        Some(index)
                            if let Some(monitor) = editor.form.monitor_choices.get(index) =>
                        {
                            editor.form.monitor =
                                tessera_core::DestinationMonitor::Stable(monitor.clone());
                        }
                        Some(_) => {}
                    }
                }
            }
            Field::Window => {
                if let Edit::Choice(index) = input
                    && let Some(row) = self.state.open_window_choices().get(index)
                {
                    let chosen = RuleForm::from_window(row);
                    editor.app_display = Some(row.known_name().to_owned());
                    editor.form.app = chosen.app;
                    editor.form.title = chosen.title;
                }
            }
        }
    }

    /// Opens the editor on the winning rule shown in the Rule Tester verdict card.
    pub(super) fn open_verdict_rule(&mut self, opener: &NodeId) {
        let windows = self.state.open_window_choices();
        let Some(window) = windows.get(self.tested.unwrap_or(0)) else {
            return;
        };
        let verdict = self
            .state
            .verdict(window, self.state.window_is_small(window));
        let target = match (&verdict.destination, verdict.cause) {
            (Some((_, place)), _) => self.state.area_rows().get(*place).cloned(),
            (None, FloatCause::Rule(place)) => self.state.exception_rows().get(place).cloned(),
            _ => None,
        };
        let Some(target) = target else {
            return;
        };
        let rows = self.state.rows();
        let Some(position) = rows
            .iter()
            .position(|row| row.source == target.source && row.condition == target.condition)
        else {
            return;
        };
        let mut editor =
            RuleEditor::new(RuleForm::from_rule(&target), Some(position), opener.clone());
        editor.app_display = Some(self.state.app_display_name(&target.app));
        self.editor = Some(editor);
    }
}
