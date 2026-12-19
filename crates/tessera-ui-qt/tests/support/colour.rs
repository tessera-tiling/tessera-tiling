// SPDX-License-Identifier: GPL-3.0-or-later
//! Contrast of the colours QML prints, as the eye reads them.
//!
//! The core draws secondary text as the text colour at `Color::emphasis_percent` (66%, the least
//! that reads at WCAG AA over every surface), so a label in that role prints `#aarrggbb`; its
//! floor is the same 4.5:1 as body text.

use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

/// The least contrast a label in a muted role keeps over its ground.
pub const MUTED_TEXT_RATIO: f64 = AA_NORMAL_TEXT_RATIO;

/// `#rrggbb` or `#aarrggbb` (the forms Qt prints a colour in) drawn over `under`, as 0..255
/// channels.
pub fn composite(css: &str, under: [f64; 3]) -> [f64; 3] {
    let hex = css.strip_prefix('#').expect("a colour starts with #");
    let (alpha, rgb) = match hex.len() {
        6 => ("ff", hex),
        8 => hex.split_at(2),
        _ => panic!("{css} is not a colour"),
    };
    let channel = |from: &str, at: usize| {
        f64::from(u8::from_str_radix(&from[at..at + 2], 16).expect("a hex channel"))
    };
    let alpha = channel(alpha, 0) / 255.0;
    [0, 2, 4].map(|at| channel(rgb, at) * alpha + under[at / 2] * (1.0 - alpha))
}

/// The contrast of `text` over `ground`, a translucent ground drawing over the window colour
/// `window` the scheme pins, a translucent text over the ground.
pub fn read_contrast(text: &str, ground: &str, window: [f64; 3]) -> f64 {
    let ground = composite(ground, window);
    contrast_ratio(composite(text, ground), ground)
}
