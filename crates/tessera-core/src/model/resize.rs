// SPDX-License-Identifier: GPL-3.0-or-later
//! Pointer resizes: the BSP split, line weight or main-pane ratio that brings
//! a window to the frame the pointer dragged it to.
//!
//! Every solver recovers its parameter by evaluating the layout engine itself
//! (see [`super::placement`] for the placements it evaluates), so margins,
//! floors and per-layout geometry need no formulas of their own.

use crate::geometry::Rect;
use crate::layout::bsp::{BspTree, MAX_SPLIT_RATIO, MIN_SPLIT_RATIO};
use crate::layout::{
    DEFAULT_WEIGHT, LayoutId, MAX_WEIGHT, MIN_WEIGHT, WindowId, compute_layout_with_floors,
    scan_weights, weight_slot_count,
};

use super::{OutputId, Session};
use crate::observed::Window;
mod search;
use search::{Drag, best_ratio_plateau, best_value, frame_distance};

/// Smallest and largest main-pane ratio tried, in thousandths.
const MIN_RATIO_MILLI: u32 = (crate::commands::MIN_MAIN_RATIO * 1000.0 + 0.5) as u32;
const MAX_RATIO_MILLI: u32 = (crate::commands::MAX_MAIN_RATIO * 1000.0 + 0.5) as u32;
const _: () = assert!(MIN_RATIO_MILLI == 50 && MAX_RATIO_MILLI == 950);
/// Pixels a frame may differ from the dragged target and still count as
/// reproduced.
const RESIZE_TOLERANCE: i64 = 2;
/// Weights one pointer drag may move: one per axis, with a spare.
const MAX_WEIGHT_ROUNDS: usize = 3;

impl Session {
    /// The window a pointer resize may act on, with its output: tiled in an
    /// enabled tiling, inside the scope, and not floating or otherwise
    /// excluded from it. `None` for an unknown window.
    fn resizable_window(&self, window: WindowId) -> Option<(&Window, OutputId)> {
        let snapshot = self.window(window)?;
        let output = snapshot.output();
        (self.policy.tiling_enabled
            && self.window_placement(snapshot).is_tiled()
            && self.scope_contains(output))
        .then_some((snapshot, output))
    }

    /// The window whose size limit stopped a pointer resize, when the layout
    /// (after the solvers ran) still does not reproduce `target`.
    ///
    /// It is `window` itself when `target` lies beyond its own floor or
    /// ceiling, otherwise the first window on the output pinned on an axis
    /// (floor equal to ceiling) that the drag asked to change. `None` means
    /// the frame is reproduced, or the layout has no adjustable edge for it:
    /// that is not a limit.
    #[must_use]
    pub fn resize_clamp(&self, window: WindowId, target: Rect) -> Option<WindowId> {
        let (_, output) = self.resizable_window(window)?;
        let placements = self.placements_for_output(output).ok()?;
        let frame = placements.iter().find(|p| p.window == window)?.frame;
        if frame_distance(frame, target, true, true) <= RESIZE_TOLERANCE {
            return None;
        }
        let beyond = |id: WindowId, width: u32, height: u32| {
            let (floor, ceiling) = (self.minimum_floor(id), self.maximum_ceiling(id));
            let outside = |value: u32, low: u32, high: u32| {
                (high > 0 && value > high) || (low > 0 && value < low)
            };
            outside(width, floor.width, ceiling.width)
                || outside(height, floor.height, ceiling.height)
        };
        if beyond(window, target.width(), target.height()) {
            return Some(window);
        }
        let pinned = |id: WindowId| {
            let (floor, ceiling) = (self.minimum_floor(id), self.maximum_ceiling(id));
            (ceiling.width > 0 && floor.width == ceiling.width)
                || (ceiling.height > 0 && floor.height == ceiling.height)
        };
        placements
            .iter()
            .map(|p| p.window)
            .filter(|id| *id != window)
            .find(|id| pinned(*id))
    }

    /// Moves the BSP split a pointer resize dragged, and keeps it there.
    ///
    /// `target` is the frame the pointer left `window` with. Each split above
    /// the window is a candidate: the split position is recovered by
    /// evaluating the layout engine itself (as
    /// [`Self::recommend_main_pane_ratio`] does), so margins, floors and the
    /// split direction need no formulas. The split that brings the frame
    /// closest to `target` moves, the nearest one on a tie; every other split
    /// keeps its position, and so does the dragged one on the next retile,
    /// because the position lives in the stored tree.
    ///
    /// Returns whether a split moved: `false` for another layout, an unknown
    /// or untiled window, or a frame the layout already reproduces.
    pub fn resize_bsp_split(&mut self, window: WindowId, target: Rect) -> bool {
        let Some((_, output)) = self.resizable_window(window) else {
            return false;
        };
        if self.output_layout(output).unwrap_or_default().layout != LayoutId::Bsp {
            return false;
        }
        let Some(work_area) = self.output_work_area(output) else {
            return false;
        };
        let tiles = self.tiles_for_output(output);
        let options = self.output_options(output);
        let tree = self.reconciled_bsp_tree(output, &tiles);
        let frame_in = |tree: &BspTree| {
            self.bsp_placements(output, work_area, &options, &tiles, tree)
                .ok()?
                .into_iter()
                .find(|placement| placement.window == window)
                .map(|placement| placement.frame)
        };
        // A corner drag moves both axes, and one split moves one axis: each
        // round moves the split that gains most, until the frame is
        // reproduced or nothing gets closer.
        let mut tree = tree;
        let mut moved = false;
        for _ in 0..MAX_WEIGHT_ROUNDS {
            let Some(current) = frame_in(&tree) else {
                break;
            };
            if frame_distance(current, target, true, true) <= RESIZE_TOLERANCE {
                break;
            }
            let mut best: Option<(i64, usize, u16)> = None;
            for index in tree.splits_above(window) {
                let values = MIN_SPLIT_RATIO..=MAX_SPLIT_RATIO;
                let frames: Vec<Option<Rect>> = values
                    .clone()
                    .map(|milli| {
                        let mut candidate = tree.clone();
                        candidate.set_split_ratio(index, milli);
                        frame_in(&candidate)
                    })
                    .collect();
                if let Some((gain, milli)) = best_value(values, &frames, current, target)
                    && best.is_none_or(|(better, ..)| gain > better)
                {
                    best = Some((gain, index, milli));
                }
            }
            let Some((_, index, milli)) = best else {
                break;
            };
            tree.set_split_ratio(index, milli);
            moved = true;
        }
        if moved {
            self.areas.entry((self.workspace, output)).or_default().bsp = Some(tree);
        }
        moved
    }

    /// Moves the line weight a pointer resize dragged in a layout with
    /// resizable lines (`4column-*`, `grid`), and keeps it there.
    ///
    /// Same contract as [`Self::resize_bsp_split`]: the weight is recovered
    /// by evaluating the layout engine itself, the slot that brings the frame
    /// closest to `target` moves (the larger weight on a tie, so growing the
    /// dragged line wins over shrinking its neighbours), every other weight
    /// keeps its value, and the weights live in the state so the next retile
    /// keeps them. Returns whether a weight moved: `false` for another layout,
    /// an unknown or untiled window, or a frame the layout already
    /// reproduces.
    pub fn resize_line_weights(&mut self, window: WindowId, target: Rect) -> bool {
        let Some((_, output)) = self.resizable_window(window) else {
            return false;
        };
        let layout = self.output_layout(output).unwrap_or_default().layout;
        let tiles = self.tiles_for_output(output);
        let Some(slots) = weight_slot_count(layout, tiles.len()) else {
            return false;
        };
        let Some(index) = tiles.iter().position(|tile| tile.window == window) else {
            return false;
        };
        let Some(work_area) = self.output_work_area(output) else {
            return false;
        };
        let options = self.output_options(output);
        let stored = self
            .areas
            .get(&(self.workspace, output))
            .and_then(|area| area.weights.get(&layout))
            .filter(|w| w.len() == slots);
        let current_weights = stored
            .cloned()
            .unwrap_or_else(|| vec![DEFAULT_WEIGHT; slots]);
        let frame_in = |weights: &[u16]| {
            self.weighted_placements(output, work_area, &options, &tiles, layout, weights)
                .ok()?
                .get(index)
                .map(|placement| placement.frame)
        };
        let scan = scan_weights();
        // A move sets the weight of `slot`; a pair move also gives the next
        // slot what `slot` took, so their sum stays and only the edge between
        // them moves (weights are relative: growing one line alone shifts all
        // the others).
        let candidate = |base: &[u16], slot: usize, pair: bool, weight: u16| {
            let mut weights = base.to_vec();
            if pair {
                let rest = u32::from(base[slot]) + u32::from(base[slot + 1]);
                let next = rest.checked_sub(u32::from(weight))?;
                let next = u16::try_from(next).ok()?;
                if !(MIN_WEIGHT..=MAX_WEIGHT).contains(&next) {
                    return None;
                }
                weights[slot + 1] = next;
            }
            weights[slot] = weight;
            Some(weights)
        };
        let frames_at = |base: &[u16], slot: usize, pair: bool, values: &[u16]| {
            values
                .iter()
                .map(|weight| frame_in(&candidate(base, slot, pair, *weight)?))
                .collect::<Vec<Option<Rect>>>()
        };
        let moves: Vec<(usize, bool)> = (0..slots.saturating_sub(1))
            .map(|slot| (slot, true))
            .chain((0..slots).map(|slot| (slot, false)))
            .collect();
        // A corner drag moves both axes, and one weight moves one axis: each
        // round fixes the axis that gains most, until the frame is reproduced
        // or nothing gets closer.
        let mut weights = current_weights;
        let mut moved = false;
        for _ in 0..MAX_WEIGHT_ROUNDS {
            let Some(current) = frame_in(&weights) else {
                break;
            };
            if frame_distance(current, target, true, true) <= RESIZE_TOLERANCE {
                break;
            }
            let mut best: Option<(i64, usize, bool, u16)> = None;
            for &(slot, pair) in &moves {
                let frames = frames_at(&weights, slot, pair, &scan);
                if let Some((gain, weight)) =
                    best_value(scan.iter().copied(), &frames, current, target)
                    && best.is_none_or(|(better, _, kept_pair, kept)| {
                        gain > better || (gain == better && pair == kept_pair && weight > kept)
                    })
                {
                    best = Some((gain, slot, pair, weight));
                }
            }
            let Some((_, slot, pair, coarse)) = best else {
                break;
            };
            // The scan lands within a percent of the weight; walk the whole
            // integers around it so the frame reaches the target to the pixel.
            let span = (coarse / 50).max(2);
            let fine: Vec<u16> = (coarse.saturating_sub(span).max(MIN_WEIGHT)
                ..=(coarse + span).min(MAX_WEIGHT))
                .collect();
            let weight = best_value(
                fine.iter().copied(),
                &frames_at(&weights, slot, pair, &fine),
                current,
                target,
            )
            .map_or(coarse, |(_, weight)| weight);
            let Some(next) = candidate(&weights, slot, pair, weight) else {
                break;
            };
            weights = next;
            moved = true;
        }
        if moved {
            self.areas
                .entry((self.workspace, output))
                .or_default()
                .weights
                .insert(layout, weights);
        }
        moved
    }

    /// Main-pane ratio whose tiling reproduces `target` as `window`'s frame.
    ///
    /// Pointer resizes feed a ratio recommendation. The ratio is recovered by evaluating the
    /// layout engine itself, so margins, pane counts and per-layout geometry
    /// need no per-layout formulas. Layouts whose geometry does not vary with
    /// the ratio (maximized, floating, four-column, grid) return `None`,
    /// which preserves their layout; the BSP splits keep their own positions
    /// ([`Self::resize_bsp_split`]).
    pub fn recommend_main_pane_ratio(&self, window: WindowId, target: Rect) -> Option<f64> {
        let (snapshot, output) = self.resizable_window(window)?;
        let work_area = self.output_work_area(output)?;
        let tiles = self.tiles_for_output(output);
        let index = tiles.iter().position(|tile| tile.window == window)?;
        let layout = self.output_layout(output).unwrap_or_default().layout;
        let options = self.output_options(output);
        let visible = self.tiled_window_count();
        // The ratio is recovered from the same computation that places the
        // windows — learned floors and the minimum size included — so the
        // recommended ratio reproduces the frame the layout will really apply.
        // A second, unconstrained model would recommend a ratio the applied
        // layout cannot honour, and the next retile would disagree with it.
        let floors = self.floors(&tiles, |minimum| minimum.width);
        let height_floors = self.floors(&tiles, |minimum| minimum.height);
        let ceilings = self.ceilings(&tiles, |maximum| maximum.width);
        let height_ceilings = self.ceilings(&tiles, |maximum| maximum.height);
        let frame_at = |ratio: f64| {
            let mut options = options;
            options.main_pane_ratio = ratio;
            let mut request =
                self.layout_request(output, layout, work_area, &tiles, &options, visible);
            request.ceiling_widths = &ceilings;
            request.ceiling_heights = &height_ceilings;
            compute_layout_with_floors(request, &floors, &height_floors)
                .ok()?
                .get(index)
                .map(|placement| placement.frame)
        };

        let frames: Vec<Option<Rect>> = (MIN_RATIO_MILLI..=MAX_RATIO_MILLI)
            .map(|milli| frame_at(f64::from(milli) / 1000.0))
            .collect();
        let mut reachable = frames.iter().flatten();
        let first_frame = *reachable.next()?;
        // Geometry that no ratio can move (maximized, floating, four-column,
        // bsp, or a split pinned by floors) has no adjustable split.
        if reachable.clone().all(|frame| *frame == first_frame) {
            return None;
        }
        let drag = Drag {
            previous: snapshot.observed.frame,
            target,
            adjust_width: frames
                .iter()
                .flatten()
                .any(|frame| frame.width() != first_frame.width() || frame.x() != first_frame.x()),
            adjust_height: frames.iter().flatten().any(|frame| {
                frame.height() != first_frame.height() || frame.y() != first_frame.y()
            }),
        };
        // No edge moved on an axis a ratio can adjust: the ratio already
        // reproduces the frame.
        if snapshot.observed.frame.is_some() && !drag.adjustable_edge_moved() {
            return None;
        }
        // Already reproduced (or only moved on a fixed axis): nothing to set.
        let current_error = drag.error(frame_at(options.main_pane_ratio)?);
        if current_error <= RESIZE_TOLERANCE {
            return None;
        }

        let (best_error, first, last) = best_ratio_plateau(&frames, |frame| drag.error(frame));
        // An edge no ratio can move (an outer screen edge) leaves every ratio
        // with the error it already had: the plateau then spans every ratio
        // and its midpoint would reset the user's ratio. No ratio gets closer
        // to the drag, so there is nothing to recommend.
        if best_error >= current_error {
            return None;
        }
        // Midpoint of the best plateau keeps the ratio stable across rounds.
        let middle = (first + last) / 2;
        let reached = frames[(middle - MIN_RATIO_MILLI) as usize].unwrap_or(first_frame);
        let slack =
            RESIZE_TOLERANCE.max(i64::from(work_area.width().max(work_area.height())) / 500) + 1;
        if drag.slid(reached, slack) {
            return None;
        }
        Some((f64::from(first) + f64::from(last)) / 2000.0)
    }
}
