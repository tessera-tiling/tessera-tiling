// SPDX-License-Identifier: GPL-3.0-or-later
//! What the reader did on the Rules page and in the editor dialog.

use super::*;

impl RulesPageState {
    pub(super) fn dispatch(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        if self
            .dialog
            .as_ref()
            .is_some_and(|dialog| dialog.get(node).is_some())
        {
            return self.on_dialog(node, input);
        }
        self.on_page(node, input)
    }

    pub(super) fn on_page(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let page = page_id(&self.content());
        let press = input == Edit::Press;
        if press && (*node == new_id(&page) || *node == empty_action_id(&page)) {
            self.open_new(node.clone(), None, None);
            return Vec::new();
        }
        if *node == page.child("test").child("window") {
            if let Edit::Choice(index) = input {
                let last = self.state.open_window_choices().len().saturating_sub(1);
                self.tested = Some(index.min(last));
            }
            return Vec::new();
        }
        let mode = page.child("others").child("card").child("mode");
        for (key, is_blacklist) in [("tile", true), ("float", false)] {
            if input == Edit::Toggle(true) && *node == mode.keyed("option", key) {
                return self.set_default(is_blacklist);
            }
        }
        let (switch, threshold) = small_windows_controls(&self.content());
        if *node == switch {
            return match input {
                Edit::Toggle(on) => {
                    self.set_small_windows(on, self.model.floating.small_window_threshold)
                }
                _ => Vec::new(),
            };
        }
        if *node == threshold {
            return self.set_limit(input);
        }
        if press && *node == page.keyed("toast", "removed").child("action") {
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
        if press
            && *node
                == page
                    .child("test")
                    .child("verdict")
                    .child("lines")
                    .child("chain")
                    .child("edit-rule")
        {
            self.open_verdict_rule(node);
            return Vec::new();
        }
        match node.key("row") {
            Some(key) => self.on_rule(&page, node, key, input),
            None => Vec::new(),
        }
    }

    /// The default for the windows no rule names: the session first, then the rows that say it.
    pub(super) fn set_default(&mut self, is_blacklist: bool) -> Vec<PageEffect> {
        vec![self.awaiting.ask(
            PreferencesChange::SetFloatingIsBlacklist(is_blacklist),
            move |page, outcome| {
                if outcome.is_ok() {
                    page.state.set_blacklist(is_blacklist);
                    page.model.floating.is_blacklist = is_blacklist;
                }
                page.rebuild();
                vec![PageEffect::Realize]
            },
        )]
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

    /// The small-window rule: the session first, then the row that shows it.
    pub(super) fn set_small_windows(&mut self, float: bool, limit: u32) -> Vec<PageEffect> {
        let change =
            PreferencesChange::SetRules(floating_rule_fields(&self.model.floating, (float, limit)));
        vec![self.awaiting.ask(change, move |page, outcome| {
            if outcome.is_ok() {
                page.model.floating.float_small_windows = float;
                page.model.floating.small_window_threshold = limit;
            }
            page.rebuild();
            vec![PageEffect::Realize]
        })]
    }

    /// One rule row: its switch, its edit, remove and move buttons.
    pub(super) fn on_rule(
        &mut self,
        page: &NodeId,
        node: &NodeId,
        key: &str,
        input: Edit,
    ) -> Vec<PageEffect> {
        let rows = self.state.rows();
        let Some(place) = (0..rows.len()).find(|&place| row_key(&rows, place) == key) else {
            return Vec::new();
        };
        let row = &rows[place];
        let id = list_id(page, row.source).keyed("row", key);
        if *node == control_id(&id, "enabled") {
            return match input {
                Edit::Toggle(on) => match self.state.ask_set_enabled(place, on) {
                    Some(ask) => self.ask_rule(ask, |_, _| Vec::new()),
                    None => Vec::new(),
                },
                _ => Vec::new(),
            };
        }
        if input != Edit::Press {
            return Vec::new();
        }
        if *node == control_id(&id, "edit") {
            let mut editor = RuleEditor::new(
                RuleForm::from_rule(row),
                Some(place),
                control_id(&id, "edit"),
            );
            editor.app_display = Some(self.state.app_display_name(&row.app));
            self.editor = Some(editor);
        } else if *node == control_id(&id, "remove") {
            // The place is kept before the removal: a removal the session writes later is
            // undone in the place it left.
            self.removed_at = Some(place);
            let source = row.source;
            if let Some(ask) = self.state.ask_remove(place) {
                return self.ask_rule(ask, move |page, outcome| {
                    if outcome.is_ok() {
                        page.toast_revision = page.toast_revision.wrapping_add(1);
                        page.announcement = Some(TextRef::new(tessera_i18n::ids::UI_RULES_REMOVED));
                        page.focus_return = Some(page.row_after_removal(place, source));
                    }
                    Vec::new()
                });
            }
        } else if let RuleSource::Assignment { index } = row.source {
            for (name, earlier) in [("move-earlier", true), ("move-later", false)] {
                if *node == control_id(&id, name)
                    && let Some(ask) = self.state.ask_move_area_rule(index, earlier)
                {
                    let to = if earlier { index - 1 } else { index + 1 };
                    return self.ask_rule(ask, move |page, outcome| {
                        if outcome.is_ok() {
                            page.moved(to);
                        }
                        Vec::new()
                    });
                }
            }
        }
        Vec::new()
    }

    /// The editor: its fields, its apply switch and its buttons.
    pub(super) fn on_dialog(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let dialog = rule_editor::dialog_id(&self.window);
        let when = dialog.child("when");
        let footer = dialog.child("footer");
        if input == Edit::Press {
            if *node == dialog.child("close") || *node == footer.child("cancel") {
                self.focus_return = self.close_editor();
            } else if *node == footer.child("save") {
                return self.save();
            } else if *node == when.child("app").child("pick") {
                return vec![PageEffect::Rules(RulesRequest::PickWindow)];
            }
            return Vec::new();
        }
        let Some(editor) = self.editor.as_mut() else {
            return Vec::new();
        };
        editor.error = None;
        let then = dialog.child("then");
        let area = then.child("area");
        match input {
            Edit::Text(text) if *node == when.child("app").child("entry") => {
                editor.form.app = text;
                editor.app_display = None;
            }
            Edit::Text(text) if *node == when.child("title").child("entry") => {
                editor.form.title = text;
            }
            Edit::Toggle(on) if *node == then.child("float").child("switch") => {
                editor.form.floats = on;
            }
            Edit::Toggle(on) if *node == then.child("open-in-main") => {
                editor.form.open_in_main = on;
            }
            Edit::Toggle(on) if *node == then.child("sticky") => {
                editor.form.sticky = on;
            }
            Edit::Toggle(on) if *node == then.child("open-fullscreen") => {
                editor.form.open_fullscreen = on;
            }
            Edit::Toggle(on) if *node == area.child("switch") => {
                editor.form.area = on.then_some(0);
            }
            Edit::Toggle(true)
                if let Some((kind, ..)) = MATCHES
                    .iter()
                    .find(|(_, key, _)| *node == when.child("match").keyed("option", *key)) =>
            {
                editor.form.match_by = *kind;
            }
            Edit::Toggle(on) if *node == dialog.child("apply").child("switch") => {
                editor.form.apply_existing = on;
            }
            Edit::Choice(index) if *node == area.child("choice") => {
                let chosen = self
                    .dialog
                    .as_ref()
                    .and_then(|dialog| dialog.get(node))
                    .and_then(|choice| choice.options.get(index))
                    .and_then(|option| option.key.parse().ok());
                // An index the list does not offer changes nothing.
                editor.form.area = chosen.or(editor.form.area);
            }
            Edit::Choice(index) if *node == when.child("app").child("windows") => {
                if let Some(row) = self.state.open_window_choices().get(index) {
                    let chosen = RuleForm::from_window(row);
                    editor.app_display = Some(row.known_name().to_owned());
                    editor.form.app = chosen.app;
                    editor.form.title = chosen.title;
                }
            }
            _ => {}
        }
        Vec::new()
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
        let target = match (verdict.area, verdict.cause) {
            (Some((_, place)), _) => self.state.area_rows().get(place).cloned(),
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
