// SPDX-License-Identifier: GPL-3.0-or-later
//! What a successful command did: its effects and which saved parts of the state it changed.

use super::Effect;
use crate::model::Session;

/// Saved portions of a successful transition.
#[derive(Debug, Default, PartialEq)]
pub struct Changed {
    pub policy: bool,
    pub layouts: bool,
    pub presets: bool,
    pub splits: bool,
    pub workspaces: std::collections::BTreeSet<crate::WorkspaceId>,
}

/// Effects and state differences produced together.
#[derive(Debug, PartialEq)]
pub struct Applied {
    pub effects: Vec<Effect>,
    pub changed: Changed,
}

impl Applied {
    /// Compare extension transitions by the same rules as native commands.
    pub fn between(before: &Session, after: &Session, effects: Vec<Effect>) -> Self {
        let mut changed = Changed {
            policy: before.policy != after.policy,
            presets: before.presets != after.presets,
            layouts: before.global_remembered_layouts != after.global_remembered_layouts,
            ..Changed::default()
        };
        for slot in before.layouts.keys().chain(after.layouts.keys()) {
            // Switching to independent mode seeds missing monitors from the shared
            // slot. These are defaults, not choices to restore at the next start.
            if before.policy.arrangement != after.policy.arrangement
                && slot.output.is_some()
                && !before.layouts.contains_key(slot)
                && after.layouts.get(slot).is_some_and(|entry| {
                    let shared = before.effective(None);
                    entry.layout() == shared.layout() && entry.options == shared.options
                })
            {
                continue;
            }
            if before.layouts.get(slot) != after.layouts.get(slot) {
                changed.layouts = true;
                changed
                    .workspaces
                    .insert(slot.workspace.unwrap_or(after.workspace));
            }
        }
        for key in before.areas.keys().chain(after.areas.keys()) {
            let splits =
                |area: &&crate::model::Area| !area.weights.is_empty() || area.bsp.is_some();
            if before
                .areas
                .get(key)
                .filter(splits)
                .map(|a| (&a.weights, &a.bsp))
                != after
                    .areas
                    .get(key)
                    .filter(splits)
                    .map(|a| (&a.weights, &a.bsp))
            {
                changed.splits = true;
                changed.workspaces.insert(key.0);
            }
        }
        Self { effects, changed }
    }
}
