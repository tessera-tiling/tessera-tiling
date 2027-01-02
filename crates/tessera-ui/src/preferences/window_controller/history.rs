// SPDX-License-Identifier: GPL-3.0-or-later
//! Only confirmed session values enter the window's history. A batch sends
//! one write at a time so a refusal cannot consume the remaining inverses.
use super::values::{Delta, Setting, same_target, settings_of};
use super::*;
use crate::preferences::{ArrangementChoice, PreferencesChange as C, PreferencesModel as Model};
use crate::toolkit::component::{NodeKind, TextArg};
use tessera_i18n::ids::*;

mod workspaces;

struct Step {
    page: SectionId,
    /// The area in use when the change was made.
    area: u32,
    focus: Option<NodeId>,
    edits: Vec<Delta>,
    restored: bool,
}
struct Pending {
    sent: C,
    id: TimerId,
    page: SectionId,
    area: u32,
    focus: Option<NodeId>,
    before: Vec<(Setting, C)>,
}
struct Batch {
    undo: bool,
    step: Step,
    queue: VecDeque<Delta>,
    current: Option<Delta>,
    failed: Vec<Delta>,
}
#[derive(Default)]
pub(super) struct History {
    steps: Vec<Step>,
    pending: Vec<Pending>,
    pub(super) join: Option<TimerId>,
    batch: Option<Batch>,
    /// The undos the session could not write, each still a step.
    retry: Vec<workspaces::Retry>,
    identities: std::collections::BTreeMap<u32, u64>,
    pub(super) preview_area: Option<u32>,
    pub(super) preview: Vec<Delta>,
    button: Option<NodeId>,
    /// The undo key was pressed away from the button of the message.
    by_key: bool,
}

/// When a change of a batch is sent. The size of the margins also writes their switch, and the
/// layout of one monitor also selects the arrangement per monitor.
fn turn(d: &Delta) -> u8 {
    match d.before {
        C::SetArrangement(ArrangementChoice::IndependentPerOutput) => 0,
        C::SetWindowMargins(_) | C::SetArrangement(_) => 2,
        _ => 1,
    }
}

impl WindowController {
    pub(super) fn snapshot(&self) -> Option<Model> {
        self.pages.as_ref()?.snapshot()
    }
    pub(super) fn capture(&mut self, id: TimerId, c: &C) {
        let Some(m) = self.snapshot() else { return };
        self.history.follow(&m);
        let before = settings_of(c, &m)
            .into_iter()
            .filter_map(|key| Some((key.clone(), key.value_of(&m)?)))
            .collect::<Vec<_>>();
        if !before.is_empty() {
            self.history.pending.push(Pending {
                sent: c.clone(),
                id,
                page: self.shown(),
                area: m.active_workspace,
                focus: self.editing.clone(),
                before,
            });
        }
    }
    pub(super) fn accept(&mut self, id: TimerId, c: &C, ok: bool, host: &mut dyn WindowHost) {
        let Some(at) = self.history.pending.iter().position(|p| p.id == id) else {
            return;
        };
        let Some(model) = self.snapshot() else {
            self.history.pending.remove(at);
            return;
        };
        self.history.follow(&model);
        let pending = self.history.pending.remove(at);
        self.history
            .retry
            .retain(|undo| !same_target(&undo.original, c));
        let original = c;
        let c = &pending.sent;
        let mut edits: Vec<_> = pending
            .before
            .into_iter()
            .filter_map(|(key, before)| {
                if key.is_of_the_area_in_use()
                    && model.per_workspace_layouts
                    && pending.area != model.active_workspace
                {
                    return None;
                }
                let after = key.value_of(&model)?;
                // The echoed snapshot can already include a later writer's value.
                if std::mem::discriminant(c) == std::mem::discriminant(&after) && c != &after {
                    return None;
                }
                if let (Setting::Keys(Some(name)), C::SetBindings(old), C::SetBindings(current)) =
                    (&key, &before, &after)
                {
                    let mut owned = old.clone();
                    match name.as_str() {
                        "mod1" => owned.mod1.clone_from(&current.mod1),
                        "mod2" => owned.mod2.clone_from(&current.mod2),
                        "mod3" => owned.mod3.clone_from(&current.mod3),
                        "mod4" => owned.mod4.clone_from(&current.mod4),
                        _ => {
                            if let Some(v) = current.commands.get(name) {
                                owned.commands.insert(name.clone(), v.clone());
                            } else {
                                owned.commands.remove(name);
                            }
                        }
                    }
                    return (owned != *old).then_some(Delta {
                        key,
                        before,
                        after: C::SetBindings(owned),
                    });
                }
                (before != after).then_some(Delta { key, before, after })
            })
            .collect();
        if let Some(batch) = self.history.batch.as_mut() {
            // The layout of a workspace also writes the ones of its monitors, which wait their turn.
            for edit in &edits {
                if let Some(waiting) = batch.queue.iter_mut().find(|d| d.key == edit.key) {
                    waiting.after.clone_from(&edit.after);
                }
            }
            if batch.current.is_none() && !ok {
                // A rejected request can still be offered by the failure banner.
                self.history.retry.push(workspaces::Retry {
                    original: original.clone(),
                    target: None,
                });
            }
            if let Some(delta) = batch.current.take() {
                // Arranging windows can fail after the inverse was saved.
                let saved_undo = batch.undo
                    && !Self::needs_other_area(&model, pending.area, std::iter::once(&delta))
                    && delta.key.value_of(&model).as_ref() == Some(c);
                if !ok && !saved_undo {
                    if batch.undo {
                        self.history.retry.push(workspaces::Retry {
                            original: original.clone(),
                            target: Some((pending.area, delta.key.clone())),
                        });
                    }
                    batch.failed.push(delta);
                }
                // A value that was saved before the failure is part of the restore.
                if !batch.undo {
                    for edit in edits.drain(..) {
                        if let Some(previous) =
                            batch.step.edits.iter_mut().find(|e| e.key == edit.key)
                        {
                            previous.after = edit.after;
                        } else {
                            batch.step.edits.push(edit);
                        }
                    }
                    batch.step.edits.retain(|e| e.before != e.after);
                }
            }
            self.refresh_history(host);
            self.advance(host);
            return;
        }
        // A change that failed after it was saved is a step too: the values say what it left.
        if edits.is_empty() {
            return;
        }
        let mut step = Step {
            page: pending.page,
            area: pending.area,
            focus: pending.focus,
            edits,
            restored: false,
        };
        if self.history.join.is_some()
            && self.history.steps.last().is_some_and(|top| {
                !top.restored
                    && top.area == step.area
                    && top
                        .edits
                        .first()
                        .zip(step.edits.first())
                        .is_some_and(|(a, b)| a.key == b.key && a.after == b.before)
            })
        {
            let mut old = self.history.steps.pop().expect("joining the last edit");
            for e in step.edits {
                if let Some(previous) = old.edits.iter_mut().find(|p| p.key == e.key) {
                    previous.after = e.after;
                } else {
                    old.edits.push(e);
                }
            }
            old.edits.retain(|e| e.before != e.after);
            step = old;
        }
        self.history.join = None;
        if step.edits.is_empty() {
            if ok {
                self.notices
                    .borrow_mut()
                    .say(Level::Info, TextRef::new(UI_FEEDBACK_RETRY_SAVED));
            }
            return;
        }
        let next = self.next_timer();
        self.history.join = Some(next);
        host.apply(WindowCommand::ArmTimer(next, Duration::from_secs(1)));
        self.record_step(step, ok, host);
    }
    fn refresh_history(&mut self, host: &mut dyn WindowHost) {
        let effects = self.with_page(|page| page.session_changed());
        self.run(effects, host);
        for page in &mut self.left {
            page.session_changed();
        }
    }
    fn record_step(&mut self, step: Step, say: bool, host: &mut dyn WindowHost) {
        if self.page_action().is_some() {
            let effects = self.with_page(|page| page.expire_toast());
            self.run(effects, host);
            self.page_toast = None;
        }
        for page in &mut self.left {
            page.expire_toast();
        }
        self.history.button = None;
        if say {
            let text = if step.restored {
                restore::restored(step.page, step.edits.len())
            } else {
                restore::description(
                    &step.edits[0],
                    &self.localizer,
                    None,
                    &self.snapshot().expect("a recorded edit has a session"),
                )
            };
            self.notices.borrow_mut().offer_undo(text);
            let button = self
                .notices()
                .toast()
                .and_then(|t| t.children.first().map(|b| b.id.clone()));
            self.history.button = button;
        } else {
            // The failure shows in the band; the notice before it would undo another change.
            self.toast = None;
            self.notices.borrow_mut().expire();
            host.apply(WindowCommand::HideToast);
        }
        self.history.steps.push(step);
    }
    pub(super) fn page_action(&self) -> Option<NodeId> {
        self.page()?
            .tree()
            .nodes()
            .find(|n| n.kind == NodeKind::Toast && !n.children.is_empty())
            .and_then(|n| n.children.first())
            .map(|n| n.id.clone())
    }
    fn available(&self) -> bool {
        self.open
            && !self.phase.sheet_open()
            && self.questions.is_empty()
            && self.waiting.is_empty()
            && self.history.batch.is_none()
    }
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.available() && (self.page_action().is_some() || !self.history.steps.is_empty())
    }
    /// Translate a native action's hover or keyboard focus into a hold on its own notice.
    #[must_use]
    pub fn hold_action(&self, node: &NodeId, held: bool) -> Option<WindowInput> {
        if self.history.button.as_ref() == Some(node) {
            let notice = self.notices().toast()?;
            return notice
                .children
                .iter()
                .any(|child| &child.id == node)
                .then_some(WindowInput::ToastHeld {
                    toast: notice.id,
                    held,
                });
        }
        let toast = self.page_toast_id()?;
        (self.page_action().as_ref() == Some(node))
            .then_some(WindowInput::PageToastHeld { toast, held })
    }

    pub(super) fn undo_button_focused(&self) -> bool {
        self.focus.as_ref().is_some_and(|node| {
            self.history.button.as_ref() == Some(node) && self.notice_has_action(node)
        })
    }

    fn notice_has_action(&self, node: &NodeId) -> bool {
        self.notices()
            .toast()
            .is_some_and(|t| t.children.iter().any(|b| b.id == *node))
    }

    pub(super) fn history_press(&mut self, node: &NodeId, host: &mut dyn WindowHost) -> bool {
        if self.history.button.as_ref() == Some(node) {
            if self.notice_has_action(node) {
                self.undo(false, host);
            }
            return true;
        }
        if node.name() != Some(super::restore::RESTORE_BUTTON) {
            return false;
        }
        let page = self.finished_page();
        let Some(button) = page.as_ref().and_then(|page| page.get(node)) else {
            return false;
        };
        if button.enabled && self.available() {
            self.ask_restore(node, host);
        }
        true
    }
    pub(super) fn undo(&mut self, by_key: bool, host: &mut dyn WindowHost) {
        if !self.available() {
            return;
        }
        self.history.by_key = by_key;
        self.history.join = None;
        if let Some(node) = self.page_action() {
            self.edit(&node, Edit::Press, host);
            return;
        }
        self.undo_step(host);
    }
    fn undo_step(&mut self, host: &mut dyn WindowHost) {
        let Some(model) = self.snapshot() else { return };
        self.history.follow(&model);
        if model.pending_reload {
            self.notices
                .borrow_mut()
                .say(Level::Info, TextRef::new(UI_SETTING_STALE));
            return;
        }
        while let Some(step) = self.history.steps.pop() {
            if self.history.unknown(&model, &step.edits) {
                self.history.steps.push(step);
                self.notices
                    .borrow_mut()
                    .say(Level::Info, TextRef::new(UI_SETTING_STALE));
                return;
            }
            // Keep a mixed step intact until its area is visible.
            if Self::needs_other_area(&model, step.area, step.edits.iter()) {
                if self.defer_undo(step, &model) {
                    return;
                }
                continue;
            }
            let mut queue: VecDeque<_> = step
                .edits
                .iter()
                .filter(|d| {
                    // The gap setter also writes the switch.
                    if let C::SetMargins(sent) = &d.after
                        && model.general.window_margins != (sent.top > 0)
                    {
                        return false;
                    }
                    d.inverse(&model).is_some()
                })
                .cloned()
                .collect();
            // Report only values that this undo can still change.
            let mut step = step;
            if !queue.is_empty() {
                step.edits = queue.iter().cloned().collect();
                queue.make_contiguous().sort_by_key(turn);
            }
            if queue.is_empty() {
                if step.edits.iter().all(|d| {
                    matches!(d.key, Setting::Floating(_) | Setting::Assignment(_))
                        && d.key.value_of(&model).is_none()
                }) {
                    continue;
                }
                self.notices
                    .borrow_mut()
                    .say(Level::Info, TextRef::new(UI_SETTING_STALE));
                return;
            }
            self.history.batch = Some(Batch {
                undo: true,
                queue,
                step,
                current: None,
                failed: vec![],
            });
            self.advance(host);
            return;
        }
        self.notices
            .borrow_mut()
            .say(Level::Info, TextRef::new(UI_SETTING_EMPTY));
    }
    pub(super) fn begin_restore(&mut self, host: &mut dyn WindowHost) {
        let Some(model) = self.snapshot() else { return };
        self.history.follow(&model);
        let area = self
            .history
            .preview_area
            .take()
            .unwrap_or(model.active_workspace);
        self.history.join = None;
        let step = Step {
            page: self.shown(),
            area,
            focus: None,
            edits: vec![],
            restored: true,
        };
        let mut preview = std::mem::take(&mut self.history.preview);
        preview.sort_by_key(turn);
        let queue = preview.into();
        self.history.batch = Some(Batch {
            undo: false,
            step,
            queue,
            current: None,
            failed: vec![],
        });
        self.advance(host);
    }
    fn advance(&mut self, host: &mut dyn WindowHost) {
        let Some(model) = self.snapshot() else { return };
        self.history.follow(&model);
        let Some(mut batch) = self.history.batch.take() else {
            return;
        };
        if model.pending_reload
            || self.history.unknown(&model, batch.queue.make_contiguous())
            || (!batch.undo && Self::needs_other_area(&model, batch.step.area, batch.queue.iter()))
        {
            if batch.undo {
                batch.step.edits = batch.failed;
                batch.step.edits.extend(batch.queue);
            }
            if !batch.step.edits.is_empty() {
                self.history.steps.push(batch.step);
            }
            self.notices
                .borrow_mut()
                .say(Level::Info, TextRef::new(UI_SETTING_STALE));
            return;
        }
        // Each answer can bring a new workspace. Never replay completed writes.
        if batch.undo && Self::needs_other_area(&model, batch.step.area, batch.queue.iter()) {
            batch.step.edits = batch.failed;
            batch.step.edits.extend(batch.queue);
            if !self.defer_undo(batch.step, &model) {
                // This press already sent a write. Leave older steps for the next Undo.
                self.notices
                    .borrow_mut()
                    .say(Level::Info, TextRef::new(UI_SETTING_STALE));
            }
            return;
        }
        while let Some(delta) = batch.queue.pop_front() {
            if let Some(change) = delta.inverse(&model) {
                if let C::SetMargins(gap) = &change {
                    let switch = Setting::Control(ControlId::OuterMargins);
                    let wanted = batch
                        .queue
                        .iter()
                        .find(|d| {
                            d.key == switch
                                && d.after == C::SetWindowMargins(model.general.window_margins)
                        })
                        .map_or(C::SetWindowMargins(model.general.window_margins), |d| {
                            d.before.clone()
                        });
                    batch.queue.retain(|d| d.key != switch);
                    let implicit = C::SetWindowMargins(gap.top > 0);
                    if wanted != implicit {
                        batch.queue.push_front(Delta {
                            key: switch,
                            before: wanted,
                            after: implicit,
                        });
                    }
                }
                batch.current = Some(delta);
                self.history.batch = Some(batch);
                self.dispatch(WindowInput::Submit(change), host);
                return;
            }
        }
        let mut step = batch.step;
        if !batch.undo {
            if !step.edits.is_empty() {
                self.record_step(step, batch.failed.is_empty(), host);
            }
        } else if !batch.failed.is_empty() {
            step.edits = batch.failed;
            self.history.steps.push(step);
        } else if !step.edits.is_empty() {
            let away = if step.page == self.shown() {
                String::new()
            } else {
                format!(" ({})", step.page.title(&self.localizer))
            };
            let text =
                if step.restored {
                    TextRef::lines(step.edits.iter().map(|d| {
                        restore::description(d, &self.localizer, Some(away.clone()), &model)
                    }))
                } else {
                    restore::description(&step.edits[0], &self.localizer, Some(away), &model)
                };
            self.notices.borrow_mut().say(Level::Info, text);
            if let Some(focus) = step.focus
                && self
                    .page()
                    .and_then(|p| p.tree().get(&focus))
                    .is_some_and(|n| {
                        match n.kind {
                            NodeKind::Switch | NodeKind::Button | NodeKind::Choice => true,
                            // A text field keeps the undo key: the next press would end there.
                            NodeKind::Number => !self.history.by_key,
                            _ => false,
                        }
                    })
            {
                self.focus = Some(focus.clone());
                host.apply(WindowCommand::Focus(focus));
            }
        }
    }
    pub(super) fn hold_window_toast(
        &mut self,
        node: &NodeId,
        held: bool,
        host: &mut dyn WindowHost,
    ) {
        let Some(toast) = self.notices().toast().filter(|t| &t.id == node) else {
            return;
        };
        if held {
            self.toast = None;
        } else if self.toast.is_none() {
            let id = self.next_timer();
            self.toast = Some(id);
            host.apply(WindowCommand::ArmTimer(id, lifetime(&toast)));
        }
    }
}

#[cfg(test)]
mod rare_undo;
