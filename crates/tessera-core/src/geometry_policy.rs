// SPDX-License-Identifier: GPL-3.0-or-later
//! Conversion between one monitor's physical pixels and the shared logical desktop.
//!
//! A backend that observes and moves windows in physical pixels (a per-monitor DPI desktop)
//! reports raw facts: the monitor's physical frame, its origin on the logical desktop, and its
//! scale. This module owns every decision made from them, so an adapter never does scale,
//! offset or rounding arithmetic of its own.
//!
//! Pattern: none beyond a value type; the monitor is data plus pure conversions.

use crate::geometry::{CoordinateError, CoordinateSpace, Edges, Insets, Point, Rect};

/// One monitor: its physical frame and the space that maps its pixels onto the logical desktop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonitorSpace {
    physical_frame: Rect,
    space: CoordinateSpace,
}

impl MonitorSpace {
    /// `space` pins the monitor's physical top-left pixel (`physical_frame`) to its logical origin.
    #[must_use]
    pub const fn new(physical_frame: Rect, space: CoordinateSpace) -> Self {
        Self {
            physical_frame,
            space,
        }
    }

    /// The whole monitor, in logical units.
    ///
    /// # Errors
    /// Returns the [`CoordinateError`] of the conversion.
    pub fn logical_frame(&self) -> Result<Rect, CoordinateError> {
        self.logical_rect(self.physical_frame)
    }

    /// Converts a physical rectangle lying on this monitor into the logical desktop.
    ///
    /// Each edge is rounded once, so adjacent rectangles keep sharing their edge.
    ///
    /// # Errors
    /// Returns the [`CoordinateError`] of the conversion.
    pub fn logical_rect(&self, physical: Rect) -> Result<Rect, CoordinateError> {
        let local = Rect::new(
            offset(physical.x(), self.physical_frame.x())?,
            offset(physical.y(), self.physical_frame.y())?,
            physical.width(),
            physical.height(),
        )
        .ok_or(CoordinateError::ArithmeticOverflow)?;
        self.space.to_global_rect(local)
    }

    /// Converts a logical rectangle of the desktop into physical pixels of this monitor.
    ///
    /// # Errors
    /// Returns the [`CoordinateError`] of the conversion.
    pub fn physical_rect(&self, logical: Rect) -> Result<Rect, CoordinateError> {
        let local = self.space.to_local_rect(logical)?;
        Rect::new(
            shift(self.physical_frame.x(), local.x())?,
            shift(self.physical_frame.y(), local.y())?,
            local.width(),
            local.height(),
        )
        .ok_or(CoordinateError::ArithmeticOverflow)
    }

    /// Converts a physical pixel on this monitor into the logical unit that holds it, so the
    /// result never leaves [`Self::logical_frame`].
    ///
    /// # Errors
    /// Returns the [`CoordinateError`] of the conversion.
    pub fn logical_point(&self, physical: Point) -> Result<Point, CoordinateError> {
        let frame = self.logical_frame()?;
        let scale = self.space.scale();
        let axis = |pixel: i32, from: i32, start: i32, extent: u32| {
            let units = (i64::from(pixel) - i64::from(from)) * i64::from(scale.denominator());
            let units = units.div_euclid(i64::from(scale.numerator()));
            i32::try_from(i64::from(start) + units.clamp(0, i64::from(extent) - 1))
                .map_err(|_| CoordinateError::ArithmeticOverflow)
        };
        Ok(Point::new(
            axis(
                physical.x,
                self.physical_frame.x(),
                frame.x(),
                frame.width(),
            )?,
            axis(
                physical.y,
                self.physical_frame.y(),
                frame.y(),
                frame.height(),
            )?,
        ))
    }
}

fn offset(value: i32, origin: i32) -> Result<i32, CoordinateError> {
    value
        .checked_sub(origin)
        .ok_or(CoordinateError::ArithmeticOverflow)
}

fn shift(origin: i32, value: i32) -> Result<i32, CoordinateError> {
    origin
        .checked_add(value)
        .ok_or(CoordinateError::ArithmeticOverflow)
}

/// The invisible margins to place a window with once more, or `None` when it needs no second
/// placement.
///
/// A move onto a monitor of another DPI rescales a window's invisible margins while it is placed,
/// so the first placement lands off by the difference. `observed` is the visible frame after
/// placing with `applied` margins and `window` the full window rectangle then. A frame on
/// `target` is done; margins equal to `applied` mean the window refused the size, and placing
/// again would not change that.
#[must_use]
pub fn replacement_margins(
    target: Edges,
    observed: Edges,
    window: Edges,
    applied: Insets,
) -> Option<Insets> {
    if observed == target {
        return None;
    }
    let measured = window.margins_beyond(observed);
    (measured != applied).then_some(measured)
}

/// The frame around a client, using server decorations or client-side margins.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FrameShape {
    /// Insets that the window manager adds outside the client.
    pub decorations: Insets,
    /// Client-side margins inside the client, when present.
    pub client_side: Option<Insets>,
}

impl FrameShape {
    /// The visible frame of a client rectangle.
    pub fn frame_of(self, client: Rect) -> Option<Rect> {
        match self.client_side {
            Some(margins) => client.inset(margins),
            None => {
                let x = client
                    .x()
                    .checked_sub(i32::try_from(self.decorations.left).ok()?)?;
                let y = client
                    .y()
                    .checked_sub(i32::try_from(self.decorations.top).ok()?)?;
                Rect::new(
                    x,
                    y,
                    client
                        .width()
                        .checked_add(self.decorations.left.checked_add(self.decorations.right)?)?,
                    client
                        .height()
                        .checked_add(self.decorations.top.checked_add(self.decorations.bottom)?)?,
                )
            }
        }
    }

    /// The client rectangle whose visible frame is `frame`.
    pub fn client_of(self, frame: Rect) -> Option<Rect> {
        match self.client_side {
            Some(margins) => {
                let x = frame.x().checked_sub(i32::try_from(margins.left).ok()?)?;
                let y = frame.y().checked_sub(i32::try_from(margins.top).ok()?)?;
                Rect::new(
                    x,
                    y,
                    frame
                        .width()
                        .checked_add(margins.left.checked_add(margins.right)?)?,
                    frame
                        .height()
                        .checked_add(margins.top.checked_add(margins.bottom)?)?,
                )
            }
            None => frame.inset(self.decorations),
        }
    }

    /// The origin and client size that place the visible frame at `target`.
    pub fn request(self, target: Rect) -> Option<(i32, i32, u32, u32)> {
        let client = self.client_of(target)?;
        Some((
            client
                .x()
                .checked_sub(i32::try_from(self.decorations.left).ok()?)?,
            client
                .y()
                .checked_sub(i32::try_from(self.decorations.top).ok()?)?,
            client.width(),
            client.height(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::geometry::{Insets, Rect};

    use super::FrameShape;

    #[test]
    fn decorated_frame_conversion_preserves_outer_origin_and_rejects_invalid_sizes() {
        let shape = FrameShape {
            decorations: Insets {
                left: 2,
                right: 2,
                top: 24,
                bottom: 2,
            },
            client_side: None,
        };
        let frame = Rect::new(100, 100, 800, 600).expect("nonempty frame");
        assert_eq!(shape.request(frame), Some((100, 100, 796, 574)));
        assert_eq!(shape.client_of(frame), Rect::new(102, 124, 796, 574));
        assert_eq!(
            shape.request(Rect::new(0, 0, 4, 25).expect("nonempty frame")),
            None
        );
    }

    #[test]
    fn client_side_frame_conversion_keeps_visible_edges_on_the_target() {
        let shape = FrameShape {
            decorations: Insets::default(),
            client_side: Some(Insets {
                left: 51,
                right: 51,
                top: 51,
                bottom: 51,
            }),
        };
        let visible = Rect::new(0, 0, 960, 739).expect("nonempty frame");
        let client = Rect::new(-51, -51, 1062, 841).expect("nonempty frame");
        assert_eq!(shape.frame_of(client), Some(visible));
        assert_eq!(shape.client_of(visible), Some(client));
        assert_eq!(shape.request(visible), Some((-51, -51, 1062, 841)));
    }
}
