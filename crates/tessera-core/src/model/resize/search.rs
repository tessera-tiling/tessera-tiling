// SPDX-License-Identifier: GPL-3.0-or-later
//! The searches behind the resize solvers: the ratio plateau, the pointer drag and
//! the distance a candidate frame is from the dragged target.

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
        } else if error == best_error {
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
fn moved_edges_land(current: Rect, reached: Rect, target: Rect, slack: i64) -> bool {
    [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .all(|(far, vertical)| {
            let edge = |frame: Rect| frame_edge(frame, far, vertical);
            edge(reached) == edge(current) || (edge(reached) - edge(target)).abs() <= slack
        })
}

/// The value, among `values` (one per entry of `frames`), that brings the
/// dragged frame closest to `target`, with how much closer than `current` it
/// gets; `None` when no value gains more than the tolerance, or when the
/// closest one still leaves an edge it moves more than `slack` from `target`:
/// the nearest value to a frame the layout cannot give is a limit, not a drag.
///
/// Only the axes the parameter can move say how good a value is, and the
/// midpoint of the best plateau keeps the position stable across rounds.
pub(super) fn best_value(
    values: impl Iterator<Item = u16>,
    frames: &[Option<Rect>],
    current: Rect,
    target: Rect,
    slack: i64,
) -> Option<(i64, u16)> {
    let first_frame = frames.iter().flatten().next().copied()?;
    let width = frames
        .iter()
        .flatten()
        .any(|frame| frame.width() != first_frame.width() || frame.x() != first_frame.x());
    let height = frames
        .iter()
        .flatten()
        .any(|frame| frame.height() != first_frame.height() || frame.y() != first_frame.y());
    let mut lowest = i64::MAX;
    let mut plateau: Option<(u16, u16, Rect)> = None;
    for (value, frame) in values.zip(frames) {
        let Some(frame) = *frame else {
            continue;
        };
        let error = frame_distance(frame, target, width, height);
        if error < lowest {
            (lowest, plateau) = (error, Some((value, value, frame)));
        } else if error == lowest {
            plateau = plateau.map(|(first, _, nearest)| (first, value, nearest));
        }
    }
    let (first, last, nearest) = plateau?;
    let gain = frame_distance(current, target, width, height) - lowest;
    (gain > RESIZE_TOLERANCE && moved_edges_land(current, nearest, target, slack))
        .then(|| (gain, u16::midpoint(first, last)))
}
