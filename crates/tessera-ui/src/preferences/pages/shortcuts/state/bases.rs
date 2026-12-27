// SPDX-License-Identifier: GPL-3.0-or-later
//! Editing the base combinations.

use super::super::base_key_id;
use super::*;
use tessera_i18n::BASE_KEYS;

impl ShortcutsPageState {
    /// One box of a base combination: the whole group goes to the session, unless the group it
    /// would make is refused, which is said under the group.
    pub(super) fn on_base(&mut self, key: usize, group: u8, input: Edit) -> Vec<PageEffect> {
        let Edit::Toggle(on) = input else {
            return Vec::new();
        };
        match base_tick_change(&self.model.shortcuts, group, key, on) {
            Err(error) => {
                self.state.base_refused = Some((group, base_error(group, &error)));
                Vec::new()
            }
            Ok(change) => {
                self.state.base_refused = None;
                let before: Vec<String> = self
                    .rows
                    .iter()
                    .map(|row| row.accelerator.clone())
                    .collect();
                // The boxes of a group set one value: they keep it together.
                let node = base_key_id(&page_id(&self.parent), group, BASE_KEYS[0].0);
                let asked = change.clone();
                vec![self.awaiting.ask(change, move |state, outcome| {
                    state.unsaved.answered(&node, &asked, &outcome);
                    state.reload();
                    if outcome.is_ok() {
                        // Said once the session confirmed it: how many shortcuts the new base
                        // combinations moved, counted on the rows as they are now.
                        let changed = state
                            .rows
                            .iter()
                            .zip(&before)
                            .filter(|(row, was)| row.accelerator != **was)
                            .count();
                        state.announcement = Some(
                            TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASES_SAVED).arg(
                                "count",
                                TextArg::Count(i64::try_from(changed).unwrap_or(i64::MAX)),
                            ),
                        );
                    }
                    state.rebuild();
                    state.announce_empty();
                    vec![PageEffect::Realize]
                })]
            }
        }
    }

    /// The node of the recorder of `command` on the page as it is now; `None` when the page
    /// does not list the command.
    pub fn recorder(&self, command: &str) -> Option<NodeId> {
        self.tree
            .get(&page_id(&self.parent).child("list").keyed("row", command))
            .map(|_| super::super::recorder_id(&page_id(&self.parent), command))
    }
}
