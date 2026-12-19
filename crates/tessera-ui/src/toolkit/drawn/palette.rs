// SPDX-License-Identifier: GPL-3.0-or-later
//! Diagram and canvas constants, color blending and the diagram palettes.

use super::*;

/// Width of the Mouse option diagram grid.
pub(crate) const DIAGRAM_WIDTH: i16 = 72;

/// Height of the Mouse option diagram grid.
pub(crate) const DIAGRAM_HEIGHT: i16 = 48;

/// Logical screen area of every layout preview and of the tray thumbnail: 160×100.
pub(crate) const PREVIEW_AREA: Rect = match Rect::new(0, 0, 160, 100) {
    Some(rect) => rect,
    None => unreachable!(),
};

/// Space between the canvas edge and the windows, in logical units.
pub(crate) const CANVAS_PADDING: f64 = 3.5;

/// Corner radius of the canvas, in logical units.
pub(crate) const CANVAS_RADIUS: f64 = 5.0;

/// One channel of `from` moved `percent` of the way toward `to`, rounded.
pub(super) const fn blend_channel(from: u8, to: u8, percent: u8) -> u8 {
    let from = from as u16;
    let to = to as u16;
    let percent = percent as u16;
    ((from * (100 - percent) + to * percent + 50) / 100) as u8
}

/// `first` moved `percent` of the way toward `second`, per channel, rounded: the const blend
/// behind the accent-soft window fills, so the palettes follow the theme roles.
pub(super) const fn blend(first: [u8; 3], second: [u8; 3], percent: u8) -> [u8; 3] {
    [
        blend_channel(first[0], second[0], percent),
        blend_channel(first[1], second[1], percent),
        blend_channel(first[2], second[2], percent),
    ]
}

/// A role's sRGB as a preview color.
pub(super) const fn role_color(srgb: [u8; 3]) -> PreviewColor {
    PreviewColor(srgb[0], srgb[1], srgb[2])
}

/// Share of the window background in the fill of a window that is not the accent one.
pub(super) const WINDOW_TINT_BACKGROUND: u8 = 80;

/// Preview colors for dark themes, derived from the theme roles: the `Accent` fills the window
/// the layout puts first, the accent softened toward `WindowBackground` fills the others, both
/// outlined in the accent; the dots on the main window are the readable `OnAccent`.
pub(crate) const PALETTE_DARK: PreviewPalette = PreviewPalette {
    canvas: role_color(Color::WindowBackground.srgb(true)),
    ink: role_color(Color::Text.srgb(true)),
    canvas_stroke: role_color(Color::Separator.srgb(true)),
    window: WindowColors {
        fill: role_color(blend(
            Color::Accent.srgb(true),
            Color::WindowBackground.srgb(true),
            WINDOW_TINT_BACKGROUND,
        )),
        stroke: role_color(Color::Accent.srgb(true)),
        dots: role_color(Color::Accent.srgb(true)),
    },
    accent: WindowColors {
        fill: role_color(Color::Accent.srgb(true)),
        stroke: role_color(Color::Accent.srgb(true)),
        dots: role_color(Color::OnAccent.srgb(true)),
    },
};

/// Preview colors for light themes, derived from the theme roles, as above.
pub(crate) const PALETTE_LIGHT: PreviewPalette = PreviewPalette {
    canvas: role_color(Color::WindowBackground.srgb(false)),
    ink: role_color(Color::Text.srgb(false)),
    canvas_stroke: role_color(Color::Separator.srgb(false)),
    window: WindowColors {
        fill: role_color(blend(
            Color::Accent.srgb(false),
            Color::WindowBackground.srgb(false),
            WINDOW_TINT_BACKGROUND,
        )),
        stroke: role_color(Color::Accent.srgb(false)),
        dots: role_color(Color::Accent.srgb(false)),
    },
    accent: WindowColors {
        fill: role_color(Color::Accent.srgb(false)),
        stroke: role_color(Color::Accent.srgb(false)),
        dots: role_color(Color::OnAccent.srgb(false)),
    },
};
