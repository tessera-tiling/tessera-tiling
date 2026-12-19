// SPDX-License-Identifier: GPL-3.0-or-later
//! The seeded values [`DRAWN_PROBE`](super::DRAWN_PROBE) is built from: each seed gives a
//! value no other seed repeats.

use tessera_core::geometry::Rect;

use crate::hud::HudColor;
use crate::preview::WindowColors;
use crate::preview::{PreviewColor, PreviewPalette};
use crate::toolkit::drawn::{
    CardFill, CardValues, ColorPair, ControlFace, PictureColors, SchemeValues, SmallValues,
    TagValues, ToastColors,
};
use crate::toolkit::layout::Weight;
use crate::toolkit::names::{Color, ColorSpec};

pub(super) const fn pc(i: u8) -> PreviewColor {
    PreviewColor(i, 255 - i, i ^ 0x55)
}

/// A colour spec no other seed repeats: role, alpha and mix all follow the seed.
pub(super) const fn cs(i: u8) -> ColorSpec {
    let roles = Color::ALL;
    ColorSpec::role(roles[i as usize % roles.len()])
        .alpha(50 + i % 49)
        .mixed(roles[(i as usize + 7) % roles.len()], i % 100)
}

/// A control face no other seed repeats.
pub(super) const fn face(i: u8) -> ControlFace {
    ControlFace {
        fill: cs(i),
        border: cs(i + 1),
        border_width: 0.5 + i as f64,
        shadow_alpha: 0.25 + i as f64 / 1000.0,
        shadow_blur: 1.0 + i as f64,
        shadow_offset_y: 2.0 + i as f64,
    }
}

pub(super) const fn hc(i: u8) -> HudColor {
    HudColor {
        red: i,
        green: 255 - i,
        blue: i ^ 0x55,
        alpha_percent: 50 + i % 49,
    }
}

pub(super) const fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    match Rect::new(x, y, width, height) {
        Some(rect) => rect,
        None => panic!("probe rectangle is empty"),
    }
}

pub(super) const fn probe_card(base: u32, seed: u8) -> CardValues {
    CardValues {
        radius: base,
        padding_block: base + 1,
        padding_inline: base + 2,
        border_width: base + 3,
        margin: base + 4,
        fill: CardFill {
            light: cs(seed),
            dark: cs(seed + 1),
        },
    }
}

pub(super) const fn probe_small(base: u32) -> SmallValues {
    SmallValues {
        radius: base,
        padding_block: base + 1,
        padding_inline: base + 2,
        border_width: base + 3,
    }
}

pub(super) const fn probe_tag(base: u32) -> TagValues {
    TagValues {
        radius: base,
        padding_block: base + 1,
        padding_inline: base + 2,
        border_width: base + 3,
        text_percent: base + 4,
        text_weight: Weight::Bold,
    }
}

pub(super) const fn probe_scheme(seed: u8) -> SchemeValues {
    SchemeValues {
        accent_soft: cs(seed),
        accent_soft_ink: cs(seed + 1),
        danger: cs(seed + 3),
        toast: ToastColors {
            background: cs(seed + 20),
            error_background: cs(seed + 21),
            text: cs(seed + 22),
        },
        failure: ColorPair {
            foreground: cs(seed + 4),
            background: cs(seed + 5),
        },
        preview: PreviewPalette {
            canvas: pc(seed + 6),
            canvas_stroke: pc(seed + 7),
            ink: pc(seed + 50),
            window: WindowColors {
                fill: pc(seed + 8),
                stroke: pc(seed + 9),
                dots: pc(seed + 10),
            },
            accent: WindowColors {
                fill: pc(seed + 11),
                stroke: pc(seed + 12),
                dots: pc(seed + 13),
            },
        },
        picture: PictureColors {
            face: Some(pc(seed + 14)),
            bar: pc(seed + 15),
            backdrop_top: pc(seed + 16),
            backdrop_bottom: pc(seed + 17),
            outline: pc(seed + 18),
        },
        page: Some(cs(seed + 19)),
        inset_fill: cs(seed + 23),
        field: cs(seed + 24),
        button_face: face(seed + 30),
        checkbox_face: face(seed + 40),
    }
}
