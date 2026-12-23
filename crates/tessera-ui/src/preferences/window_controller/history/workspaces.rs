// SPDX-License-Identifier: GPL-3.0-or-later
//! Reconcile directly with the latest complete model, even across missed updates.
use super::*;
use std::collections::BTreeMap;

pub(super) struct Retry {
    pub(super) original: C,
    pub(super) target: Option<(u32, Setting)>,
}

struct Moves {
    numbers: BTreeMap<u32, u32>,
    local: bool,
}

impl Moves {
    fn number(&self, number: &mut u32) -> bool {
        let Some(&new) = self.numbers.get(number) else {
            return false;
        };
        *number = new;
        true
    }

    fn key(&self, key: &mut Setting, alive: bool) -> bool {
        match key {
            Setting::Area(w, _) => self.number(w),
            Setting::Assignment(row) => self.number(&mut row.workspace),
            _ => alive || !key.is_of_the_area_in_use(),
        }
    }

    fn change(&self, change: &mut C) -> bool {
        match change {
            C::SetWorkspaceLayout { workspace, .. }
            | C::SetWorkspaceOutputLayout { workspace, .. } => self.number(workspace),
            C::OnOutput { change, .. } => self.change(change),
            _ => true,
        }
    }

    fn delta(&self, d: &mut Delta, alive: bool) -> bool {
        self.key(&mut d.key, alive) && self.change(&mut d.before) && self.change(&mut d.after)
    }

    fn area(&self, area: &mut u32) -> bool {
        self.number(area) || !self.local
    }

    fn step(&self, step: &mut Step) -> bool {
        let alive = self.area(&mut step.area);
        step.edits.retain_mut(|d| self.delta(d, alive));
        alive
    }
}

impl History {
    pub(in crate::preferences::window_controller) fn follow(&mut self, m: &Model) {
        if m.workspace_layout_rows.is_empty()
            || m.workspace_identities.is_empty()
            || self.identities == m.workspace_identities
        {
            return;
        }
        let old = std::mem::replace(&mut self.identities, m.workspace_identities.clone());
        if old.is_empty() {
            return;
        }
        let now: BTreeMap<_, _> = self.identities.iter().map(|(&n, &id)| (id, n)).collect();
        let moves = Moves {
            numbers: old
                .into_iter()
                .filter_map(|(n, id)| Some((n, *now.get(&id)?)))
                .collect(),
            local: m.per_workspace_layouts,
        };
        self.steps.retain_mut(|step| {
            moves.step(step);
            !step.edits.is_empty()
        });
        for p in &mut self.pending {
            let alive = moves.area(&mut p.area);
            if moves.change(&mut p.sent) {
                p.before
                    .retain_mut(|(key, c)| moves.key(key, alive) && moves.change(c));
            } else {
                p.before.clear();
            }
        }
        if let Some(batch) = &mut self.batch {
            let alive = moves.step(&mut batch.step);
            batch.queue.retain_mut(|d| moves.delta(d, alive));
            batch.failed.retain_mut(|d| moves.delta(d, alive));
            if batch
                .current
                .as_mut()
                .is_some_and(|d| !moves.delta(d, alive))
            {
                batch.current = None;
            }
        }
        if let Some(area) = &mut self.preview_area {
            let alive = moves.area(area);
            self.preview.retain_mut(|d| moves.delta(d, alive));
        }
        for retry in &mut self.retry {
            if let Some((area, key)) = &mut retry.target
                && !moves.key(key, moves.area(area))
            {
                retry.target = None;
            }
        }
    }

    pub(super) fn unknown(&self, m: &Model, edits: &[Delta]) -> bool {
        m.workspace_layout_rows.is_empty()
            && edits.iter().any(|d| {
                matches!(d.key, Setting::Area(..) | Setting::Assignment(_))
                    || (!self.identities.is_empty()
                        && m.per_workspace_layouts
                        && d.key.is_of_the_area_in_use())
            })
    }
}

impl WindowController {
    pub(super) fn needs_other_area<'a>(
        model: &Model,
        area: u32,
        mut edits: impl Iterator<Item = &'a Delta>,
    ) -> bool {
        model.per_workspace_layouts
            && model.active_workspace != area
            && edits.any(|d| d.key.is_of_the_area_in_use())
    }

    pub(super) fn defer_undo(&mut self, step: Step, model: &Model) -> bool {
        // Inactive workspaces still have rows. A removed one's number may be reused.
        if !model.workspace_layout_rows.is_empty()
            && !model
                .workspace_layout_rows
                .iter()
                .any(|row| row.workspace == step.area)
        {
            return false;
        }
        let area = model.workspace_name(&self.localizer, step.area);
        self.history.steps.push(step);
        self.notices.borrow_mut().say(
            Level::Info,
            TextRef::new(UI_SETTING_UNDO_IN_AREA).arg("area", TextArg::Data(area)),
        );
        true
    }

    pub(in crate::preferences::window_controller) fn retry_history(
        &mut self,
        change: C,
        host: &mut dyn WindowHost,
    ) {
        if let Some(model) = self.snapshot() {
            self.history.follow(&model);
        }
        let Some(retry) = self
            .history
            .retry
            .iter()
            .find(|r| same_target(&r.original, &change))
        else {
            self.dispatch(WindowInput::Submit(change), host);
            return;
        };
        let Some((area, key)) = &retry.target else {
            return;
        };
        let step = self.history.steps.iter().rposition(|step| {
            (!key.is_of_the_area_in_use() || step.area == *area)
                && step.edits.iter().any(|d| &d.key == key)
        });
        if let Some(at) = step.filter(|_| self.available()) {
            let step = self.history.steps.remove(at);
            self.history.steps.push(step);
            self.history.join = None;
            self.undo_step(host);
        }
    }
}
