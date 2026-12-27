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
    DEFAULT_WEIGHT, LayoutId, MAX_WEIGHT, MIN_WEIGHT, WindowId, scaled_down, weight_slot_count,
};

use super::{OutputId, Session};
use crate::observed::Window;
mod search;
use search::{
    Drag, best_ratio_plateau, best_value, frame_distance, landing_slack, moved_edges_land,
};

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

    fn derived_inner_divider(&self, output: OutputId, window: WindowId, target: Rect) -> bool {
        let options = self.effective(Some(output)).options;
        let Ok((layout, shown_options, placements)) =
            self.shown_arrangement(output, options, None, None)
        else {
            return false;
        };
        if layout == self.effective(Some(output)).layout()
            || !matches!(
                layout,
                LayoutId::ThreeColumnLeft | LayoutId::ThreeColumnRight
            )
        {
            return false;
        }
        let Some(index) = placements
            .iter()
            .position(|placement| placement.window == window)
        else {
            return false;
        };
        if index < shown_options.main_pane_count {
            return false;
        }
        let frame = placements[index].frame;
        let edge = |frame: Rect| i64::from(frame.x()) + i64::from(frame.width());
        let left_moved = (i64::from(target.x()) - i64::from(frame.x())).abs() > RESIZE_TOLERANCE;
        let right_moved = (edge(target) - edge(frame)).abs() > RESIZE_TOLERANCE;
        if left_moved == right_moved {
            return false;
        }
        let neighbor = placements
            .iter()
            .enumerate()
            .filter(|(_, other)| {
                if left_moved {
                    edge(other.frame) <= i64::from(frame.x())
                } else {
                    i64::from(other.frame.x()) >= edge(frame)
                }
            })
            .min_by_key(|(_, other)| {
                if left_moved {
                    i64::from(frame.x()) - edge(other.frame)
                } else {
                    i64::from(other.frame.x()) - edge(frame)
                }
            });
        neighbor.is_some_and(|(neighbor, _)| neighbor >= shown_options.main_pane_count)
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
        let (snapshot, output) = self.resizable_window(window)?;
        let placements = self.placements_for_output(output).ok()?;
        let frame = placements.iter().find(|p| p.window == window)?.frame;
        let previous = snapshot.observed.frame.unwrap_or(frame);
        let blocked = |width, height| {
            frame_distance(previous, target, width, height) > RESIZE_TOLERANCE
                && frame_distance(frame, target, width, height) > RESIZE_TOLERANCE
        };
        let width_blocked = blocked(true, false);
        let height_blocked = blocked(false, true);
        if !width_blocked && !height_blocked {
            return None;
        }
        let beyond = |id: WindowId, width: u32, height: u32| {
            let (floor, ceiling) = (self.minimum_floor(id), self.maximum_ceiling(id));
            let outside = |value: u32, low: u32, high: u32| {
                (high > 0 && value > high) || (low > 0 && value < low)
            };
            (width_blocked && outside(width, floor.width, ceiling.width))
                || (height_blocked && outside(height, floor.height, ceiling.height))
        };
        if beyond(window, target.width(), target.height()) {
            return Some(window);
        }
        let pinned = |id: WindowId| {
            let (floor, ceiling) = (self.minimum_floor(id), self.maximum_ceiling(id));
            (width_blocked && ceiling.width > 0 && floor.width == ceiling.width)
                || (height_blocked && ceiling.height > 0 && floor.height == ceiling.height)
        };
        placements
            .iter()
            .map(|p| p.window)
            .filter(|id| *id != window)
            .find(|id| pinned(*id))
    }

    /// Whether a pointer resize that stored nothing is lost: an edge the pointer moved is not
    /// where the layout puts it, so the window goes back. `false` when the layout already gives
    /// the frame, as for the release that repeats the last step of a drag.
    #[must_use]
    pub fn resize_is_lost(&self, window: WindowId, target: Rect) -> bool {
        self.resizable_window(window)
            .and_then(|(snapshot, output)| {
                let slack = landing_slack(self.output_work_area(output)?);
                if self.derived_inner_divider(output, window, target) {
                    return Some(false);
                }
                let placements = self.placements_for_output(output).ok()?;
                let placed = placements.iter().find(|p| p.window == window)?.frame;
                let previous = snapshot.observed.frame.unwrap_or(placed);
                Some(!moved_edges_land(previous, target, placed, slack))
            })
            .unwrap_or(false)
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
    /// or untiled window, a frame the layout already reproduces, or one no
    /// split position gives.
    pub fn resize_bsp_split(&mut self, window: WindowId, target: Rect) -> bool {
        let Some((_, output)) = self.resizable_window(window) else {
            return false;
        };
        if self.effective(Some(output)).layout() != LayoutId::Bsp {
            return false;
        }
        let Some(work_area) = self.output_work_area(output) else {
            return false;
        };
        let tiles = self.tiles_for_output(output);
        let options = self.effective(Some(output)).options;
        let slack = landing_slack(work_area);
        let tree = self.reconciled_bsp_tree(output, &tiles);
        let frame_in = |tree: &BspTree| {
            self.shown_arrangement(output, options, Some(tree), None)
                .ok()?
                .2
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
                let frame_at = |milli| {
                    let mut candidate = tree.clone();
                    candidate.set_split_ratio(index, milli);
                    frame_in(&candidate)
                };
                let range = MIN_SPLIT_RATIO..=MAX_SPLIT_RATIO;
                if let Some((gain, milli)) = best_value(range, frame_at, current, target, slack)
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
            self.areas
                .entry(self.area_key(self.workspace, output))
                .or_default()
                .bsp = Some(tree);
        }
        moved
    }

    /// Moves the line weight a pointer resize dragged in a layout with
    /// resizable lines (`4column-*`, `grid`), and keeps it there.
    ///
    /// Same contract as [`Self::resize_bsp_split`]: the weight is recovered
    /// by evaluating the layout engine itself, and it lives in the state so
    /// the next retile keeps it. A line gives its neighbour what it loses, so
    /// only the edge between the two moves. Returns whether a weight moved:
    /// `false` for another layout, an unknown or untiled window, a frame the
    /// layout already reproduces, or one no weight gives.
    pub fn resize_line_weights(&mut self, window: WindowId, target: Rect) -> bool {
        let Some((_, output)) = self.resizable_window(window) else {
            return false;
        };
        let layout = self.effective(Some(output)).layout();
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
        let options = self.effective(Some(output)).options;
        let stored = self
            .areas
            .get(&self.area_key(self.workspace, output))
            .and_then(|area| area.weights.get(&layout))
            .filter(|w| w.len() == slots);
        let current_weights = stored.map_or_else(
            || vec![DEFAULT_WEIGHT; slots],
            |weights| scaled_down(weights),
        );
        let frames_in = |weights: &[u16]| -> Option<Vec<Rect>> {
            let placements = self
                .shown_arrangement(output, options, None, Some(weights))
                .ok()?
                .2;
            Some(placements.iter().map(|placement| placement.frame).collect())
        };
        let frame_in = |weights: &[u16]| frames_in(weights)?.get(index).copied();
        // `weight` for `slot`, and what is left of the two for the next slot:
        // their sum stays, so only the edge between them moves.
        let candidate = |base: &[u16], slot: usize, weight: u16| {
            let mut weights = base.to_vec();
            weights[slot + 1] = base[slot] + base[slot + 1] - weight;
            weights[slot] = weight;
            weights
        };
        let slack = landing_slack(work_area);
        // A corner drag moves both axes, and one weight moves one axis: each
        // round fixes the axis that gains most, until the frame is reproduced
        // or nothing gets closer.
        let mut weights = current_weights;
        let mut moved = false;
        for _ in 0..MAX_WEIGHT_ROUNDS {
            let Some(before) = frames_in(&weights) else {
                break;
            };
            let current = before[index];
            if frame_distance(current, target, true, true) <= RESIZE_TOLERANCE {
                break;
            }
            // Two slots of different lines can give the frame as well, by
            // shifting both lines: the move that disturbs the fewest windows
            // is the edge the pointer holds.
            let best = (0..slots - 1)
                .filter_map(|slot| {
                    let both = weights[slot] + weights[slot + 1];
                    let low = MIN_WEIGHT.max(both.saturating_sub(MAX_WEIGHT));
                    let frame_at = |weight| frame_in(&candidate(&weights, slot, weight));
                    let range = low..=both.saturating_sub(low);
                    let (gain, weight) = best_value(range, frame_at, current, target, slack)?;
                    let next = candidate(&weights, slot, weight);
                    let after = frames_in(&next)?;
                    let disturbed = before.iter().zip(&after).filter(|(a, b)| a != b).count();
                    Some((disturbed, std::cmp::Reverse(gain), next))
                })
                .min_by_key(|(disturbed, gain, _)| (*disturbed, *gain));
            let Some((.., next)) = best else {
                break;
            };
            weights = next;
            moved = true;
        }
        if moved {
            self.areas
                .entry(self.area_key(self.workspace, output))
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
        if self.derived_inner_divider(output, window, target) {
            return None;
        }
        let work_area = self.output_work_area(output)?;
        let tiles = self.tiles_for_output(output);
        let index = tiles.iter().position(|tile| tile.window == window)?;
        let options = self.effective(Some(output)).options;
        let (shown_layout, shown_options, _) =
            self.shown_arrangement(output, options, None, None).ok()?;
        let derived_main = (shown_layout != self.effective(Some(output)).layout()
            || shown_options.main_pane_count != options.main_pane_count)
            && index < shown_options.main_pane_count;
        let frame_at = |ratio: f64| {
            let mut options = options;
            options.main_pane_ratio = ratio;
            self.shown_arrangement(output, options, None, None)
                .ok()?
                .2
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
        // A snapshot can already contain the final event. In that case only
        // the current layout tells us which edges still need to move.
        let current = frame_at(options.main_pane_ratio)?;
        let read_first = snapshot.observed.frame == Some(target);
        let drag = Drag {
            previous: if read_first {
                Some(current)
            } else {
                snapshot.observed.frame
            },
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
        let current_error = drag.error(current);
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
        // The nearest ratio to a frame no ratio gives is a limit, not a drag.
        let slack = landing_slack(work_area);
        if best_error > slack && !derived_main {
            return None;
        }
        // Midpoint of the best plateau keeps the ratio stable across rounds.
        let middle = (first + last) / 2;
        let reached = frames[(middle - MIN_RATIO_MILLI) as usize].unwrap_or(first_frame);
        // A repeated release can also match the snapshot. Without the old
        // observation, never move a split to fit just the opposite edge.
        if read_first
            && frame_distance(reached, target, drag.adjust_width, drag.adjust_height) > slack
            && !derived_main
        {
            return None;
        }
        if drag.slid(reached, slack) {
            return None;
        }
        Some((f64::from(first) + f64::from(last)) / 2000.0)
    }
}
