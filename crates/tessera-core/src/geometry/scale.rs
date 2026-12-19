// SPDX-License-Identifier: GPL-3.0-or-later
//! Exact scale arithmetic: [`RationalScale`], [`Rotation`], [`Point`] and the
//! rounding rule every coordinate conversion shares.

use super::REFERENCE_DPI;

/// Typed errors for coordinate space transformations and geometric computations.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum CoordinateError {
    #[error("invalid rational scale {numerator}/{denominator}: scale factors must be positive")]
    InvalidScale { numerator: i64, denominator: i64 },
    #[error("invalid dimensions {width}x{height}: dimensions must be positive")]
    InvalidDimensions { width: i64, height: i64 },
    #[error("arithmetic overflow during coordinate calculation")]
    ArithmeticOverflow,
    #[error("output rotation is unknown; its coordinates cannot be oriented")]
    UnknownRotation,
}

const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

/// An integer point in a coordinate space.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// A rational scale factor representing scaling as an exact fraction (`numerator / denominator`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct RationalScale {
    numerator: u32,
    denominator: u32,
}

impl RationalScale {
    pub const ONE: Self = Self {
        numerator: 1,
        denominator: 1,
    };

    pub const fn new(numerator: u32, denominator: u32) -> Option<Self> {
        if numerator == 0 || denominator == 0 {
            return None;
        }
        let g = gcd_u32(numerator, denominator);
        Some(Self {
            numerator: numerator / g,
            denominator: denominator / g,
        })
    }

    /// Converts a numeric scale factor into an exact scale, or `None` when it is not a positive
    /// finite number or lies off the 1/120 and 1/1000 grids (within float noise). Never rounds
    /// an off-grid factor.
    pub fn from_factor(factor: f64) -> Option<Self> {
        if factor <= 0.0 || !factor.is_finite() {
            return None;
        }
        for denominator in [120u32, 1000] {
            let units = factor * f64::from(denominator);
            let rounded = units.round();
            if (units - rounded).abs() < 1e-4
                && rounded > 0.0
                && rounded <= f64::from(u32::MAX)
                && let Some(scale) = Self::new(rounded as u32, denominator)
            {
                return Some(scale);
            }
        }
        None
    }

    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    pub const fn denominator(self) -> u32 {
        self.denominator
    }

    pub fn as_f64(self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }

    pub const fn invert(self) -> Self {
        Self {
            numerator: self.denominator,
            denominator: self.numerator,
        }
    }
}

impl Default for RationalScale {
    fn default() -> Self {
        Self::ONE
    }
}

/// Orthogonal display rotation.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Rotation {
    #[default]
    Normal,
    Rotate90,
    Rotate180,
    Rotate270,
}

impl Rotation {
    pub const fn degrees(self) -> u16 {
        match self {
            Self::Normal => 0,
            Self::Rotate90 => 90,
            Self::Rotate180 => 180,
            Self::Rotate270 => 270,
        }
    }

    pub const fn is_orthogonal_swap(self) -> bool {
        matches!(self, Self::Rotate90 | Self::Rotate270)
    }

    pub const fn invert(self) -> Self {
        match self {
            Self::Normal => Self::Normal,
            Self::Rotate90 => Self::Rotate270,
            Self::Rotate180 => Self::Rotate180,
            Self::Rotate270 => Self::Rotate90,
        }
    }

    pub const fn transform_dimensions(self, width: u32, height: u32) -> (u32, u32) {
        if self.is_orthogonal_swap() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

/// Why a monitor's DPI gives no scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum DpiError {
    #[error("zero DPI reported: {x}x{y}")]
    Zero { x: u32, y: u32 },
    #[error("anisotropic monitor DPI not supported: dpi_x={x} != dpi_y={y}")]
    Anisotropic { x: u32, y: u32 },
}

impl RationalScale {
    /// The exact scale `dpi / REFERENCE_DPI` of a monitor.
    ///
    /// # Errors
    /// Returns [`DpiError`] when either DPI is zero or the two differ: anisotropic DPI is
    /// rejected, never averaged.
    pub fn from_dpi(dpi_x: u32, dpi_y: u32) -> Result<Self, DpiError> {
        if dpi_x == 0 || dpi_y == 0 {
            return Err(DpiError::Zero { x: dpi_x, y: dpi_y });
        }
        if dpi_x != dpi_y {
            return Err(DpiError::Anisotropic { x: dpi_x, y: dpi_y });
        }
        Self::new(dpi_x, REFERENCE_DPI).ok_or(DpiError::Zero { x: dpi_x, y: dpi_y })
    }
}

#[cfg(test)]
mod rational_scale_tests {
    use super::RationalScale;

    #[test]
    fn from_factor_resolves_grid_values_exactly() {
        let r = |n, d| RationalScale::new(n, d);
        assert_eq!(RationalScale::from_factor(1.0), Some(RationalScale::ONE));
        assert_eq!(RationalScale::from_factor(1.25), r(5, 4));
        assert_eq!(RationalScale::from_factor(1.5), r(3, 2));
        assert_eq!(RationalScale::from_factor(1.75), r(7, 4));
        assert_eq!(RationalScale::from_factor(2.0), r(2, 1));
        assert_eq!(RationalScale::from_factor(4.0 / 3.0), r(4, 3));
        assert_eq!(RationalScale::from_factor(1.1 + 0.000_000_01), r(132, 120));
    }

    #[test]
    fn from_factor_refuses_invalid_or_off_grid() {
        for bad in [
            0.0,
            -1.5,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1.0042,
        ] {
            assert_eq!(RationalScale::from_factor(bad), None, "{bad}");
        }
    }
}
