// SPDX-License-Identifier: GPL-3.0-or-later
//! What one agent action changed in the arrangement, and its undo.

use std::collections::BTreeMap;

use tessera_core::commands::Command;
use tessera_core::model::{LayoutAddress, OutputId, Session, SlotLayout};

/// What one agent action changed in the arrangement: the values before it and the ones it left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArrangementSnapshot {
    /// The layout entries the action changed, each on its workspace and monitor: as they were
    /// before the action and as it left them.
    pub entries: BTreeMap<LayoutAddress, (SlotLayout, SlotLayout)>,
    /// What a profile shows on single monitors, where the action changed it: as it was before the
    /// action and as the action left it.
    pub covers: BTreeMap<OutputId, (Option<SlotLayout>, Option<SlotLayout>)>,
    /// The tiling switch, when the action changed it.
    pub tiling_enabled: Option<bool>,
}

impl ArrangementSnapshot {
    /// What differs between `before` and `after` an action.
    #[must_use]
    pub fn of_change(before: Session, after: &Session) -> Self {
        let entries = after
            .layouts()
            .iter()
            .filter(|(slot, entry)| before.layouts().get(slot) != Some(entry))
            .map(|(slot, entry)| (*slot, entry.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(slot, left)| {
                // A slot the action created showed the shared layout until then.
                let previous = before
                    .layouts()
                    .get(&slot)
                    .cloned()
                    .unwrap_or_else(|| before.effective(slot.output));
                (slot, (previous, left))
            })
            .collect();
        let (old, new) = (before.profile_covers(), after.profile_covers());
        let covers = old
            .keys()
            .chain(new.keys())
            .map(|output| {
                (
                    *output,
                    (old.get(output).cloned(), new.get(output).cloned()),
                )
            })
            .filter(|(_, (before, left))| before != left)
            .collect();
        let was_tiling = before.policy.tiling_enabled;
        Self {
            entries,
            covers,
            tiling_enabled: (was_tiling != after.policy.tiling_enabled).then_some(was_tiling),
        }
    }

    /// Save hidden monitors separately so ordinary restore commands still require
    /// an addressable slot. Both the preview and the commit use this partition.
    pub fn restore_hidden(&self, state: &mut Session) {
        if state.policy.arrangement == tessera_core::ArrangementMode::Shared {
            let undone: Vec<_> = self.undone(state).collect();
            for (slot, entry) in undone {
                if slot.output.is_some() {
                    state.store_layout(slot.workspace, slot.output, entry);
                }
            }
            for (output, (before, left)) in &self.covers {
                if state.profile_covers().get(output) == left.as_ref() {
                    state.restore_profile_cover(*output, before.clone());
                }
            }
        }
    }

    /// The entries the undo puts in `now`: a value that somebody changed after the action stays.
    pub fn undone(&self, now: &Session) -> impl Iterator<Item = (LayoutAddress, SlotLayout)> {
        self.entries.iter().filter_map(|(slot, (before, left))| {
            Some((*slot, undone(now.layouts().get(slot)?, before, left)))
        })
    }

    /// Whether the undo leaves something in `now` that was changed after the action, on a monitor
    /// or a workspace that the action changed.
    #[must_use]
    pub fn keeps_later_changes(&self, now: &Session) -> bool {
        // Another layout there is one of another profile, which is no change of an arrangement.
        let cover_changed = self.covers.iter().any(|(output, (_, left))| {
            now.profile_covers()
                .get(output)
                .zip(left.as_ref())
                .is_some_and(|(now, left)| now.layout() == left.layout() && now != left)
        });
        cover_changed
            || self.undone(now).any(|(slot, entry)| {
                let before = &self.entries[&slot].0;
                if entry.shows_profile_layout() && before.shows_profile_layout() {
                    return entry != *before;
                }
                // A profile that switched since is no change of an arrangement.
                before.clone().with_user(entry.user().clone()) != *before
            })
    }

    /// The commands that undo the visible part of the action in `now`.
    #[must_use]
    pub fn commands(&self, now: &Session) -> Vec<Command> {
        let entries = self
            .undone(now)
            .filter(|(slot, _)| {
                slot.output.is_none()
                    || now.policy.arrangement != tessera_core::ArrangementMode::Shared
            })
            .map(|(slot, entry)| Command::RestoreSlot {
                workspace: slot.workspace,
                output: slot.output,
                entry,
            });
        let tiling = self
            .tiling_enabled
            .filter(|value| *value != now.policy.tiling_enabled)
            .map(|enabled| {
                if enabled {
                    Command::EnableTiling
                } else {
                    Command::DisableTiling
                }
            });
        entries.chain(tiling).collect()
    }
}

/// `now` without what an action changed, in the entry of the user and in the layout of the profile
/// over it. A profile that began or ended after the action stays as it is now.
fn undone(now: &SlotLayout, before: &SlotLayout, left: &SlotLayout) -> SlotLayout {
    let user = undone_values(now.user(), before.user(), left.user());
    if now.shows_profile_layout() {
        let shown = if left.shows_profile_layout() {
            undone_values(now, before, left)
        } else {
            now.clone()
        };
        return shown.with_user(user);
    }
    // The action took the layout of the profile away, and nobody chose another one since.
    let picked_since = (now.layout(), now.custom_key()) != (left.layout(), left.custom_key());
    let base = if now.is_over_profile() && before.shows_profile_layout() && !picked_since {
        before
    } else {
        now
    };
    base.clone().with_user(user)
}

/// Every value that still is as the action `left` it gets back the one from `before`.
fn undone_values(now: &SlotLayout, before: &SlotLayout, left: &SlotLayout) -> SlotLayout {
    // One pick sets the layout and the custom choice, so they go back together.
    let picked_since = (now.layout(), now.custom_key()) != (left.layout(), left.custom_key());
    let mut entry = if picked_since { now } else { before }.clone();
    entry.options = now.options;
    let (options, before, set) = (&mut entry.options, before.options, left.options);
    // Each layout has its own ratio: under another layout this is not the action's.
    if now.layout() == left.layout() {
        put_back(
            &mut options.main_pane_ratio,
            before.main_pane_ratio,
            set.main_pane_ratio,
        );
    }
    put_back(
        &mut options.main_pane_count,
        before.main_pane_count,
        set.main_pane_count,
    );
    put_back(&mut options.margins, before.margins, set.margins);
    entry
}

/// Sets `value` back to `before` when it still is as the action `left` it.
fn put_back<T: PartialEq>(value: &mut T, before: T, left: T) {
    if *value == left {
        *value = before;
    }
}
