// SPDX-License-Identifier: GPL-3.0-or-later
//! [`CoordinateSpace`]: the mapping between an output's physical pixels and the
//! logical desktop.

use std::convert::TryFrom;

use super::{CoordinateError, Point, RationalScale, Rect, Rotation, quantize_rational};

/// Represents the coordinate space of an output or display.
///
/// `Rect` does not carry scale or rotation; `CoordinateSpace` provides the
/// context to transform between global desktop coordinates and output-local
/// native coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CoordinateSpace {
    origin: Point,
    scale: RationalScale,
    rotation: Option<Rotation>,
    bounds: Option<Rect>,
}

impl CoordinateSpace {
    pub const fn new(origin: Point, scale: RationalScale, rotation: Rotation) -> Self {
        Self {
            origin,
            scale,
            rotation: Some(rotation),
            bounds: None,
        }
    }

    pub const fn new_with_rotation(
        origin: Point,
        scale: RationalScale,
        rotation: Option<Rotation>,
    ) -> Self {
        Self {
            origin,
            scale,
            rotation,
            bounds: None,
        }
    }

    pub const fn from_output(bounds: Rect, scale: RationalScale, rotation: Rotation) -> Self {
        Self::from_output_with_rotation(bounds, scale, Some(rotation))
    }

    /// Like [`Self::from_output`], but `None` records that the output's rotation is unknown.
    pub const fn from_output_with_rotation(
        bounds: Rect,
        scale: RationalScale,
        rotation: Option<Rotation>,
    ) -> Self {
        Self {
            origin: Point::new(bounds.x(), bounds.y()),
            scale,
            rotation,
            bounds: Some(bounds),
        }
    }

    pub const fn origin(self) -> Point {
        self.origin
    }

    pub const fn scale(self) -> RationalScale {
        self.scale
    }

    /// Orientation of the output, or `None` when the backend could not report it.
    ///
    /// An unknown rotation is never reported as [`Rotation::Normal`].
    pub const fn rotation(self) -> Option<Rotation> {
        self.rotation
    }

    /// Rotation used to orient coordinates. Fails when it is unknown rather than
    /// assuming [`Rotation::Normal`].
    fn known_rotation(self) -> Result<Rotation, CoordinateError> {
        self.rotation.ok_or(CoordinateError::UnknownRotation)
    }

    pub const fn bounds(self) -> Option<Rect> {
        self.bounds
    }

    pub fn output_size(self) -> Option<(u32, u32)> {
        self.bounds.map(|b| (b.width(), b.height()))
    }

    /// Transforms a global logical rectangle to output-local native coordinates.
    ///
    /// Uses shared-edge quantization: rounds left, right, top, bottom edges to
    /// nearest integer (ties away from zero) and computes width = right - left,
    /// height = bottom - top.
    pub fn to_local_rect(self, global: Rect) -> Result<Rect, CoordinateError> {
        let left_raw = i64::from(global.x()) - i64::from(self.origin.x);
        let right_raw = left_raw + i64::from(global.width());
        let top_raw = i64::from(global.y()) - i64::from(self.origin.y);
        let bottom_raw = top_raw + i64::from(global.height());

        let num = i64::from(self.scale.numerator());
        let den = i64::from(self.scale.denominator());

        let left = quantize_rational(left_raw * num, den)?;
        let right = quantize_rational(right_raw * num, den)?;
        let top = quantize_rational(top_raw * num, den)?;
        let bottom = quantize_rational(bottom_raw * num, den)?;

        let width_raw = right - left;
        let height_raw = bottom - top;

        if width_raw <= 0 || height_raw <= 0 {
            return Err(CoordinateError::InvalidDimensions {
                width: width_raw,
                height: height_raw,
            });
        }

        let width = u32::try_from(width_raw).map_err(|_| CoordinateError::ArithmeticOverflow)?;
        let height = u32::try_from(height_raw).map_err(|_| CoordinateError::ArithmeticOverflow)?;

        let (rx, ry, rw, rh) = if let Some((w, h)) = self.output_size() {
            let (w_i64, h_i64) = (i64::from(w), i64::from(h));
            match self.known_rotation()? {
                Rotation::Normal => (left, top, width, height),
                Rotation::Rotate90 => (h_i64 - (top + i64::from(height)), left, height, width),
                Rotation::Rotate180 => (
                    w_i64 - (left + i64::from(width)),
                    h_i64 - (top + i64::from(height)),
                    width,
                    height,
                ),
                Rotation::Rotate270 => (top, w_i64 - (left + i64::from(width)), height, width),
            }
        } else {
            (left, top, width, height)
        };

        let x = i32::try_from(rx).map_err(|_| CoordinateError::ArithmeticOverflow)?;
        let y = i32::try_from(ry).map_err(|_| CoordinateError::ArithmeticOverflow)?;

        Rect::new(x, y, rw, rh).ok_or(CoordinateError::InvalidDimensions {
            width: i64::from(rw),
            height: i64::from(rh),
        })
    }

    /// Transforms an output-local native rectangle back to global logical coordinates.
    pub fn to_global_rect(self, local: Rect) -> Result<Rect, CoordinateError> {
        let (unrot_x, unrot_y, unrot_w, unrot_h) = if let Some((w, h)) = self.output_size() {
            let (w_rot, h_rot) = self.known_rotation()?.transform_dimensions(w, h);
            let (w_rot_i64, h_rot_i64) = (i64::from(w_rot), i64::from(h_rot));
            let lx = i64::from(local.x());
            let ly = i64::from(local.y());
            let lw = i64::from(local.width());
            let lh = i64::from(local.height());
            match self.known_rotation()?.invert() {
                Rotation::Normal => (lx, ly, local.width(), local.height()),
                Rotation::Rotate90 => (h_rot_i64 - (ly + lh), lx, local.height(), local.width()),
                Rotation::Rotate180 => (
                    w_rot_i64 - (lx + lw),
                    h_rot_i64 - (ly + lh),
                    local.width(),
                    local.height(),
                ),
                Rotation::Rotate270 => (ly, w_rot_i64 - (lx + lw), local.height(), local.width()),
            }
        } else {
            (
                i64::from(local.x()),
                i64::from(local.y()),
                local.width(),
                local.height(),
            )
        };

        let num = i64::from(self.scale.denominator());
        let den = i64::from(self.scale.numerator());

        let left = quantize_rational(unrot_x * num, den)?;
        let right = quantize_rational((unrot_x + i64::from(unrot_w)) * num, den)?;
        let top = quantize_rational(unrot_y * num, den)?;
        let bottom = quantize_rational((unrot_y + i64::from(unrot_h)) * num, den)?;

        let width_raw = right - left;
        let height_raw = bottom - top;

        if width_raw <= 0 || height_raw <= 0 {
            return Err(CoordinateError::InvalidDimensions {
                width: width_raw,
                height: height_raw,
            });
        }

        let width = u32::try_from(width_raw).map_err(|_| CoordinateError::ArithmeticOverflow)?;
        let height = u32::try_from(height_raw).map_err(|_| CoordinateError::ArithmeticOverflow)?;

        let gx = left + i64::from(self.origin.x);
        let gy = top + i64::from(self.origin.y);

        let x = i32::try_from(gx).map_err(|_| CoordinateError::ArithmeticOverflow)?;
        let y = i32::try_from(gy).map_err(|_| CoordinateError::ArithmeticOverflow)?;

        Rect::new(x, y, width, height).ok_or(CoordinateError::InvalidDimensions {
            width: i64::from(width),
            height: i64::from(height),
        })
    }
}

impl Default for CoordinateSpace {
    fn default() -> Self {
        Self {
            origin: Point::new(0, 0),
            scale: RationalScale::ONE,
            rotation: Some(Rotation::Normal),
            bounds: None,
        }
    }
}
