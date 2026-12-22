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

/// The other outputs, and the width each one could offer this window.
///
/// Each offer is the widest window the output's layout still holds next to the
/// windows it already tiles. The layout decides, so a stacked column adds no
/// width while a new side-by-side column adds its full floor.
#[must_use]
pub fn overflow_candidates(state: &Session, source: OutputId) -> Vec<(OutputId, u32)> {
    state
        .ordered_outputs()
        .into_iter()
        .filter(|output| *output != source)
        .filter_map(|output| {
            let area = state.output_work_area(output)?;
            Some((output, widest_offer(state, output, area.width())))
        })
        .collect()
}

/// The widest floor a new window tiled on `output` would still fit there.
///
/// Each probe runs the real layout on a copy of the state. The floors only grow
/// with the width, so a binary search finds the largest width that still fits.
///
/// A probe fits only when the layout runs. An output whose padding leaves no
/// area cannot tile anything, so it offers nothing instead of its full width.
fn widest_offer(state: &Session, output: OutputId, max: u32) -> u32 {
    let probe_id = WindowId::new(
        state
            .windows
            .keys()
            .map(|id| id.raw())
            .max()
            .map_or(0, |id| id.saturating_add(1)),
    );
    let fits = |width: u32| {
        let mut probe = state.clone();
        probe
            .windows
            .insert(probe_id, Window::new(probe_id, output, state.workspace));
        probe.record_learned_minimum(probe_id, LearnedMinimum { width, height: 0 });
        probe.placements_for_output(output).is_ok()
    };
    if !fits(0) {
        return 0;
    }
    if fits(max) {
        return max;
    }
    let (mut low, mut high) = (0, max);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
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
        Err(CoreError::Layout(
            LayoutError::FloorsExceedArea | LayoutError::DegenerateGeometry
        ))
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
    let mut candidates = state.area_members(state.workspace, output);
    if policy == OverflowPolicy::MoveToOutput {
        let others = state.tiled_outputs().into_iter().filter(|o| *o != output);
        candidates.extend(others.flat_map(|other| state.area_members(state.workspace, other)));
    }
    candidates.retain(|window| {
        let Some(readmitted) = readmitted(state, output, policy, *window) else {
            return false;
        };
        *state = readmitted;
        true
    });
    candidates
}

/// The state with `window` tiled on `output`, when it waits for space and finds it there.
fn readmitted(
    state: &Session,
    output: OutputId,
    policy: OverflowPolicy,
    window: WindowId,
) -> Option<Session> {
    let snapshot = state.window(window)?;
    let Some(FloatCause::Overflow(OverflowFloat { refused })) = snapshot.float_cause() else {
        return None;
    };
    let mut probe = state.clone();
    if snapshot.output() != output {
        probe.move_window_to_output(window, output).ok()?;
    }
    probe.window_mut(window)?.model.set_overflow_float(None);

    let slot = slot_size(&probe, output, window)?;
    // The window manager already refused this much space, so asking again would loop.
    let larger = slot.width > refused.width || slot.height > refused.height;
    let fits = larger
        && windows_to_minimize_for_output(&probe, output).is_empty()
        && (policy != OverflowPolicy::Float || natural_slot_fits_floor(&probe, output, window));
    fits.then_some(probe)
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

/// The tiled window of `output` that leaves the layout when its windows do not fit, with its
/// minimum width: the largest one, the lowest id winning a tie. A window the user set to tiled
/// keeps its tile. `None` when no other window has a known minimum.
#[must_use]
pub fn window_to_take_out(state: &Session, output: OutputId) -> Option<(WindowId, u32)> {
    state
        .tiled_window_ids(output)
        .into_iter()
        .filter(|id| {
            state
                .window(*id)
                .is_some_and(|window| window.model.user_float().is_none())
        })
        .map(|id| (id, state.minimum_floor(id).width))
        .filter(|(_, width)| *width > 0)
        .max_by_key(|(id, width)| (*width, std::cmp::Reverse(id.raw())))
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

/// Decides what happens to a window that does not fit its slot.
///
/// `required_width` is the width the window really needs. The policy is the
/// user's choice; the default moves the window to another output and floats it
/// when no output has room.
#[must_use]
pub fn resolve_for_window(
    state: &Session,
    window: WindowId,
    policy: OverflowPolicy,
    required_width: u32,
) -> OverflowAction {
    let Some(snapshot) = state.window(window) else {
        return OverflowAction::Retile;
    };
    let source = snapshot.output();

    match policy {
        OverflowPolicy::Minimize => OverflowAction::Minimize,
        OverflowPolicy::Float => OverflowAction::Float,
        OverflowPolicy::ShrinkNeighbors => {
            if floors_fit(state, source) {
                // The neighbours give up the space the window needs.
                OverflowAction::Retile
            } else {
                OverflowAction::Float
            }
        }
        OverflowPolicy::MoveToOutput => {
            if required_width == 0 {
                // Nothing is known about the window's real size, so there is
                // no room to look for: the window stays where it is.
                return OverflowAction::Retile;
            }
            // The window grows into its own column first: moving it to
            // another output is only worth it when the output it is on cannot
            // hold every window at its minimum size.
            if floors_fit(state, source) {
                return OverflowAction::Retile;
            }
            let candidates = overflow_candidates(state, source);
            resolve_overflow(policy, required_width, &candidates)
        }
    }
}

/// Picks the action for a window that does not fit once the floors did not.
///
/// `candidates` lists the other outputs and the width each one can offer. The
/// first candidate wide enough for the window wins; the order decides the
/// tie-break.
pub fn resolve_overflow(
    policy: OverflowPolicy,
    required_width: u32,
    candidates: &[(OutputId, u32)],
) -> OverflowAction {
    match policy {
        OverflowPolicy::MoveToOutput => candidates
            .iter()
            .find(|(_, width)| *width >= required_width)
            .map_or(OverflowAction::Float, |(output, _)| {
                OverflowAction::MoveToOutput(*output)
            }),
        // The caller only asks when the floors did not fit, so shrinking the
        // neighbours is no longer possible.
        OverflowPolicy::Float | OverflowPolicy::ShrinkNeighbors => OverflowAction::Float,
        OverflowPolicy::Minimize => OverflowAction::Minimize,
    }
}
