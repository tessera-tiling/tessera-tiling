// SPDX-License-Identifier: GPL-3.0-or-later
//! What the reader did on the Shortcuts page.

use super::*;

impl ShortcutsPageState {
    pub(super) fn dispatch(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let page = page_id(&self.parent);
        let press = input == Edit::Press;
        if press && *node == page.child("register-again") && self.tree().get(node).is_some() {
            return vec![PageEffect::Submit(PreferencesChange::RegisterShortcuts)];
        }
        if press && *node == cheat_sheet_id(&page) {
            self.dialog = Some(self.cheat_sheet_request());
            return Vec::new();
        }
        if press && let Some(chip) = node.key("chip") {
            if let Some(filter) = shortcut_filter_choices(&self.rows)
                .into_iter()
                .find(|filter| filter_key(*filter) == chip)
            {
                self.state.filter = filter;
            }
            return Vec::new();
        }
        if *node == super::super::search_id(&page) {
            if let Edit::Text(query) = input {
                self.state.query = query;
            }
            return Vec::new();
        }
        if press && *node == super::super::filter_row_id(&page).child("clear") {
            self.state.query.clear();
            return Vec::new();
        }
        if press && super::super::toggle_fold(&mut self.state.folds, &page, node) {
            return Vec::new();
        }
        if let Some(command) = node.key("row").map(str::to_owned) {
            return self.on_row(&page, node, &command, input);
        }
        if let Some(group) = node.key("group").and_then(|group| group.parse().ok()) {
            return self.on_base(node, group, input);
        }
        Vec::new()
    }

    /// One command: its recorder sends the combination, its menu restores or disables it.
    pub(super) fn on_row(
        &mut self,
        page: &NodeId,
        node: &NodeId,
        command: &str,
        input: Edit,
    ) -> Vec<PageEffect> {
        let id = page.child("list").keyed("row", command);
        let press = input == Edit::Press;
        let recorder = super::super::recorder_id(page, command);
        let controls = id.child("controls");
        // The button starts the recording the recorder would start on focus, and the focus
        // goes to the recorder so it takes the keys; the cancel button ends it the way
        // Escape does.
        if press && *node == controls.child("change") {
            self.state.recording = Some(command.to_owned());
            self.focus_return = Some(recorder);
            return Vec::new();
        }
        if press && *node == controls.child("cancel") {
            self.state.recording = None;
            if self
                .state
                .refused
                .as_ref()
                .is_some_and(|(refused, _)| refused == command)
            {
                self.state.refused = None;
            }
            self.focus_return = Some(recorder);
            return Vec::new();
        }
        if *node == recorder {
            if let Edit::Toggle(on) = input {
                // Focus may reach the next recorder before the last one reports it left.
                if on {
                    self.state.recording = Some(command.to_owned());
                } else if self.state.recording.as_deref() == Some(command) {
                    self.state.recording = None;
                }
                return Vec::new();
            }
            let Edit::Text(text) = input else {
                return Vec::new();
            };
            self.state.recording = None;
            self.focus_return = Some(node.clone());
            let text = text.trim();
            if !text.is_empty()
                && let Some((mods, key)) = chord::parse_accelerator(text)
                && chord::record_chord(mods, key) == chord::RecordedChord::NeedsModifier
            {
                // A key that writes text or moves through a field is no shortcut by itself:
                // say so under the row; the recording goes on, as the chord grammar says.
                self.state.recording = Some(command.to_owned());
                self.state.refused = Some((
                    command.to_owned(),
                    TextRef::new(tessera_i18n::ids::UI_SHORTCUT_NEEDS_MODIFIER),
                ));
                return Vec::new();
            }
            let accelerator = if text.is_empty() {
                Ok(String::new())
            } else {
                parse_shortcut(text, self.model.shortcuts.primary)
            };
            return match accelerator {
                Ok(accelerator) if !accelerator.is_empty() && (self.reserved)(&accelerator) => {
                    self.state.refused = Some((
                        command.to_owned(),
                        TextRef::new(tessera_i18n::ids::UI_SHORTCUT_COLLISION_SYSTEM),
                    ));
                    Vec::new()
                }
                Ok(accelerator) => self.set(command, accelerator),
                Err(error) => {
                    self.state.refused = Some((command.to_owned(), TextRef::new(error.message)));
                    Vec::new()
                }
            };
        }
        if press && *node == swap_button_id(page, command) {
            self.focus_return = Some(recorder);
            return self.swap_internal_collision(command);
        }
        if *node == controls.child("more")
            && let Edit::Choice(index) = input
            && let Some(choice) = self.tree.get(node).and_then(|more| more.options.get(index))
        {
            if choice.key == "swap" {
                self.focus_return = Some(recorder);
                return self.swap_internal_collision(command);
            }
            let accelerator = match choice.key.as_str() {
                "restore" => ShortcutsPaneModel::new()
                    .command_accelerators
                    .remove(command)
                    .unwrap_or_default(),
                _ => String::new(),
            };
            self.focus_return = Some(recorder);
            return self.set(command, accelerator);
        }
        Vec::new()
    }

    /// Resolves an internal collision by clearing the duplicate shortcut on the other command.
    pub(super) fn swap_internal_collision(&mut self, command: &str) -> Vec<PageEffect> {
        let Some(current) = self
            .rows
            .iter()
            .find(|row| row.command == command)
            .filter(|row| !row.accelerator.is_empty())
        else {
            return Vec::new();
        };
        let accel = current.accelerator.clone();
        let Some(other_cmd) = self
            .rows
            .iter()
            .find(|other| other.command != command && other.accelerator == accel)
            .map(|other| other.command.clone())
        else {
            return Vec::new();
        };
        self.set(&other_cmd, String::new())
    }

    pub(super) fn cheat_sheet_request(&self) -> DialogRequest {
        let mut entries = Vec::new();
        let mut lines = Vec::new();
        let mut last_section: Option<&'static str> = None;
        for row in &self.rows {
            if row.accelerator.is_empty() {
                continue;
            }
            let section = row.subject.title_id();
            let keycaps = keycap_titles_on(
                self.model.general.terms.modifier_names,
                &row.accelerator,
                &self.localizer,
            );
            if last_section != Some(section.as_str()) {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push(format!("## {}", self.localizer.text(section.as_str())));
                last_section = Some(section.as_str());
            }
            lines.push(format!("- **{}**: `{}`", row.label, keycaps.join(" + ")));
            entries.push(CheatSheetEntry {
                section,
                label: row.label.clone(),
                keycaps,
            });
        }
        DialogRequest::ShortcutsCheatSheet {
            entries,
            markdown: lines.join("\n"),
        }
    }

    /// Asks the session for `accelerator` on `command` (empty turns it off), then reads the
    /// session again, so a collision the new combination makes shows on the row, and says what
    /// the command has now: the confirmed combination (a refused one is never announced), or
    /// the label and the owner of a row in conflict.
    pub(super) fn set(&mut self, command: &str, accelerator: String) -> Vec<PageEffect> {
        self.state.refused = None;
        let command = command.to_owned();
        let change = shortcut_change(&command, accelerator);
        vec![self.awaiting.ask(change, move |state, _outcome| {
            state.reload();
            state.announcement = state.announce(&command);
            state.rebuild();
            state.announce_empty();
            vec![PageEffect::Realize]
        })]
    }
}
