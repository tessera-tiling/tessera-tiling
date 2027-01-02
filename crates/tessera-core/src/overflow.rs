// SPDX-License-Identifier: GPL-3.0-or-later
//! Overflow handling for windows that do not fit the tiled slot they got.
//!
//! The window manager may refuse to shrink a window below its real minimum
//! size. The backend learns that minimum from the geometry feedback, and the
//! core uses it as a floor for the affected column instead of letting the
//! window overlap its neighbour.

use std::collections::{HashMap, HashSet};

use crate::error::CoreError;
use crate::geometry::Rect;
use crate::layout::{LayoutError, WindowId};
use crate::model::{OutputId, Session};
use crate::observed::{FloatCause, OverflowFloat, Window};
use crate::window_limit::windows_to_minimize_for_output;

/// Minimum size learned from the window manager for a single window.
///
/// A zero width or height means "not learned yet".
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LearnedMinimum {
    /// Smallest width the window accepted.
    pub width: u32,
    /// Smallest height the window accepted.
    pub height: u32,
}

impl LearnedMinimum {
    /// True when no minimum was learned for this window.
    pub const fn is_unknown(&self) -> bool {
        self.width == 0 && self.height == 0
    }
}

/// Maximum size learned from the window manager for a single window.
///
/// A zero width or height means "no ceiling on that axis". The dual of
/// [`LearnedMinimum`]: a window that refuses to grow keeps a ceiling, and the
/// layout caps its slot there so the neighbour receives the leftover space.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LearnedMaximum {
    /// Largest width the window accepted (0 = unlimited / unknown).
    pub width: u32,
    /// Largest height the window accepted (0 = unlimited / unknown).
    pub height: u32,
}

impl LearnedMaximum {
    /// True when no maximum was learned for this window.
    pub const fn is_unknown(&self) -> bool {
        self.width == 0 && self.height == 0
    }
}

/// Keeps an overflow-floated frame in the work area where its minimum permits.
#[must_use]
pub fn overflow_float_frame(frame: Rect, area: Rect, floor: LearnedMinimum) -> Rect {
    let width = frame.width().min(area.width()).max(floor.width);
    let height = frame.height().min(area.height()).max(floor.height);
    let origin = |position: i32, start: i32, available: u32, size: u32| {
        let last = i64::from(start) + i64::from(available.saturating_sub(size));
        i32::try_from(i64::from(position).clamp(i64::from(start), last)).unwrap_or(start)
    };
    Rect::new(
        origin(frame.x(), area.x(), area.width(), width),
        origin(frame.y(), area.y(), area.height(), height),
        width,
        height,
    )
    .expect("a window frame remains non-empty")
}
/// What to do with a window that does not fit its tiled slot.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum OverflowPolicy {
    /// Tile the window on another output that has room; float it when none does.
    #[default]
    MoveToOutput,
    /// Take the window out of the tile and leave it floating.
    Float,
    /// Shrink the neighbouring windows; float the window when that is not enough.
    ShrinkNeighbors,
    /// Minimize the window.
    Minimize,
}

/// Whether the layout of `output` still runs with one more window of `minimum` size next to
/// the windows it already tiles.
///
/// The layout decides, so a stacked column adds no width while a new side-by-side column adds
/// its full floor. An output whose padding leaves no area cannot tile anything.
#[must_use]
pub fn holds_another(state: &Session, output: OutputId, minimum: LearnedMinimum) -> bool {
    let last = state.windows.keys().map(|id| id.raw()).max();
    let probe_id = WindowId::new(last.map_or(0, |id| id.saturating_add(1)));
    let mut probe = state.clone();
    let window = Window::new(probe_id, output, state.workspace);
    probe.windows.insert(probe_id, window);
    probe.record_learned_minimum(probe_id, minimum);
    probe.placements_for_output(output).is_ok()
}

/// Whether the layout of `output` holds the learned minimums of its windows.
///
/// The layout refuses when the floors need more room than the output has: either
/// `FloorsExceedArea`, or `DegenerateGeometry` when the area is too small for the
/// requested frames. Windows on other workspaces or outputs take no slot.
#[must_use]
pub fn floors_fit(state: &Session, output: OutputId) -> bool {
    !matches!(
        state.placements_for_output(output),
        Err(CoreError::Layout(error)) if error.is_refusal()
    )
}

/// Returns to the tiling of `output` the windows that wait for space there, and names them.
///
/// Every layout pass of `output` calls it first: the decision reads the state, never the
/// event that led to the pass. The windows of `output` come first in tiling order, then,
/// under [`OverflowPolicy::MoveToOutput`], those that wait on the other outputs in scope.
/// Each one is tried alone, so a window that still does not fit stops no other. A window
/// the user or a rule floats never returns.
pub fn readmit(state: &mut Session, output: OutputId, policy: OverflowPolicy) -> Vec<WindowId> {
    let mut candidates = readmission_candidates(state, output, policy);
    candidates.retain(|&window| {
        let Some(candidate) = readmission_candidate(state, output, window) else {
            return false;
        };
        let fits = slot_size(&candidate, output, window)
            .is_some_and(|slot| accepts_readmission_slot(state, window, slot))
            && (policy != OverflowPolicy::Float
                || natural_slot_fits_floor(&candidate, output, window));
        if fits {
            *state = candidate;
        }
        fits
    });
    candidates
}

/// Waiting windows in readmission order, before trial placement.
#[must_use]
pub fn readmission_candidates(
    state: &Session,
    output: OutputId,
    policy: OverflowPolicy,
) -> Vec<WindowId> {
    let mut candidates = state.area_members(state.workspace, output);
    if policy == OverflowPolicy::MoveToOutput {
        let others = state.tiled_outputs().into_iter().filter(|o| *o != output);
        candidates.extend(others.flat_map(|other| state.area_members(state.workspace, other)));
    }
    candidates.retain(|&id| state.window(id).is_some_and(Window::waits_for_space));
    candidates
}

/// Proposes tiling one waiting window without exceeding the destination count limit.
#[must_use]
pub fn readmission_candidate(
    state: &Session,
    output: OutputId,
    window: WindowId,
) -> Option<Session> {
    let snapshot = state.window(window)?;
    let Some(FloatCause::Overflow(_)) = snapshot.float_cause() else {
        return None;
    };
    let mut probe = state.clone();
    if snapshot.output() != output {
        probe
            .move_window_to_output(window, output, crate::observed::MoveOrigin::Automatic)
            .ok()?;
    }
    probe.window_mut(window)?.model.set_overflow_float(None);

    windows_to_minimize_for_output(&probe, output)
        .is_empty()
        .then_some(probe)
}

/// A candidate's real slot must honor the floor and improve on the refused size.
#[must_use]
pub fn accepts_readmission_slot(state: &Session, window: WindowId, slot: LearnedMinimum) -> bool {
    let Some(FloatCause::Overflow(OverflowFloat { refused })) =
        state.window(window).and_then(Window::float_cause)
    else {
        return false;
    };
    let floor = state.minimum_floor(window);
    slot.width >= floor.width
        && slot.height >= floor.height
        && (slot.width > refused.width || slot.height > refused.height)
}

/// The size of the slot the layout of `output` gives `window`, if it gives one.
#[must_use]
pub fn slot_size(state: &Session, output: OutputId, window: WindowId) -> Option<LearnedMinimum> {
    let placements = state.placements_for_output(output).ok()?;
    let placement = placements.iter().find(|p| p.window == window)?;
    Some(LearnedMinimum {
        width: placement.frame.width(),
        height: placement.frame.height(),
    })
}

/// Whether `window` fits the slot it gets when no neighbour shrinks for it.
fn natural_slot_fits_floor(state: &Session, output: OutputId, window: WindowId) -> bool {
    let floor = state.minimum_floor(window);
    if floor.is_unknown() {
        return true;
    }
    let mut probe = state.clone();
    if let Some(target) = probe.window_mut(window) {
        target.model.learned_minimum = None;
        target.model.declared_minimum = None;
    }
    slot_size(&probe, output, window)
        .is_some_and(|slot| slot.width >= floor.width && slot.height >= floor.height)
}

/// Which windows wait for the retile a refusal scheduled, and which ones the
/// overflow policy already handled in the current drain.
///
/// The two sets have different lifetimes: the pending retile outlives a drain
/// and waits for the frame the manager accepts, while the handled set is
/// cleared at each drain, because a policy applied twice in the same drain
/// would move the window twice.
///
/// The window manager reports a refusal for every request it cannot satisfy,
/// so a naive retile would ask again and be refused again. The drain keeps one
/// pending retile per window: the first refusal schedules it, a refusal that
/// arrives before the retile is applied schedules nothing, and an applied
/// frame clears the window.
#[derive(Debug, Default)]
pub struct OverflowDrain {
    pending: HashSet<WindowId>,
    handled: HashSet<WindowId>,
    floated: HashSet<WindowId>,
    /// The frame order and budget generation each refused window was last seen with.
    budgets: HashMap<WindowId, (Rect, u64)>,
    /// The outputs whose windows do not fit and none can leave.
    stuck: HashSet<OutputId>,
    retiles: u64,
}

impl OverflowDrain {
    /// A new drain begins: the policy may handle each window once again.
    pub fn start_drain(&mut self) {
        self.handled.clear();
    }

    /// Schedules the retile of a refused window. Returns `false` when the
    /// window already had one pending.
    pub fn schedule(&mut self, window: WindowId) -> bool {
        self.pending.insert(window)
    }

    /// Notes the budget generation of the refused window's frame order
    /// `requested`. When the conciliator refilled the budget of that same
    /// order since the last refusal, the pending retile expires: the manager is
    /// asked again, so the policy applies again. A different order is a new
    /// request, not a refill, and keeps the pending retile.
    pub fn observe_budget(&mut self, window: WindowId, requested: Rect, generation: Option<u64>) {
        let Some(generation) = generation else {
            return;
        };
        let before = self.budgets.insert(window, (requested, generation));
        if before.is_some_and(|(order, seen)| order == requested && seen != generation) {
            self.pending.remove(&window);
        }
    }

    /// The frame the manager accepted retires the pending retile.
    pub fn frame_applied(&mut self, window: WindowId) {
        self.pending.remove(&window);
    }

    /// The window is now the overflow handling's business for this drain, and
    /// it waits for the retile that settles it.
    pub fn handle(&mut self, window: WindowId) {
        self.handled.insert(window);
        self.schedule(window);
    }

    /// Whether the policy already handled `window` in this drain.
    #[must_use]
    pub fn is_handled(&self, window: WindowId) -> bool {
        self.handled.contains(&window)
    }

    /// Notes whether the windows of `output` are stuck: they do not fit and none can leave
    /// the layout. Returns whether they just became so, which is when the user is told.
    pub fn note_stuck(&mut self, output: OutputId, stuck: bool) -> bool {
        if stuck {
            self.stuck.insert(output)
        } else {
            self.stuck.remove(&output);
            false
        }
    }

    /// Counts a re-tile the overflow handling scheduled.
    pub fn record_retile(&mut self) {
        self.retiles = self.retiles.saturating_add(1);
    }

    /// How many re-tiles the overflow handling scheduled. A window that moves
    /// to another output is re-tiled on both outputs, so one refusal can
    /// account for two of them.
    #[must_use]
    pub const fn retiles(&self) -> u64 {
        self.retiles
    }

    /// Forgets the pending retiles of the windows that no longer exist.
    pub fn retain(&mut self, mut keep: impl FnMut(WindowId) -> bool) {
        self.pending.retain(|window| keep(*window));
        self.floated.retain(|window| keep(*window));
        self.budgets.retain(|window, _| keep(*window));
    }

    /// Records that `window` was floated by overflow so a later readmission
    /// retires its pending retile and allows a fresh refusal to re-float it.
    pub fn note_floated(&mut self, window: WindowId) {
        self.floated.insert(window);
    }

    /// Retires pending retiles of overflow-floated windows that returned to tiling.
    pub fn sync_readmitted(&mut self, state: &Session) {
        self.floated.retain(|window| {
            let still_floating = state
                .window(*window)
                .is_some_and(|snapshot| snapshot.model.overflow_float().is_some());
            if !still_floating {
                self.pending.remove(window);
            }
            still_floating
        });
    }
}

/// The tiled window of `output` that leaves the layout when its windows do not fit: the one
/// with the largest minimum in the dimension that fails, the lowest id winning a tie. A window
/// the user set to tiled keeps its tile. `None` when no other window has such a minimum.
///
/// Try a failing strip's members before any sibling in a containing split.
/// An area too small for the layout itself fails in no dimension.
#[must_use]
pub fn window_to_take_out(state: &Session, output: OutputId) -> Option<WindowId> {
    let Err(CoreError::Layout(error)) = state.placements_for_output(output) else {
        return None;
    };
    let eligible = |id| {
        state
            .window(id)
            .is_some_and(|window| window.model.user_float().is_none())
    };
    if let Some((axis, members)) = error.floor_group() {
        let demand = |id| {
            let floor = state.minimum_floor(id);
            match axis {
                crate::layout::SizeAxis::Width => floor.width,
                crate::layout::SizeAxis::Height => floor.height,
            }
        };
        let order = state.allocation_order(output);
        let failing = order.get(members.clone())?;
        let rank = |&id: &WindowId| (demand(id), std::cmp::Reverse(id.raw()));
        let fits_without = |id| {
            let mut candidate = state.clone();
            let Some(window) = candidate.window_mut(id) else {
                return false;
            };
            window.model.set_overflow_float(Some(OverflowFloat {
                refused: LearnedMinimum::default(),
            }));
            candidate.placements_for_output(output).is_ok()
        };
        if let Some(id) = failing
            .iter()
            .copied()
            .filter(|&id| eligible(id) && demand(id) != 0)
            .max_by_key(rank)
        {
            return Some(id);
        }
        if failing.iter().copied().any(eligible) {
            // A window with no floor may still consume an internal frame gap.
            return failing
                .iter()
                .copied()
                .filter(|&id| eligible(id) && fits_without(id))
                .min_by_key(|id| id.raw());
        }
        let mut siblings: Vec<_> = order
            .iter()
            .copied()
            .enumerate()
            .filter(|(index, id)| !members.contains(index) && eligible(*id))
            .collect();
        // BSP's cascade introduces one sibling at each enclosing split, nearest first.
        if state.effective(Some(output)).layout() == crate::layout::LayoutId::Bsp {
            siblings.sort_unstable_by_key(|(index, _)| std::cmp::Reverse(*index));
        } else {
            siblings.sort_unstable_by_key(|(_, id)| std::cmp::Reverse(rank(id)));
        }
        return siblings
            .into_iter()
            .map(|(_, id)| id)
            .find(|&id| fits_without(id));
    }
    let mut without_heights = state.clone();
    for window in without_heights.windows.values_mut() {
        let minimums = [
            &mut window.model.declared_minimum,
            &mut window.model.learned_minimum,
        ];
        for minimum in minimums.into_iter().flatten() {
            minimum.height = 0;
        }
    }
    let by_height = floors_fit(&without_heights, output);
    let demand = |id| {
        let LearnedMinimum { width, height } = state.minimum_floor(id);
        match error {
            _ if by_height => (height, 0),
            LayoutError::FloorsExceedArea => (width, 0),
            _ => (width, height),
        }
    };
    state
        .tiled_window_ids(output)
        .into_iter()
        .filter(|&id| eligible(id))
        .filter(|id| demand(*id) != (0, 0))
        .max_by_key(|id| (demand(*id), std::cmp::Reverse(id.raw())))
}

/// Whether the minimum window size of the preferences is what keeps the windows of `output`
/// from fitting, which no window can solve by leaving.
#[must_use]
pub fn configured_minimum_exceeds(state: &Session, output: OutputId) -> bool {
    let mut probe = state.clone();
    probe.update_policy(|policy| policy.window_minimum_size = Default::default());
    !floors_fit(state, output) && floors_fit(&probe, output)
}

/// What the session must change for a window the layout cannot fit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverflowAction {
    /// The window keeps its place; the layout re-runs with the learned floor
    /// and its neighbours give up the space.
    Retile,
    /// The window leaves the tiling and floats on its current output.
    Float,
    /// The window moved to another output, which has room for it.
    MoveToOutput(OutputId),
    /// The window leaves the tiling and is minimized.
    Minimize,
}

/// Candidate to move the real window, before the destination layout evaluates it.
#[must_use]
pub fn overflow_move_candidate(
    state: &Session,
    window: WindowId,
    output: OutputId,
) -> Option<Session> {
    if state.window(window)?.output() == output || !state.scope_contains(output) {
        return None;
    }
    let mut candidate = state.clone();
    candidate
        .move_window_to_output(window, output, crate::observed::MoveOrigin::Automatic)
        .ok()?;
    windows_to_minimize_for_output(&candidate, output)
        .is_empty()
        .then_some(candidate)
}

/// Decides what happens to a window that does not fit its slot.
///
/// The policy is the user's choice; the default moves the window to the first other output
/// that holds its minimum size and floats it when none does.
#[must_use]
pub fn resolve_for_window(
    state: &Session,
    window: WindowId,
    policy: OverflowPolicy,
) -> OverflowAction {
    let Some(snapshot) = state.window(window) else {
        return OverflowAction::Retile;
    };
    let source = snapshot.output();

    match policy {
        OverflowPolicy::Minimize => OverflowAction::Minimize,
        OverflowPolicy::Float => OverflowAction::Float,
        // The window grows into its own slot first and its neighbours give up the space: it
        // only leaves an output that cannot hold every window at its minimum size.
        OverflowPolicy::ShrinkNeighbors | OverflowPolicy::MoveToOutput
            if floors_fit(state, source) =>
        {
            OverflowAction::Retile
        }
        OverflowPolicy::ShrinkNeighbors => OverflowAction::Float,
        OverflowPolicy::MoveToOutput => {
            let minimum = state.minimum_floor(window);
            if minimum.is_unknown() {
                // Nothing is known about the window's real size, so there is
                // no room to look for: the window stays where it is.
                return OverflowAction::Retile;
            }
            state
                .ordered_outputs()
                .into_iter()
                .find(|output| {
                    overflow_move_candidate(state, window, *output)
                        .is_some_and(|candidate| slot_size(&candidate, *output, window).is_some())
                })
                .map_or(OverflowAction::Float, OverflowAction::MoveToOutput)
        }
    }
}
