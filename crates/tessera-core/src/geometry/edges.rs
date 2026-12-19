// SPDX-License-Identifier: GPL-3.0-or-later
//! Output edges and the bands panels reserve on them: [`Edges`], [`EdgeReservation`]
//! and the work area left inside an output.

use std::convert::TryFrom;

use super::{Insets, Rect, rect_edges};

/// A rectangle as four edges. Unlike [`Rect`] it may be empty or inverted, as the
/// rectangles an operating system reports can be.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Edges {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Edges {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The rectangle, or `None` when it is empty, inverted, or too large for `Rect`.
    pub fn to_rect(self) -> Option<Rect> {
        let width = u32::try_from(self.right.checked_sub(self.left)?).ok()?;
        let height = u32::try_from(self.bottom.checked_sub(self.top)?).ok()?;
        Rect::new(self.left, self.top, width, height)
    }

    /// How far `self` extends past `inner` on each side; a side that does not extend is `0`.
    ///
    /// This is the invisible margin of a window: `self` is the full window rectangle and
    /// `inner` the frame the user sees.
    pub fn margins_beyond(self, inner: Self) -> Insets {
        let side = |value: i32| u32::try_from(value.max(0)).unwrap_or(0);
        Insets {
            top: side(inner.top.saturating_sub(self.top)),
            right: side(self.right.saturating_sub(inner.right)),
            bottom: side(self.bottom.saturating_sub(inner.bottom)),
            left: side(inner.left.saturating_sub(self.left)),
        }
    }

    /// The rectangle that has `self` as its visible frame once `margins` are added to each side.
    pub fn outset(self, margins: Insets) -> Self {
        Self {
            left: self.left.saturating_sub_unsigned(margins.left),
            top: self.top.saturating_sub_unsigned(margins.top),
            right: self.right.saturating_add_unsigned(margins.right),
            bottom: self.bottom.saturating_add_unsigned(margins.bottom),
        }
    }
}

impl From<Rect> for Edges {
    fn from(rect: Rect) -> Self {
        Self {
            left: rect.x(),
            top: rect.y(),
            right: rect.x().saturating_add_unsigned(rect.width()),
            bottom: rect.y().saturating_add_unsigned(rect.height()),
        }
    }
}

/// The reservation a panel or dock makes along one edge of the root.
///
/// `depth` is measured from the root edge. `start..end` is the half-open range the reservation
/// spans along that edge, in root coordinates. A `depth` of `0` is no reservation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EdgeBand {
    pub depth: u32,
    pub start: u32,
    pub end: u32,
}

/// What one panel or dock takes away from the root.
///
/// Reservations are measured from the root edge, so on several monitors they cannot say which
/// monitor the panel sits on. `owner`, the panel's own rectangle, settles that: the
/// reservation applies only to monitors it overlaps. `None` applies to every monitor the
/// ranges reach.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EdgeReservation {
    pub left: EdgeBand,
    pub right: EdgeBand,
    pub top: EdgeBand,
    pub bottom: EdgeBand,
    pub owner: Option<Rect>,
}

impl EdgeReservation {
    /// This reservation without the edges that reach all the way across `root`.
    ///
    /// A band as deep as the root is wide (left, right) or tall (top, bottom) cannot be a real
    /// panel; keeping it would consume the whole desktop. Only that edge is dropped, the others
    /// of the same reservation stay.
    pub fn within(mut self, root: Rect) -> Self {
        let drop_if_spanning = |band: &mut EdgeBand, extent: u32| {
            if band.depth >= extent {
                band.depth = 0;
            }
        };
        drop_if_spanning(&mut self.left, root.width);
        drop_if_spanning(&mut self.right, root.width);
        drop_if_spanning(&mut self.top, root.height);
        drop_if_spanning(&mut self.bottom, root.height);
        self
    }
}

/// The part of `monitor` that `reservations` leave free, or `None` when they consume it all.
///
/// `root` is the whole desktop the reservations are measured against.
pub fn work_area(monitor: Rect, root: Rect, reservations: &[EdgeReservation]) -> Option<Rect> {
    let (monitor_left, monitor_top, monitor_end_x, monitor_end_y) = rect_edges(monitor);
    let (root_left, root_top, root_right, root_bottom) = rect_edges(root);
    let (monitor_right, monitor_bottom) = (monitor_end_x - 1, monitor_end_y - 1);
    let (mut left, mut top, mut right, mut bottom) =
        (monitor_left, monitor_top, monitor_end_x, monitor_end_y);
    let reaches = |band: EdgeBand, from: i64, to: i64| {
        band.depth > 0
            && band.start < band.end
            && i64::from(band.end) > from
            && i64::from(band.start) <= to
    };
    for reservation in reservations {
        if reservation
            .owner
            .is_some_and(|owner| owner.intersection(monitor).is_none())
        {
            continue;
        }
        if reaches(reservation.left, monitor_top, monitor_bottom) {
            left = left.max(root_left + i64::from(reservation.left.depth));
        }
        if reaches(reservation.right, monitor_top, monitor_bottom) {
            right = right.min(root_right - i64::from(reservation.right.depth));
        }
        if reaches(reservation.top, monitor_left, monitor_right) {
            top = top.max(root_top + i64::from(reservation.top.depth));
        }
        if reaches(reservation.bottom, monitor_left, monitor_right) {
            bottom = bottom.min(root_bottom - i64::from(reservation.bottom.depth));
        }
    }
    Rect::new(
        i32::try_from(left).ok()?,
        i32::try_from(top).ok()?,
        u32::try_from(right - left).ok()?,
        u32::try_from(bottom - top).ok()?,
    )
}

/// [`work_area`], or the whole `monitor` when the reservations consume it.
pub fn work_area_or_frame(monitor: Rect, root: Rect, reservations: &[EdgeReservation]) -> Rect {
    work_area(monitor, root, reservations).unwrap_or(monitor)
}
