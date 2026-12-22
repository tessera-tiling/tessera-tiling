// SPDX-License-Identifier: GPL-3.0-or-later
//! Stateful BSP tree, and the one BSP projection the stateless layout shares.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::geometry::Rect;
use crate::layout::compute::SplitInput;
use crate::layout::split::{
    column_ceiling, column_floor, divide_at, make_frame, summed_floor, window_ceiling, window_floor,
};
use crate::layout::{LayoutError, WindowId};

/// Default split position, in thousandths of the area given to the first side.
pub const DEFAULT_SPLIT_RATIO: u16 = 500;
/// Smallest split position a drag or a stored value may set.
pub const MIN_SPLIT_RATIO: u16 = 100;
/// Largest split position a drag or a stored value may set.
pub const MAX_SPLIT_RATIO: u16 = 900;

/// Stateful BSP arrangement for one caller-owned tiling scope.
///
/// Dwindle: the first window takes the first half of the area and every later
/// window recurses into the second half, so the tree is the chain of its
/// windows in order, with one split position per link. Keep one instance per
/// workspace/output scope. The core does not assign a scope or persist this
/// state; callers own that lifecycle.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct BspTree {
    windows: Vec<WindowId>,
    /// The share (thousandths) the first side of each split takes; split `i`
    /// separates `windows[i]` from the windows after it.
    ratios: Vec<u16>,
    /// Per-split orientation flip flags (`true` inverts landscape/portrait split direction).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    flipped: Vec<bool>,
    /// Split positions read from storage that no tree of this shape has
    /// received yet: windows join one by one, so they wait until the tree has
    /// as many splits as they describe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    remembered: Vec<u16>,
    /// Flip flags read from storage, which wait as `remembered` does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    remembered_flips: Vec<bool>,
}

impl BspTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn windows(&self) -> Vec<WindowId> {
        self.windows.clone()
    }

    /// Exchanges window identities while preserving the tree shape.
    pub fn swap_windows(&mut self, first: WindowId, second: WindowId) -> bool {
        let positions = (
            self.windows.iter().position(|id| *id == first),
            self.windows.iter().position(|id| *id == second),
        );
        let (Some(one), Some(two)) = positions else {
            return false;
        };
        self.windows.swap(one, two);
        one != two
    }

    /// Gives the leaf of `old` to `new`. A leaf that `new` kept from an earlier stay goes.
    pub(crate) fn replace_window(&mut self, old: WindowId, new: WindowId) {
        if !self.contains(old) {
            return;
        }
        self.remove(new);
        if let Some(leaf) = self.windows.iter_mut().find(|id| **id == old) {
            *leaf = new;
        }
    }

    pub fn contains(&self, window: WindowId) -> bool {
        self.windows.contains(&window)
    }

    /// Adds `window` as the newest leaf: it splits the last leaf of the tree
    /// (dwindle), never the focused one, so the shape depends only on the
    /// order the windows arrived in.
    pub fn insert(&mut self, window: WindowId) -> bool {
        if self.contains(window) {
            return false;
        }
        if !self.windows.is_empty() {
            self.ratios.push(DEFAULT_SPLIT_RATIO);
            if !self.flipped.is_empty() {
                self.flipped.push(false);
            }
        }
        self.windows.push(window);
        self.apply_remembered();
        true
    }

    /// Removes `window`; its neighbour takes over the space of the split that
    /// held both, and every other split keeps its position.
    pub fn remove(&mut self, window: WindowId) -> bool {
        let Some(index) = self.windows.iter().position(|id| *id == window) else {
            return false;
        };
        self.windows.remove(index);
        let split = index.min(self.windows.len().saturating_sub(1));
        if split < self.ratios.len() {
            self.ratios.remove(split);
        }
        if split < self.flipped.len() {
            self.flipped.remove(split);
        }
        true
    }

    pub fn placements(&self, area: Rect) -> Result<Vec<(WindowId, Rect)>, LayoutError> {
        self.placements_with_floors(area, &[], &[], &[], &[])
    }

    /// [`Self::placements`] where each split also keeps the learned width and
    /// height floors and ceilings of the windows on its two sides; all slices
    /// are indexed by tree order.
    pub(crate) fn placements_with_floors(
        &self,
        area: Rect,
        floors: &[u32],
        height_floors: &[u32],
        ceilings: &[u32],
        height_ceilings: &[u32],
    ) -> Result<Vec<(WindowId, Rect)>, LayoutError> {
        let frames = cascade_with_flips(
            area,
            self.windows.len(),
            &self.ratios,
            &self.flipped,
            (floors, height_floors, ceilings, height_ceilings),
        )?;
        Ok(self.windows.iter().copied().zip(frames).collect())
    }

    /// Resets all split ratios to `DEFAULT_SPLIT_RATIO`, those that wait for a window too.
    pub fn equalize(&mut self) {
        self.ratios.fill(DEFAULT_SPLIT_RATIO);
        self.remembered.clear();
    }

    /// Flips the split orientation at `index`. Returns `false` if `index` is out of bounds.
    pub fn flip_split(&mut self, index: usize) -> bool {
        if index >= self.split_count() {
            return false;
        }
        if self.flipped.len() < self.split_count() {
            self.flipped.resize(self.split_count(), false);
        }
        self.flipped[index] = !self.flipped[index];
        true
    }

    /// The position of every split, in thousandths of the area the first side
    /// takes.
    pub fn split_ratios(&self) -> Vec<u16> {
        self.ratios.clone()
    }

    /// The positions to store: those that still wait for their windows, unless a split of
    /// the tree was moved meanwhile.
    pub fn stored_ratios(&self) -> &[u16] {
        if self.remembered.is_empty() || self.ratios.iter().any(|r| *r != DEFAULT_SPLIT_RATIO) {
            &self.ratios
        } else {
            &self.remembered
        }
    }

    /// The flip flags to store, by the rule of [`Self::stored_ratios`].
    pub fn stored_flips(&self) -> &[bool] {
        if self.remembered_flips.is_empty() || self.flipped.contains(&true) {
            &self.flipped
        } else {
            &self.remembered_flips
        }
    }

    /// How many splits the tree has: one fewer than its windows.
    pub fn split_count(&self) -> usize {
        self.windows.len().saturating_sub(1)
    }

    /// Sets the position of the split at `index`, clamped to the usable
    /// range. Returns whether the stored position changed.
    pub fn set_split_ratio(&mut self, index: usize, milli: u16) -> bool {
        let milli = milli.clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO);
        self.ratios
            .get_mut(index)
            .is_some_and(|current| std::mem::replace(current, milli) != milli)
    }

    /// The splits whose position moves the edges of `window`, nearest first.
    pub fn splits_above(&self, window: WindowId) -> Vec<usize> {
        let Some(index) = self.windows.iter().position(|id| *id == window) else {
            return Vec::new();
        };
        match self.split_count().checked_sub(1) {
            Some(last) => (0..=index.min(last)).rev().collect(),
            None => Vec::new(),
        }
    }

    /// Adopts the split positions read from storage.
    ///
    /// They apply once the tree has exactly as many splits as `ratios`
    /// describes (a restored session adds its windows one by one) and are
    /// forgotten once it has more. Values are clamped to the usable range.
    pub fn remember(&mut self, ratios: &[u16]) {
        self.remembered = ratios
            .iter()
            .map(|milli| (*milli).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO))
            .collect();
        self.apply_remembered();
    }

    /// Adopts the flip flags read from storage, by the rule of [`Self::remember`].
    pub fn remember_flips(&mut self, flips: &[bool]) {
        self.remembered_flips = flips.to_vec();
        self.apply_remembered();
    }

    fn apply_remembered(&mut self) {
        let splits = self.split_count();
        if self.remembered_flips.len() < splits {
            self.remembered_flips.clear();
        } else if self.remembered_flips.len() == splits && splits > 0 {
            self.flipped = std::mem::take(&mut self.remembered_flips);
        }
        if self.remembered.len() < splits {
            self.remembered.clear();
        } else if self.remembered.len() == splits && splits > 0 {
            for (index, milli) in std::mem::take(&mut self.remembered).into_iter().enumerate() {
                self.set_split_ratio(index, milli);
            }
        }
    }
}

/// The frames of a default dwindle chain of `input.count` windows.
pub(super) fn default_frames(input: SplitInput<'_>) -> Result<Vec<Rect>, LayoutError> {
    cascade(
        input.area,
        input.count,
        &[],
        (
            input.floor_columns,
            input.floor_rows,
            input.ceiling_columns,
            input.ceiling_rows,
        ),
    )
}

/// How the floors of the windows in one half of a split make the floor of the
/// half.
type HalfFloor = fn(&[u32], Range<usize>) -> u32;

/// The bounds a cascade splits with: one slice per axis and kind, indexed by
/// window order, and the rule that makes a half's floor from the floors of the
/// windows it holds.
struct CascadeFloors<'a> {
    floors: &'a [u32],
    height_floors: &'a [u32],
    ceilings: &'a [u32],
    height_ceilings: &'a [u32],
    half_floor: HalfFloor,
}

/// Cascades `area` over `count` windows: the window at `index` takes the first
/// half of what is left, at `ratios[index]` (the default past the end of the
/// slice), and the rest recurses into the second half.
///
/// The floor of a half is taken as the largest floor of its windows and, when
/// that leaves no room, as the sum of them. A half is split again, and its
/// windows need the largest floor if they stack across the split just made
/// and the sum if they sit side by side along it. A half goes side by side
/// when it is wider than tall, a shape that the split decides and only the
/// layout run knows. The largest floor is the model every layout so far was
/// computed with, so a layout that fit keeps its frames; the sum is the second
/// attempt, for the layouts that did not. Ceilings ride along: a half's
/// ceiling is the tightest ceiling of its windows (zero means unlimited).
fn cascade(
    area: Rect,
    count: usize,
    ratios: &[u16],
    floors: (&[u32], &[u32], &[u32], &[u32]),
) -> Result<Vec<Rect>, LayoutError> {
    cascade_with_flips(area, count, ratios, &[], floors)
}

fn cascade_with_flips(
    area: Rect,
    count: usize,
    ratios: &[u16],
    flipped: &[bool],
    floors: (&[u32], &[u32], &[u32], &[u32]),
) -> Result<Vec<Rect>, LayoutError> {
    let (width_floors, height_floors, width_ceilings, height_ceilings) = floors;
    let largest = CascadeFloors {
        floors: width_floors,
        height_floors,
        ceilings: width_ceilings,
        height_ceilings,
        half_floor: column_floor,
    };
    let summed = CascadeFloors {
        floors: width_floors,
        height_floors,
        ceilings: width_ceilings,
        height_ceilings,
        half_floor: summed_floor,
    };
    match cascade_with(area, count, ratios, flipped, largest) {
        Err(LayoutError::FloorsExceedArea) => cascade_with(area, count, ratios, flipped, summed)
            .map_err(|_| LayoutError::FloorsExceedArea),
        result => result,
    }
}

fn cascade_with(
    area: Rect,
    count: usize,
    ratios: &[u16],
    flipped: &[bool],
    strategy: CascadeFloors<'_>,
) -> Result<Vec<Rect>, LayoutError> {
    let CascadeFloors {
        floors,
        height_floors,
        ceilings,
        height_ceilings,
        half_floor,
    } = strategy;
    let mut frames = Vec::with_capacity(count);
    let mut frame = area;
    for index in 0..count {
        if index + 1 == count {
            frames.push(frame);
            break;
        }
        let rest = index + 1..count;
        let (first, rest_frame) = split_bsp(
            frame,
            (
                window_floor(floors, index),
                window_floor(height_floors, index),
            ),
            (
                half_floor(floors, rest.clone()),
                half_floor(height_floors, rest.clone()),
            ),
            (
                window_ceiling(ceilings, index),
                window_ceiling(height_ceilings, index),
            ),
            (
                column_ceiling(ceilings, rest.clone()),
                column_ceiling(height_ceilings, rest),
            ),
            ratios.get(index).copied().unwrap_or(DEFAULT_SPLIT_RATIO),
            flipped.get(index).copied().unwrap_or(false),
        )?;
        frames.push(first);
        frame = rest_frame;
    }
    Ok(frames)
}

/// Splits one BSP frame, preferring columns only for strictly landscape frames.
///
/// The first half takes `milli` thousandths of the frame. Each half carries
/// the `(width, height)` floor and ceiling of the windows it holds; the split
/// moves so that neither half is below its floor in the split direction, so
/// the floors win over the ratio, and neither half grows past its ceiling.
fn split_bsp(
    frame: Rect,
    first_floor: (u32, u32),
    rest_floor: (u32, u32),
    first_ceiling: (u32, u32),
    rest_ceiling: (u32, u32),
    milli: u16,
    flipped: bool,
) -> Result<(Rect, Rect), LayoutError> {
    if (frame.width() > frame.height()) ^ flipped {
        let floors = [first_floor.0, rest_floor.0];
        let ceilings = [first_ceiling.0, rest_ceiling.0];
        let columns = divide_at(frame.x(), frame.width(), milli, floors, ceilings)?;
        let first = make_frame(
            i64::from(columns[0].0),
            i64::from(frame.y()),
            columns[0].1,
            frame.height(),
        )?;
        let rest = make_frame(
            i64::from(columns[1].0),
            i64::from(frame.y()),
            columns[1].1,
            frame.height(),
        )?;
        Ok((first, rest))
    } else {
        let floors = [first_floor.1, rest_floor.1];
        let ceilings = [first_ceiling.1, rest_ceiling.1];
        let rows = divide_at(frame.y(), frame.height(), milli, floors, ceilings)?;
        let first = make_frame(
            i64::from(frame.x()),
            i64::from(rows[0].0),
            frame.width(),
            rows[0].1,
        )?;
        let rest = make_frame(
            i64::from(frame.x()),
            i64::from(rows[1].0),
            frame.width(),
            rows[1].1,
        )?;
        Ok((first, rest))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;

    #[test]
    fn four_windows_on_a_landscape_area_dwindle_into_a_spiral() {
        let mut tree = BspTree::new();
        for id in 1..=4 {
            tree.insert(WindowId::new(id));
        }
        let area = Rect::new(1080, 30, 2560, 1410).unwrap();
        let frames: Vec<Rect> = tree
            .placements(area)
            .unwrap()
            .into_iter()
            .map(|(_, frame)| frame)
            .collect();
        assert_eq!(
            frames,
            vec![
                Rect::new(1080, 30, 1280, 1410).unwrap(),
                Rect::new(2360, 30, 1280, 705).unwrap(),
                Rect::new(2360, 735, 640, 705).unwrap(),
                Rect::new(3000, 735, 640, 705).unwrap(),
            ]
        );
    }

    #[test]
    fn removal_drops_the_split_of_the_window_and_keeps_the_others() {
        let ids: Vec<WindowId> = (1..=4).map(WindowId::new).collect();
        let mut tree = BspTree::new();
        for id in &ids {
            tree.insert(*id);
        }
        tree.remember(&[300, 620, 700]);
        assert_eq!(tree.split_ratios(), vec![300, 620, 700]);
        assert_eq!(tree.splits_above(ids[2]), vec![2, 1, 0]);
        assert_eq!(tree.splits_above(ids[3]), vec![2, 1, 0]);

        assert!(tree.remove(ids[1]));
        assert_eq!(tree.split_ratios(), vec![300, 700]);
        assert!(tree.remove(ids[3]));
        assert_eq!(tree.split_ratios(), vec![300]);
    }

    #[test]
    fn positions_that_wait_for_their_windows_are_stored_until_a_split_changes() {
        let waiting = |windows: u64| {
            let mut tree = BspTree::new();
            tree.remember(&[300, 620]);
            for id in 1..=windows {
                tree.insert(WindowId::new(id));
            }
            tree
        };
        for windows in 0..=3 {
            assert_eq!(waiting(windows).stored_ratios(), [300, 620], "{windows}");
        }
        assert_eq!(waiting(4).stored_ratios(), [300, 620, 500]);

        let mut moved = waiting(2);
        moved.set_split_ratio(0, 700);
        assert_eq!(moved.stored_ratios(), [700]);
        let mut equal = waiting(2);
        equal.equalize();
        assert_eq!(equal.stored_ratios(), [500]);
    }

    #[test]
    fn flips_wait_for_a_tree_of_the_shape_they_describe() {
        let mut tree = BspTree::new();
        tree.remember_flips(&[false, true]);
        for (id, applied) in [(1, false), (2, false), (3, true)] {
            tree.insert(WindowId::new(id));
            assert_eq!(tree.stored_flips(), [false, true], "{id}");
            assert_eq!(tree.flipped.contains(&true), applied, "{id}");
        }
        tree.insert(WindowId::new(4));
        assert_eq!(tree.stored_flips(), [false, true, false]);
        assert!(tree.flip_split(1));
        assert_eq!(tree.stored_flips(), [false; 3]);

        let mut larger = BspTree::new();
        for id in 1..=4 {
            larger.insert(WindowId::new(id));
        }
        larger.remember_flips(&[true]);
        assert!(!larger.stored_flips().contains(&true));
    }

    #[test]
    fn insertion_dwindles_and_removal_drops_the_window() {
        let (a, b, c) = (WindowId::new(1), WindowId::new(2), WindowId::new(3));
        let mut tree = BspTree::new();
        tree.insert(a);
        tree.insert(b);
        tree.insert(c);
        let rect = Rect::new(0, 0, 800, 600).unwrap();
        let p = tree.placements(rect).unwrap();
        assert_eq!(
            p.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![a, b, c]
        );
        assert!(tree.remove(c));
        assert!(!tree.contains(c));
    }

    #[test]
    fn empty_tree_removal_and_empty_placements_are_safe() {
        let mut tree = BspTree::new();
        let id = WindowId::new(1);
        let area = Rect::new(0, 0, 800, 600).unwrap();
        assert!(!tree.remove(id));
        assert!(tree.windows().is_empty());
        assert!(tree.placements(area).unwrap().is_empty());
    }

    #[test]
    fn missing_leaf_removal_preserves_tree() {
        let (a, b, missing) = (WindowId::new(1), WindowId::new(2), WindowId::new(3));
        let mut tree = BspTree::new();
        tree.insert(a);
        tree.insert(b);
        assert!(!tree.remove(missing));
        assert_eq!(tree.windows(), vec![a, b]);
    }

    #[test]
    fn removing_root_leaf_collapses_tree_and_allows_reinsertion() {
        let (a, b, c) = (WindowId::new(1), WindowId::new(2), WindowId::new(3));
        let mut tree = BspTree::new();
        assert!(tree.insert(a));
        assert!(tree.remove(a));
        assert!(tree.windows().is_empty());
        assert!(tree.insert(b));
        assert!(tree.insert(c));
        assert_eq!(tree.windows(), vec![b, c]);
    }

    #[test]
    fn duplicate_ids_are_rejected_without_changing_the_tree() {
        let (a, b) = (WindowId::new(1), WindowId::new(2));
        let mut tree = BspTree::new();
        tree.insert(a);
        tree.insert(b);
        assert!(!tree.insert(a));
        assert_eq!(tree.windows(), vec![a, b]);
    }

    #[test]
    fn degenerate_geometry_returns_error_without_panicking() {
        let (a, b) = (WindowId::new(1), WindowId::new(2));
        let mut tree = BspTree::new();
        tree.insert(a);
        tree.insert(b);
        // Rect rejects zero dimensions at construction; a 1x1 area is valid
        // but cannot be split into two non-empty rectangles.
        let area = Rect::new(0, 0, 1, 1).unwrap();
        assert!(tree.placements(area).is_err());
    }
}
