// SPDX-License-Identifier: GPL-3.0-or-later
//! The brand colours (`--brand`, `--brand-soft`, `--brand-ink`) per colour scheme.
//! Only the application icon and its brand mark use these values: every surface inside the
//! application follows the theme `Accent` role instead.

use crate::preview::PreviewColor;

/// The brand colours of one colour scheme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Brand {
    /// `--brand`: the teal.
    pub brand: PreviewColor,
    /// `--brand-soft`: the fill behind the teal.
    pub soft: PreviewColor,
    /// `--brand-ink`: the text on a `--brand` fill.
    pub ink: PreviewColor,
}

/// The brand on a dark scheme.
pub const DARK: Brand = Brand {
    brand: PreviewColor(0x5f, 0xd6, 0xc8),
    soft: PreviewColor(0x16, 0x40, 0x3c),
    ink: PreviewColor(0x06, 0x30, 0x2c),
};

/// The brand on a light scheme.
pub const LIGHT: Brand = Brand {
    brand: PreviewColor(0x0f, 0x76, 0x6e),
    soft: PreviewColor(0xd5, 0xf0, 0xec),
    ink: PreviewColor(0xff, 0xff, 0xff),
};

/// The brand of the scheme: `dark` or light.
pub const fn brand(dark: bool) -> Brand {
    if dark { DARK } else { LIGHT }
}
