// SPDX-License-Identifier: GPL-3.0-or-later
//! Fractional frames as platforms report them and their conversion to whole-pixel
//! [`Rect`]s, including bottom-left origins.

use super::Rect;

/// A frame as a script gives it: fractional edges, not yet a [`Rect`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FractionalFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl FractionalFrame {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn is_finite_and_positive(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// Converts a bottom-left-origin frame into the top-left global coordinate space.
///
/// Coordinates and dimensions round to the nearest pixel (ties away from zero). Conversion
/// saturates at the integer bounds; dimensions never become negative. An empty frame returns
/// `None`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn bottom_left_frame_to_top_left(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    primary_height: f64,
) -> Option<Rect> {
    Rect::new(
        x.round() as i32,
        (primary_height - y - height).round() as i32,
        width.round().max(0.0) as u32,
        height.round().max(0.0) as u32,
    )
}

/// Why a [`FractionalFrame`] was refused as a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("{field} is not finite")]
    NotFinite { field: &'static str },
    #[error("{field} is outside the i32 range")]
    OutsideI32Range { field: &'static str },
    #[error("{field} must round to 1..=u32::MAX")]
    DimensionOutOfRange { field: &'static str },
    #[error("screen frame must be finite with positive width and height")]
    ScreenFrameInvalid,
    #[error("screen frame is empty")]
    ScreenFrameEmpty,
    #[error("clipped frame is empty")]
    ClippedFrameEmpty,
    #[error("frame is empty")]
    FrameEmpty,
    #[error(
        "frame ({}, {}, {}x{}) is outside screen ({}, {}, {}x{})",
        .frame.x(), .frame.y(), .frame.width(), .frame.height(),
        .screen.x(), .screen.y(), .screen.width(), .screen.height()
    )]
    OutsideScreen { frame: Rect, screen: Rect },
}

/// Rounds a coordinate, rejecting values outside the `i32` range.
pub fn rounded_coordinate(value: f64, field: &'static str) -> Result<i32, FrameError> {
    if !value.is_finite() {
        return Err(FrameError::NotFinite { field });
    }
    let rounded = value.round();
    if rounded < f64::from(i32::MIN) || rounded > f64::from(i32::MAX) {
        return Err(FrameError::OutsideI32Range { field });
    }
    Ok(rounded as i32)
}

/// Rounds a dimension, rejecting values that are not strictly positive or exceed the `u32` range.
pub fn rounded_dimension(value: f64, field: &'static str) -> Result<u32, FrameError> {
    if !value.is_finite() {
        return Err(FrameError::NotFinite { field });
    }
    let rounded = value.round();
    if rounded < 1.0 || rounded > f64::from(u32::MAX) {
        return Err(FrameError::DimensionOutOfRange { field });
    }
    Ok(rounded as u32)
}

/// Converts the screen frame of a script into a rectangle.
pub fn screen_frame_to_rect(frame: &FractionalFrame) -> Result<Rect, FrameError> {
    if !frame.is_finite_and_positive() {
        return Err(FrameError::ScreenFrameInvalid);
    }
    Rect::new(
        rounded_coordinate(frame.x, "screen x")?,
        rounded_coordinate(frame.y, "screen y")?,
        rounded_dimension(frame.width, "screen width")?,
        rounded_dimension(frame.height, "screen height")?,
    )
    .ok_or(FrameError::ScreenFrameEmpty)
}
