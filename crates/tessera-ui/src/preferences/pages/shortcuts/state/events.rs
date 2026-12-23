// SPDX-License-Identifier: GPL-3.0-or-later
//! What the reader did on the Shortcuts page.

use super::*;

impl ShortcutsPageState {
    pub(super) fn dispatch(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let Some(message) = self.bindings.0.get(node).cloned() else {
            return Vec::new();
        };
        let press = input == Edit::Press;
        let page = page_id(&self.parent);
        let recorder = |command: &str| super::super::recorder_id(&page, command);
        match message {
            Message::Sheet => {
                if press {
                    return vec![PageEffect::Submit(PreferencesChange::ShowShortcuts)];
                }
            }
            Message::Copy => {
                if press {
                    return vec![PageEffect::Copy(crate::toolkit::input::CopyRequest {
                        text: self.markdown(),
                        confirmation: tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET_COPIED,
                    })];
                }
            }
            Message::Register => {
                if press {
                    return vec![PageEffect::Submit(PreferencesChange::RegisterShortcuts)];
                }
            }
            Message::Filter(filter) => {
                if press {
                    self.state.filter = filter;
                }
            }
            Message::Search => {
                if let Edit::Text(query) = input {
                    self.state.query = query;
                }
            }
            Message::Clear => {
                if press {
                    self.state.query.clear();
                }
            }
            Message::Bases => {
                if press {
                    let fold = super::super::bases_fold(&page);
                    self.state.folds.toggle(&fold.id, fold.open);
                }
            }
            Message::Key(group, key) => return self.on_base(key, group, input),
            Message::Change(command) => {
                if press {
                    self.focus_return = Some(recorder(&command));
                    self.state.recording = Some(command);
                }
            }
            Message::Cancel(command) => {
                if press {
                    self.state.recording = None;
                    if self
                        .state
                        .refused
                        .as_ref()
                        .is_some_and(|(refused, _)| refused == &command)
                    {
                        self.state.refused = None;
                    }
                    self.focus_return = Some(recorder(&command));
                }
            }
            Message::Record(command) => return self.record(node, &command, input),
            Message::Swap(command) => {
                if press {
                    self.focus_return = Some(recorder(&command));
                    return self.swap_internal_collision(&command);
                }
            }
            Message::More(command) => {
                if let Edit::Choice(index) = input
                    && let Some(choice) =
                        self.tree.get(node).and_then(|more| more.options.get(index))
                {
                    let recorder = recorder(&command);
                    let command = command.as_str();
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
            }
        }
        Vec::new()
    }
    fn record(&mut self, node: &NodeId, command: &str, input: Edit) -> Vec<PageEffect> {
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
        match accelerator {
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
        }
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

    fn markdown(&self) -> String {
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
        }
        lines.join("\n")
    }

    /// Asks the session for `accelerator` on `command` (empty turns it off), then reads the
    /// session again, so a collision the new combination makes shows on the row, and says what
    /// the command has now: the confirmed combination (one refused or not saved is never
    /// announced), or the label and the owner of a row in conflict.
    pub(super) fn set(&mut self, command: &str, accelerator: String) -> Vec<PageEffect> {
        self.state.refused = None;
        let command = command.to_owned();
        let change = shortcut_change(&command, accelerator);
        let node = super::super::recorder_id(&page_id(&self.parent), &command);
        let asked = change.clone();
        vec![self.awaiting.ask(change, move |state, outcome| {
            state.unsaved.answered(&node, &asked, &outcome);
            state.reload();
            let saved = !state.unsaved.shown(&node);
            state.announcement = saved.then(|| state.announce(&command)).flatten();
            state.rebuild();
            state.announce_empty();
            vec![PageEffect::Realize]
        })]
    }
}
