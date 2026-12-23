// SPDX-License-Identifier: GPL-3.0-or-later
//! One-off restore orders and the private mirror used across process lifetimes.
use super::*;
use std::time::{Duration, Instant};
use tessera_config::first_frames::{self, Entry};
use tessera_core::conciliation::OrderWait;
use tessera_core::observed::{Window, matching_frame};
use tessera_ui::hud::{HudNotice, RestoreOutcome};

#[derive(Default)]
pub(super) struct Recovery {
    path: Option<PathBuf>,
    waiting: Vec<Entry>,
    /// What the file holds; `None` after a read that failed, because then nobody knows.
    written: Option<Vec<Entry>>,
    /// The frame a window had before its put-back order, and the one it is ordered to.
    pub(super) watches: HashMap<WindowId, (Rect, Rect)>,
    pub(super) due: Option<Instant>,
    warned: bool,
}

impl Recovery {
    pub(super) fn load(path: Option<PathBuf>) -> Self {
        let read = path.as_deref().map(first_frames::load).transpose();
        let written = read
            .map(Option::unwrap_or_default)
            .inspect_err(|error| tracing::warn!(%error, "first-frames.json"))
            .ok();
        Self {
            path,
            waiting: written.clone().unwrap_or_default(),
            written,
            ..Self::default()
        }
    }

    /// Gives `window` what an earlier run knew of it: the choice of the user, and the frame it had
    /// before that run arranged it. The answer is its size before that run tiled it.
    pub(super) fn claim(&mut self, window: &mut Window) -> Option<(u32, u32)> {
        let i = matching_frame(
            &window.observed.identity.class,
            window.observed.frame?,
            self.waiting.iter().map(|e| (e.class.as_str(), e.last)),
        )?;
        let entry = self.waiting.remove(i);
        if let Some(floating) = entry.user_float {
            window.model.set_user_float(floating);
        }
        window.model.initial = Some(entry.first);
        entry.own_size
    }

    pub(super) fn flush(&mut self, state: &Session, now: Instant, force: bool) {
        self.write(state, now, force, &HashMap::new());
    }

    /// `left` is where a window stands, or goes, when that is newer than the last observation.
    fn write(
        &mut self,
        state: &Session,
        now: Instant,
        force: bool,
        left: &HashMap<WindowId, Rect>,
    ) {
        let Some(path) = &self.path else { return };
        let active: Vec<_> = state
            .windows
            .values()
            .filter_map(|w| {
                let class = &w.observed.identity.class;
                if class.is_empty() {
                    return None;
                }
                Some(Entry {
                    first: w.model.initial?,
                    last: left.get(&w.id()).copied().or(w.observed.frame)?,
                    class: class.to_string(),
                    user_float: w.model.user_float(),
                    own_size: state.frozen_natural_size(w.id()),
                })
            })
            .take(first_frames::LIMIT)
            .collect();
        let excess = (active.len() + self.waiting.len()).saturating_sub(first_frames::LIMIT);
        self.waiting.drain(..excess);
        let mut rows = self.waiting.clone();
        rows.extend(active);
        // A file that could not be read stays as evidence until there is something to write.
        let unread = self.written.is_none() && rows.is_empty() && !force;
        if unread || self.written.as_ref() == Some(&rows) {
            self.due = None;
            return;
        }
        if !force
            && !rows.is_empty()
            && now
                < *self
                    .due
                    .get_or_insert(now + tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY)
        {
            return;
        }
        self.due = None;
        match first_frames::save(path, &rows) {
            Ok(()) => self.written = Some(rows),
            Err(error) => {
                if !self.warned {
                    tracing::warn!(%error,"first-frames.json");
                    self.warned = true;
                }
            }
        }
    }
}

impl App {
    /// Writes the record for a run that follows at once and finds the windows by their frames. The
    /// windows are read once more, because the last moves may not have been observed yet. Nothing
    /// is waited for: a window that has not moved yet is recorded where it was sent.
    pub(super) fn record_for_relaunch(&mut self) {
        let now = self.clock.now();
        let snapshot = self.backend.snapshot().ok();
        let sent: HashMap<WindowId, Rect> = self
            .frames
            .conciliator
            .orders_view(now)
            .into_iter()
            .filter(|view| matches!(view.wait, OrderWait::Running { .. }))
            .filter_map(|view| match view.order {
                Order::Frame(target) => Some((view.window, target)),
                _ => None,
            })
            .collect();
        let left = self
            .state
            .windows
            .values()
            .filter_map(|window| {
                let id = window.id();
                let shown = snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.window(id))
                    .map(|info| info.frame);
                let moved = shown.filter(|frame| window.observed.frame != Some(*frame));
                Some((id, moved.or(sent.get(&id).copied()).or(shown)?))
            })
            .collect();
        self.recovery.write(&self.state, now, true, &left);
    }

    pub(super) fn record_move(&mut self, id: WindowId) {
        self.withdraw_restore(id);
        self.state.record_first_frame(id);
    }

    /// Ends a put-back order of `id` that still runs, because another place is right for it now.
    pub(super) fn withdraw_restore(&mut self, id: WindowId) {
        if let Some((_, target)) = self.recovery.watches.remove(&id) {
            self.frames.conciliator.withdraw(id, Order::Frame(target));
        }
    }

    pub(super) fn finish_restores(&mut self) {
        self.recovery.watches.retain(|&id, &mut (old, target)| {
            let Some(w) = self.state.window_mut(id) else {
                return false;
            };
            if self
                .frames
                .conciliator
                .generation(id, &Order::Frame(target))
                .is_some()
            {
                return true;
            }
            // A window that ignored the order still shows the old frame. The watch stays, so a
            // place the user gives it later is seen as theirs.
            let moved = w
                .observed
                .frame
                .is_some_and(|actual| actual == target || actual != old);
            if moved {
                w.model.initial = None;
            }
            !moved
        });
    }

    pub(super) fn restore_notice(&mut self, outcome: Option<RestoreOutcome>) {
        self.push_feedback(HudNotice::restored(outcome, &self.localizer));
    }

    pub(super) fn restore_initial_geometry(
        &mut self,
        quitting: bool,
    ) -> Result<Option<RestoreOutcome>, AppError> {
        let decorations = self.restore_decorations();
        self.state.zoomed_window = None;
        let exiting = std::mem::take(&mut self.frames.placed_fullscreen);
        for &id in &exiting {
            if let Ok(facet) = self.backend.window_fullscreen() {
                let _ = facet.set_fullscreen(id, false);
            }
        }
        let until = self.clock.now() + Duration::from_millis(500);
        let snapshot = loop {
            let snap = match self.backend.snapshot() {
                Ok(snapshot) => snapshot,
                Err(BackendError::NoInventory) => return decorations.map(|()| None),
                Err(e) => return Err(AppError::backend_operation(e)),
            };
            if !quitting
                || self.clock.now() >= until
                || !exiting.iter().any(|&id| {
                    snap.window(id)
                        .is_some_and(|w| w.state.fullscreen.is_known_true())
                })
            {
                break snap;
            }
            self.clock.pause(Duration::from_millis(10));
        };
        self.capture(&snapshot);
        self.frames.drop_plan();
        self.frames.conciliator.plan_frames(&[]);
        let mut outcome = if snapshot.windows.is_empty() {
            RestoreOutcome::Empty
        } else {
            RestoreOutcome::Already
        };
        let mut pending = false;
        for w in self.state.windows.values() {
            let Some(first) = w.model.initial else {
                continue;
            };
            let id = w.id();
            let info = snapshot.window(id);
            let current = info
                .and_then(|w| w.extents)
                .map(|e| tessera_core::geometry::Insets {
                    left: e.left,
                    right: e.right,
                    top: e.top,
                    bottom: e.bottom,
                });
            let target = first.target(
                current,
                snapshot
                    .outputs
                    .iter()
                    .filter(|o| o.connected)
                    .filter_map(|o| {
                        let bounds = o.frame?;
                        Some((
                            bounds,
                            self.translator
                                .output_id(o.output)
                                .and_then(|id| self.state.output_work_area(id))
                                .filter(|area| area.intersection(bounds).is_some())
                                .unwrap_or(bounds),
                        ))
                    }),
            );
            // A vanished window still goes through the missing-window diagnostic.
            let Some(info) = info else {
                self.frames.conciliator.order_frame(id, target);
                continue;
            };
            if target != info.frame {
                outcome = RestoreOutcome::Moved;
            }
            pending |= exiting.contains(&id) && info.state.fullscreen.is_known_true();
            self.frames.conciliator.withdraw(id, Order::Frame(target));
            self.frames.conciliator.order_frame(id, target);
            self.recovery.watches.insert(id, (info.frame, target));
        }
        self.reconcile_now()
            .map_err(EffectFailure::into_app_error)?;
        if quitting && !pending {
            for w in self.state.windows.values_mut() {
                w.model.initial = None;
            }
            self.recovery.waiting.clear();
            self.recovery.flush(&self.state, self.clock.now(), true);
        }
        decorations.map(|()| Some(outcome))
    }
}
