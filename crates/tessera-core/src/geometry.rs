// SPDX-License-Identifier: GPL-3.0-or-later
use std::convert::TryFrom;
mod edges;
mod frames;
mod monitors;
mod scale;
mod space;
pub use edges::{EdgeBand, EdgeReservation, Edges, work_area, work_area_or_frame};
pub use frames::{
    FractionalFrame, FrameError, bottom_left_frame_to_top_left, rounded_coordinate,
    rounded_dimension, screen_frame_to_rect,
};
pub use monitors::{
    HudOutput, LayoutError, LayoutMonitor, LayoutPlace, MonitorBounds, PlacedOrigin,
    disambiguate_monitor_names, hud_origin, layout_place, monitor_for, monitor_for_observed,
    place_layout,
};
pub use scale::{CoordinateError, DpiError, Point, RationalScale, Rotation};
pub use space::CoordinateSpace;

/// A spatial or circular direction.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
    Clockwise,
    CounterClockwise,
}

/// A 2D cardinal direction.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CardinalDirection {
    Left,
    Right,
    Up,
    Down,
}

impl From<CardinalDirection> for Direction {
    fn from(direction: CardinalDirection) -> Self {
        match direction {
            CardinalDirection::Left => Self::Left,
            CardinalDirection::Right => Self::Right,
            CardinalDirection::Up => Self::Up,
            CardinalDirection::Down => Self::Down,
        }
    }
}

/// Distances from each edge of a rectangle.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Insets {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

/// Logical-pixel grab slack around a dropped window.
pub const DROP_GRAB_SLACK: u32 = 10;

/// A non-empty integer rectangle in screen-root coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "RectFields")]
pub struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// The fields a [`Rect`] is read from: the rectangle is built through [`Rect::new`], so an
/// empty one never decodes.
#[derive(serde::Deserialize)]
struct RectFields {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl TryFrom<RectFields> for Rect {
    type Error = &'static str;

    fn try_from(fields: RectFields) -> Result<Self, Self::Error> {
        Self::new(fields.x, fields.y, fields.width, fields.height)
            .ok_or("a rectangle has no empty dimension")
    }
}

impl Rect {
    /// The center of the frame, in screen-root coordinates.
    #[must_use]
    pub const fn center(self) -> (i64, i64) {
        (
            self.x() as i64 + self.width() as i64 / 2,
            self.y() as i64 + self.height() as i64 / 2,
        )
    }

    /// Creates a rectangle, rejecting empty dimensions.
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            None
        } else {
            Some(Self {
                x,
                y,
                width,
                height,
            })
        }
    }

    pub const fn x(self) -> i32 {
        self.x
    }

    pub const fn y(self) -> i32 {
        self.y
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }

    /// Returns the shared area; edge-only contact is not an intersection.
    pub fn intersection(self, other: Self) -> Option<Self> {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = i64::from(self.x)
            .checked_add(i64::from(self.width))?
            .min(i64::from(other.x).checked_add(i64::from(other.width))?);
        let bottom = i64::from(self.y)
            .checked_add(i64::from(self.height))?
            .min(i64::from(other.y).checked_add(i64::from(other.height))?);
        let width = u32::try_from(right.checked_sub(i64::from(left))?).ok()?;
        let height = u32::try_from(bottom.checked_sub(i64::from(top))?).ok()?;

        Self::new(left, top, width, height)
    }

    /// Applies edge insets, returning `None` for empty or unrepresentable geometry.
    pub fn inset(self, insets: Insets) -> Option<Self> {
        let x = i64::from(self.x).checked_add(i64::from(insets.left))?;
        let y = i64::from(self.y).checked_add(i64::from(insets.top))?;
        let width = self
            .width
            .checked_sub(insets.left)?
            .checked_sub(insets.right)?;
        let height = self
            .height
            .checked_sub(insets.top)?
            .checked_sub(insets.bottom)?;

        Self::new(
            i32::try_from(x).ok()?,
            i32::try_from(y).ok()?,
            width,
            height,
        )
    }

    /// Returns true if this rectangle contains the given point.
    pub fn contains_point(self, point: Point) -> bool {
        let px = i64::from(point.x);
        let py = i64::from(point.y);
        px >= i64::from(self.x)
            && px < i64::from(self.x) + i64::from(self.width)
            && py >= i64::from(self.y)
            && py < i64::from(self.y) + i64::from(self.height)
    }

    /// Returns the smallest rectangle covering every rect in `rects`, or
    /// `None` for an empty iterator or an unrepresentable (overflowing) union.
    pub fn bounding_box(rects: impl IntoIterator<Item = Self>) -> Option<Self> {
        let mut rects = rects.into_iter();
        let first = rects.next()?;
        let (mut left, mut top) = (i64::from(first.x), i64::from(first.y));
        let mut right = left.checked_add(i64::from(first.width))?;
        let mut bottom = top.checked_add(i64::from(first.height))?;
        for r in rects {
            left = left.min(i64::from(r.x));
            top = top.min(i64::from(r.y));
            right = right.max(i64::from(r.x).checked_add(i64::from(r.width))?);
            bottom = bottom.max(i64::from(r.y).checked_add(i64::from(r.height))?);
        }
        Self::new(
            i32::try_from(left).ok()?,
            i32::try_from(top).ok()?,
            u32::try_from(right - left).ok()?,
            u32::try_from(bottom - top).ok()?,
        )
    }
}
fn rect_edges(rect: Rect) -> (i64, i64, i64, i64) {
    let (left, top) = (i64::from(rect.x()), i64::from(rect.y()));
    (
        left,
        top,
        left + i64::from(rect.width()),
        top + i64::from(rect.height()),
    )
}

/// Computes where a window thrown to another output should land.
///
/// The offset inside the source work area (the one overlapping the frame the
/// most) is preserved, the size is clamped to the target work area, and the
/// result is kept fully inside the target. Used for windows the tiler does not
/// place (floating windows), which the reducer still moves between outputs.
///
/// The result is always a non-empty frame: a [`Rect`] is never empty, so the
/// clamped size (the smaller of the frame's and the target's) never is
/// either. The translation never falls back to another frame.
pub fn translate_frame(frame: Rect, source_areas: &[Rect], target: Rect) -> Rect {
    let source = source_areas
        .iter()
        .filter_map(|area| {
            area.intersection(frame).map(|shared| {
                (
                    u64::from(shared.width()) * u64::from(shared.height()),
                    *area,
                )
            })
        })
        .max_by_key(|(overlap, _)| *overlap)
        .map(|(_, area)| area);

    clamp_offset(frame, target, source.unwrap_or(frame))
}

pub(crate) fn fit_inside(frame: Rect, target: Rect) -> Rect {
    clamp_offset(frame, target, target)
}

fn clamp_offset(frame: Rect, target: Rect, source: Rect) -> Rect {
    let width = frame.width().min(target.width());
    let height = frame.height().min(target.height());
    let offset_x = i64::from(frame.x()) - i64::from(source.x());
    let offset_y = i64::from(frame.y()) - i64::from(source.y());
    let clamp = |origin: i32, size: u32, extent: u32, offset: i64| -> i32 {
        let max = i64::from(origin) + i64::from(extent) - i64::from(size);
        let wanted = i64::from(origin) + offset;
        i32::try_from(wanted.clamp(i64::from(origin), max.max(i64::from(origin)))).unwrap_or(origin)
    };

    Rect {
        x: clamp(target.x(), width, target.width(), offset_x),
        y: clamp(target.y(), height, target.height(), offset_y),
        width,
        height,
    }
}

/// Quantizes a rational value to integer rounding to nearest, ties away from zero.
pub fn quantize_rational(p: i64, q: i64) -> Result<i64, CoordinateError> {
    if q <= 0 {
        return Err(CoordinateError::InvalidScale {
            numerator: p,
            denominator: q,
        });
    }
    let p128 = p as i128;
    let q128 = q as i128;
    let rounded = if p128 >= 0 {
        (2 * p128 + q128) / (2 * q128)
    } else {
        -((-2 * p128 + q128) / (2 * q128))
    };
    i64::try_from(rounded).map_err(|_| CoordinateError::ArithmeticOverflow)
}

/// The dots per inch at which one physical pixel is one logical unit.
pub const REFERENCE_DPI: u32 = 96;

/// Converts a frame of a script into a rectangle fully contained in `screen`.
///
/// The edges round, not the origin and size separately: neighbours that share a fractional
/// edge then share the same pixel edge, with no overlap or gap. A frame may overshoot the
/// screen by one rounded pixel at each edge; the result is clipped to the screen. Any more is
/// an error.
pub fn frame_to_rect(frame: &FractionalFrame, screen: Rect) -> Result<Rect, FrameError> {
    let left = rounded_coordinate(frame.x, "x")?;
    let top = rounded_coordinate(frame.y, "y")?;
    rounded_dimension(frame.width, "width")?;
    rounded_dimension(frame.height, "height")?;
    let right_edge = rounded_coordinate(frame.x + frame.width, "x + width")?;
    let bottom_edge = rounded_coordinate(frame.y + frame.height, "y + height")?;
    let rect = Rect::new(
        left,
        top,
        u32::try_from(i64::from(right_edge) - i64::from(left))
            .map_err(|_| FrameError::FrameEmpty)?,
        u32::try_from(i64::from(bottom_edge) - i64::from(top))
            .map_err(|_| FrameError::FrameEmpty)?,
    )
    .ok_or(FrameError::FrameEmpty)?;

    let (screen_left, screen_top, screen_right, screen_bottom) = rect_edges(screen);
    let (rect_left, rect_top, rect_right, rect_bottom) = rect_edges(rect);
    // Tolerate one rounded pixel at each edge; i64 keeps large and negative origins exact.
    if rect_left < screen_left - 1
        || rect_top < screen_top - 1
        || rect_right > screen_right + 1
        || rect_bottom > screen_bottom + 1
    {
        return Err(FrameError::OutsideScreen {
            frame: rect,
            screen,
        });
    }
    let x = rect_left.max(screen_left);
    let y = rect_top.max(screen_top);
    let clipped_width = u32::try_from(rect_right.min(screen_right) - x)
        .map_err(|_| FrameError::ClippedFrameEmpty)?;
    let clipped_height = u32::try_from(rect_bottom.min(screen_bottom) - y)
        .map_err(|_| FrameError::ClippedFrameEmpty)?;
    Rect::new(
        i32::try_from(x).map_err(|_| FrameError::OutsideI32Range { field: "x" })?,
        i32::try_from(y).map_err(|_| FrameError::OutsideI32Range { field: "y" })?,
        clipped_width,
        clipped_height,
    )
    .ok_or(FrameError::ClippedFrameEmpty)
}

/// Whether a workspace numbered from zero exists in a list of `count`
/// workspaces. The count is exclusive, and an empty list holds no index.
pub const fn workspace_index_exists(index: u32, count: u32) -> bool {
    index < count
}

#[cfg(test)]
mod workspace_index_tests {
    use super::workspace_index_exists;

    #[test]
    fn a_workspace_index_exists_only_below_the_workspace_count() {
        assert!(workspace_index_exists(0, 1));
        assert!(workspace_index_exists(3, 4));
        assert!(!workspace_index_exists(4, 4), "the count is exclusive");
        assert!(!workspace_index_exists(7, 4));
        assert!(!workspace_index_exists(0, 0), "an empty list has no index");
        assert!(!workspace_index_exists(u32::MAX, u32::MAX));
    }
}

#[cfg(test)]
mod rect_constructor_tests {
    use super::Rect;

    #[test]
    fn constructor_refuses_zero_and_never_yields_an_empty_rectangle() {
        assert!(Rect::new(0, 0, 0, 1).is_none(), "a zero width is refused");
        assert!(Rect::new(0, 0, 1, 0).is_none(), "a zero height is refused");
        assert!(
            Rect::new(0, 0, 0, 0).is_none(),
            "an empty rectangle is refused"
        );

        let rect = Rect::new(-4, 9, 320, 240).expect("positive dimensions are accepted");
        assert_eq!(
            (rect.width(), rect.height()),
            (320, 240),
            "the constructor never yields a zero width or height"
        );
    }
}
