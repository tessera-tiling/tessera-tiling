// SPDX-License-Identifier: GPL-3.0-or-later
//! What a screen reader hears after an input on the Shortcuts page.

use super::*;

impl ShortcutsPageState {
    /// An input that leaves the page without a command says the two texts of the empty group:
    /// the title of the group and its hint, as two sentences.
    pub(super) fn announce_empty(&mut self) {
        let Some(saying) = self.empty_saying() else {
            return;
        };
        self.announcement = Some(saying);
    }

    /// The one catalog message spoken when the shortcuts page has no results.
    pub(super) fn empty_saying(&self) -> Option<TextRef> {
        self.tree
            .get(&page_id(&self.parent).child("empty"))
            .map(|_| TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_EMPTY_ANNOUNCEMENT))
    }

    pub(super) fn announce(&self, command: &str) -> Option<TextRef> {
        let row = self.rows.iter().find(|row| row.command == command)?;
        if let Some(owner) = &row.conflict {
            return Some(
                TextRef::new(tessera_i18n::ids::UI_ABOUT_WARNING_SHORTCUT)
                    .arg("action", TextArg::Data(row.label.clone()))
                    .arg("owner", TextArg::Data(owner.clone())),
            );
        }
        let action = TextArg::Text(command_text(command));
        Some(if row.accelerator.is_empty() {
            TextRef::new(tessera_i18n::ids::UI_SHORTCUT_ANNOUNCE_DISABLED).arg("action", action)
        } else {
            let combination = combination_label(&row.accelerator, &self.localizer)
                .unwrap_or_else(|| row.accelerator.clone());
            TextRef::new(tessera_i18n::ids::UI_SHORTCUT_ANNOUNCE_SET)
                .arg("action", action)
                .arg("combination", TextArg::Data(combination))
        })
    }

    /// The name a screen reader speaks for the shortcut the recorder `node` records: the name
    /// of the command in the page's language. `None` when the node records no command of the
    /// page. The core decides it: a library reads the name and never works it out from the
    /// node id.
    pub fn spoken_name(&self, node: &NodeId) -> Option<String> {
        let command = node.key("row")?;
        self.rows
            .iter()
            .find(|row| row.command == command)
            .map(|row| row.label.clone())
    }

    /// What the model says about the combination of the shortcut row `command`, as it says
    /// it; empty when nothing collides (or for another command).
    pub fn conflict_text(&self, command: &str) -> String {
        self.rows
            .iter()
            .find(|row| row.command == command)
            .and_then(|row| row.conflict.as_deref())
            .map_or_else(String::new, |text| {
                if text.is_empty() {
                    return self
                        .localizer
                        .text("ui-shortcut-collision-occupied-unknown");
                }
                // The model words the line; wrapping it again doubled the sentence.
                text.to_owned()
            })
    }
}
