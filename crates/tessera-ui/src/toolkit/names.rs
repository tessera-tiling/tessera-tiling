// SPDX-License-Identifier: GPL-3.0-or-later
//! The closed set of semantic names `tessera-ui` gives chrome. A provider library translates
//! Each name maps to a native value; shared text scales and measure values are declared here.
//! Each enum lists every name in `ALL`, so a provider's `match` stays exhaustive.
//! A gap is a [`Spacing`]; a size or a count is a [`Measure`].

use super::layout::Axis;

mod color;
mod measure;
mod spacing;
mod text;
pub use color::*;
pub use measure::*;
pub use spacing::*;
pub use text::*;

/// A position or size a peer takes when it is made or restacked before `solve` gives it a
/// frame: the call needs a number, but the flags it carries make it ignore this one. It is a
/// placeholder, never a design value.
pub const UNPLACED: i32 = 0;
/// The CSS selector of the segmented area strip: providers use it in selectors
/// and strip the leading `.` for the GTK widget class.
pub const AREA_SEGMENT_STYLE: &str = ".tessera-area-segc";

/// The side of the glyph of an application in its tile, in logical pixels.
pub const APPLICATION_ICON_PIXEL: i32 = 18;

#[cfg(test)]
mod srgb_tests {
    use super::{Color, ColorSpec};

    #[test]
    fn a_mix_moves_toward_the_second_role() {
        let half = ColorSpec::role(Color::Text).mixed(Color::WindowBackground, 100);
        let back = Color::WindowBackground.srgb(false);
        let got = half.resolve(false);
        assert_eq!([got.red, got.green, got.blue], back);
    }

    #[test]
    fn the_alpha_passes_through() {
        assert_eq!(
            ColorSpec::role(Color::Accent)
                .alpha(40)
                .resolve(true)
                .alpha_percent,
            40
        );
    }
}
