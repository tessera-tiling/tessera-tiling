// SPDX-License-Identifier: GPL-3.0-or-later
//! Anchored and hung surfaces: where a popup or sheet sits against its anchor.

use super::*;

/// Where an overlay sits over the window it belongs to. The node declares it; the library
/// places the native surface there and decides no side, no centring and no distance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Anchor {
    /// Centred over its owner window, in both directions, and kept inside the work area of
    /// the screen it opens on (a question, a sheet, a dialog).
    Center,
    /// Centred across, against the bottom edge of its owner window, `EdgeGap` above it (a
    /// toast).
    BottomCenter(EdgeGap),
    /// Centred across, hung from the top edge of its owner window with no gap (a sheet).
    TopCenter,
}

/// The drawn value that names the distance between an overlay and the edge it sits against.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EdgeGap {
    /// `toast.edge_gap`.
    Toast,
}

impl EdgeGap {
    /// The distance in logical pixels: the library only converts the unit.
    pub const fn distance(self, drawn: &DrawnValues) -> u32 {
        match self {
            Self::Toast => drawn.toast.edge_gap,
        }
    }
}

/// Where an overlay hangs from the node it belongs to, when it floats there and not over its
/// window (an [`Anchor`] is over the window). The node declares it; the library places the
/// native surface at [`hung_rect`] and decides no side, no distance and no width.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hang {
    /// Under the field it belongs to: its left edge on that of the field, `gap` under the
    /// bottom edge, `wider` wider than the field (the list of search hits).
    Below { gap: Spacing, wider: Measure },
    /// Over the bottom of the page it belongs to: `gap` above its bottom edge, `sides` in from
    /// both its sides, as wide as what they leave (the bar of the selection).
    Bottom { gap: Spacing, sides: Spacing },
}

/// The top-left corner and the size of an overlay `height` tall that hangs as `hang` says from
/// `from`, the screen rect of the node it hangs from (the field, or the page). The corner is a
/// screen place with y growing downwards, as for [`anchored_origin`]; a library converts it to
/// the axes of its toolkit and adds nothing to it.
pub fn hung_rect(
    hang: Hang,
    from: ScreenRect,
    height: u32,
    table: &impl TranslationTable,
) -> (Point, Size) {
    let bottom = i64::from(from.y()) + i64::from(from.height());
    let (x, y, width) = match hang {
        Hang::Below { gap, wider } => (
            i64::from(from.x()),
            bottom + i64::from(table.spacing(gap)),
            from.width().saturating_add(table.metric(wider)),
        ),
        Hang::Bottom { gap, sides } => {
            let side = table.spacing(sides);
            (
                i64::from(from.x()) + i64::from(side),
                bottom - i64::from(table.spacing(gap)) - i64::from(height),
                from.width().saturating_sub(side.saturating_mul(2)),
            )
        }
    };
    (
        Point::new(saturated(x), saturated(y)),
        Size { width, height },
    )
}

/// The room the page leaves under its content for an overlay `height` tall that hangs as `hang`
/// says: a bar over the bottom of the page covers the last of what scrolls under it, so the
/// page ends that much lower, and the reader can scroll the content clear of the bar. Nothing
/// for an overlay that hangs under a field.
pub fn hung_reserve(hang: Hang, height: u32, table: &impl TranslationTable) -> u32 {
    match hang {
        Hang::Below { .. } => 0,
        Hang::Bottom { gap, .. } => height.saturating_add(table.spacing(gap)),
    }
}

/// The room the page leaves under its content for a notice `height` tall that floats as
/// `anchor` says: one at the foot of the window covers the last of what scrolls under it for as
/// long as it is shown, so the page ends that much lower and the reader can scroll the content
/// clear of it. A notice centred on the window leaves nothing.
pub fn floated_reserve(anchor: Anchor, height: u32, drawn: &DrawnValues) -> u32 {
    match anchor {
        Anchor::BottomCenter(gap) => height.saturating_add(gap.distance(drawn)),
        Anchor::Center | Anchor::TopCenter => 0,
    }
}

/// Resolve the placement of an attached secondary surface from its design values.
pub fn sheet_layout(layout: &LayoutSpec, drawn: &DrawnValues) -> LayoutSpec {
    LayoutSpec {
        anchor: Some(drawn.sheet_anchor),
        ..*layout
    }
}

/// The top-left corner of an overlay `size` large that sits as `anchor` says over `owner`,
/// the screen rect of its owner window (a [`Rect`] of this module is a frame inside a
/// surface, not a screen place). [`Anchor::Center`] centres it on `owner` and, when the
/// `work` area of the screen it opens on is known, keeps it inside it; an overlay bigger than
/// `work` sits at its top left corner. [`Anchor::BottomCenter`] centres it across `owner`
/// with its bottom edge `EdgeGap` above the bottom edge of `owner`, and is not clamped.
/// [`Anchor::TopCenter`] centres it across `owner` with its top edge on that of `owner`. A
/// library places the native surface at this point and adds nothing to it.
pub fn anchored_origin(
    anchor: Anchor,
    owner: ScreenRect,
    work: Option<ScreenRect>,
    size: Size,
    drawn: &DrawnValues,
) -> Point {
    let (width, height) = (i64::from(size.width), i64::from(size.height));
    let across = i64::from(owner.x()) + (i64::from(owner.width()) - width).div_euclid(2);
    let (x, y) = match anchor {
        Anchor::Center => {
            let down = i64::from(owner.y()) + (i64::from(owner.height()) - height).div_euclid(2);
            work.map_or((across, down), |work| {
                (
                    inside(across, width, work.x(), work.width()),
                    inside(down, height, work.y(), work.height()),
                )
            })
        }
        Anchor::BottomCenter(gap) => (
            across,
            i64::from(owner.y()) + i64::from(owner.height())
                - i64::from(gap.distance(drawn))
                - height,
        ),
        Anchor::TopCenter => (across, i64::from(owner.y())),
    };
    Point::new(saturated(x), saturated(y))
}

/// `start` moved so that `extent` fits in `room` from `from`; at `from` when it does not fit.
pub(super) fn inside(start: i64, extent: i64, from: i32, room: u32) -> i64 {
    let from = i64::from(from);
    start.min(from + i64::from(room) - extent).max(from)
}

pub(super) fn saturated(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}
