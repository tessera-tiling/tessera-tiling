// SPDX-License-Identifier: GPL-3.0-or-later
//! The searches behind the resize solvers: the ratio plateau, the pointer drag and
//! the distance a candidate frame is from the dragged target.

use std::ops::RangeInclusive;

use super::{MAX_RATIO_MILLI, MIN_RATIO_MILLI, RESIZE_TOLERANCE};
use crate::geometry::Rect;

/// Coordinate of one edge of `frame` along an axis (`far` = right/bottom).
fn frame_edge(frame: Rect, far: bool, vertical: bool) -> i64 {
    let (origin, length) = if vertical {
        (frame.y(), frame.height())
    } else {
        (frame.x(), frame.width())
    };
    i64::from(origin) + if far { i64::from(length) } else { 0 }
}

/// The ratio-plateau with the lowest `error`: `(error, first, last)` in
/// thousandths, over the ratios whose frame exists.
pub(super) fn best_ratio_plateau(
    frames: &[Option<Rect>],
    error: impl Fn(Rect) -> i64,
) -> (i64, u32, u32) {
    let mut best_error = i64::MAX;
    let mut first = MIN_RATIO_MILLI;
    let mut last = MIN_RATIO_MILLI;
    for (milli, frame) in (MIN_RATIO_MILLI..=MAX_RATIO_MILLI).zip(frames) {
        let Some(frame) = *frame else {
            continue;
        };
        let error = error(frame);
        if error < best_error {
            best_error = error;
            first = milli;
            last = milli;
        } else if error == best_error && milli == last + 1 {
            last = milli;
        }
    }
    (best_error, first, last)
}

/// A pointer resize judged against what a ratio can adjust.
///
/// The edges the pointer moved are the ones the frame must reproduce: a
/// layout with one ratio cannot give a secondary window the width it was
/// dragged to without moving the border the user grabbed the wrong way, so
/// matching the size alone drags that border against the pointer (and the
/// main column by twice the drag). The edges moved are read against the frame
/// the window reported before this event (without one, the size is what is
/// matched). During a drag that is the previous live step, and the release
/// repeats the last step: nothing moved, so the ratio the step set already
/// stands.
pub(super) struct Drag {
    pub(super) previous: Option<Rect>,
    pub(super) target: Rect,
    pub(super) adjust_width: bool,
    pub(super) adjust_height: bool,
}

impl Drag {
    pub(super) fn moved(&self, far: bool, vertical: bool) -> bool {
        self.previous.is_some_and(|previous| {
            frame_edge(previous, far, vertical).abs_diff(frame_edge(self.target, far, vertical))
                > RESIZE_TOLERANCE.unsigned_abs()
        })
    }

    pub(super) fn adjustable_edge_moved(&self) -> bool {
        [false, true].into_iter().any(|far| {
            (self.adjust_width && self.moved(far, false))
                || (self.adjust_height && self.moved(far, true))
        })
    }

    fn axis_error(&self, frame: Rect, vertical: bool, size: i64) -> i64 {
        let (near, far) = (self.moved(false, vertical), self.moved(true, vertical));
        if !near && !far {
            return size;
        }
        [(false, near), (true, far)]
            .into_iter()
            .filter(|&(_, moved)| moved)
            .map(|(far, _)| {
                frame_edge(frame, far, vertical).abs_diff(frame_edge(self.target, far, vertical))
                    as i64
            })
            .sum()
    }

    pub(super) fn error(&self, frame: Rect) -> i64 {
        let mut error = 0;
        if self.adjust_width {
            let size = i64::from(frame.width().abs_diff(self.target.width()));
            error += self.axis_error(frame, false, size);
        }
        if self.adjust_height {
            let size = i64::from(frame.height().abs_diff(self.target.height()));
            error += self.axis_error(frame, true, size);
        }
        error
    }

    /// A frame that reproduces the dragged size but neither of its edges on
    /// an axis is a slide of the whole window (a ratio that moves its
    /// neighbours instead): the drag is not a ratio. One edge held is the
    /// edge the user grabbed (or the one that stayed), so the drag stands.
    pub(super) fn slid(&self, reached: Rect, slack: i64) -> bool {
        let slid_on = |adjustable: bool, vertical: bool| {
            let span = |frame: Rect| {
                (
                    frame_edge(frame, false, vertical),
                    frame_edge(frame, true, vertical),
                )
            };
            let (goal, got) = (span(self.target), span(reached));
            adjustable && (goal.0 - got.0).abs() > slack && (goal.1 - got.1).abs() > slack
        };
        slid_on(self.adjust_width, false) || slid_on(self.adjust_height, true)
    }
}

/// How far `frame` is from `target`, over the axes asked for: the distance of
/// both edges of each axis, so growing a window on the edge the pointer did
/// not drag never counts as reproducing the drag.
pub(super) fn frame_distance(frame: Rect, target: Rect, width: bool, height: bool) -> i64 {
    let edges = |start: i32, length: u32, target_start: i32, target_length: u32| {
        let end = i64::from(start) + i64::from(length);
        let target_end = i64::from(target_start) + i64::from(target_length);
        (i64::from(start) - i64::from(target_start)).abs() + (end - target_end).abs()
    };
    let mut error = 0;
    if width {
        error += edges(frame.x(), frame.width(), target.x(), target.width());
    }
    if height {
        error += edges(frame.y(), frame.height(), target.y(), target.height());
    }
    error
}

/// Pixels an edge may end from the pointer and still count as following it, in
/// `work_area`: a parameter moves an edge in steps of about a thousandth of it.
pub(super) fn landing_slack(work_area: Rect) -> i64 {
    RESIZE_TOLERANCE.max(i64::from(work_area.width().max(work_area.height())) / 500) + 1
}

/// Whether every edge that differs between `current` and `reached` ends within
/// `slack` of `target`. An edge the change leaves alone says nothing: a client
/// that rounds its size never fills its tile.
pub(super) fn moved_edges_land(current: Rect, reached: Rect, target: Rect, slack: i64) -> bool {
    [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .all(|(far, vertical)| {
            let edge = |frame: Rect| frame_edge(frame, far, vertical);
            edge(reached) == edge(current) || (edge(reached) - edge(target)).abs() <= slack
        })
}

/// Steps one pass of [`best_value`] takes across its range.
const SEARCH_STEPS: u16 = 32;

/// The value of `range` whose frame, as `frame_at` computes it, is closest to
/// `target`, with how much closer than `current` it gets; `None` when no value
/// gains more than the tolerance, or when the closest one still leaves an edge
/// it moves more than `slack` from `target`: the nearest value to a frame the
/// layout cannot give is a limit, not a drag.
///
/// A drag asks at every step and each frame is a whole layout, so the values
/// are not all tried: an edge follows the value one way, so each pass samples
/// the range and the next one looks closer around the nearest sample, down to
/// whole values. Only the axes the parameter can move say how good a value is,
/// and the midpoint of the best plateau keeps the position stable across
/// rounds.
pub(super) fn best_value(
    range: RangeInclusive<u16>,
    frame_at: impl Fn(u16) -> Option<Rect>,
    current: Rect,
    target: Rect,
    slack: i64,
) -> Option<(i64, u16)> {
    let (mut low, mut high) = range.into_inner();
    let mut axes = None;
    loop {
        let step = (high.checked_sub(low)? / SEARCH_STEPS).max(1);
        let samples: Vec<(u16, Rect)> = (low..=high)
            .step_by(usize::from(step))
            .chain([high])
            .filter_map(|value| Some((value, frame_at(value)?)))
            .collect();
        let (width, height) = *axes.get_or_insert_with(|| {
            let differs = |edge: fn(Rect) -> (i32, u32)| {
                samples
                    .windows(2)
                    .any(|pair| edge(pair[0].1) != edge(pair[1].1))
            };
            (
                differs(|frame| (frame.x(), frame.width())),
                differs(|frame| (frame.y(), frame.height())),
            )
        });
        let error = |frame: Rect| frame_distance(frame, target, width, height);
        let lowest = samples.iter().map(|(_, frame)| error(*frame)).min()?;
        let mut plateau = samples.iter().filter(|(_, frame)| error(*frame) == lowest);
        let &(first, nearest) = plateau.next()?;
        let last = plateau.next_back().map_or(first, |(value, _)| *value);
        let middle = u16::midpoint(first, last);
        if step == 1 {
            let gain = frame_distance(current, target, width, height) - lowest;
            return (gain > RESIZE_TOLERANCE && moved_edges_land(current, nearest, target, slack))
                .then_some((gain, middle));
        }
        low = low.max(middle.saturating_sub(step));
        high = high.min(middle.saturating_add(step));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// A drag runs the search for every slot at every step, so what it costs must not follow
    /// the size of the weights.
    #[test]
    fn the_search_lands_on_the_pixel_with_few_layouts_whatever_the_range() {
        for high in [900_u16, 10_000, 19_900] {
            let layouts = Cell::new(0);
            let width_at = |value: u16| u32::from(value) * 3000 / u32::from(high);
            let frame = |width: u32| Rect::new(0, 0, width, 1000).unwrap();
            for target in (400..2900).step_by(7) {
                layouts.set(0);
                let (_, value) = best_value(
                    100..=high,
                    |value| {
                        layouts.set(layouts.get() + 1);
                        Some(frame(width_at(value)))
                    },
                    frame(3000),
                    frame(target),
                    7,
                )
                .unwrap();
                let nearest = (100..=high)
                    .map(|value| width_at(value).abs_diff(target))
                    .min();
                assert_eq!(Some(width_at(value).abs_diff(target)), nearest, "{target}");
                assert!(layouts.get() <= 130, "{} layouts for {high}", layouts.get());
            }
        }
    }
}
