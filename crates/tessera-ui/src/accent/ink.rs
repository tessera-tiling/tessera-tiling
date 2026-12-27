// SPDX-License-Identifier: GPL-3.0-or-later
use super::{PREFERENCES_ACCENT_TINT_PERCENT, f, mix, shade};
use crate::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio, relative_luminance};

pub(super) fn resolve(
    accent: [u8; 3],
    dark: bool,
    plain: [[u8; 3]; 3],
    picked: [u8; 3],
) -> [u8; 3] {
    let [window, card, sidebar] = plain;
    let tint = |ground| mix(ground, accent, PREFERENCES_ACCENT_TINT_PERCENT);
    let grounds = [
        window,
        card,
        sidebar,
        tint(window),
        tint(card),
        tint(sidebar),
    ];
    let target = if dark { 255 } else { 0 };
    for target in [target, 255 - target] {
        for step in 0..=20 {
            let ink = shade(accent, target, step);
            if grounds
                .iter()
                .chain(std::iter::once(&picked))
                .all(|ground| contrast_ratio(f(ink), f(*ground)) >= AA_NORMAL_TEXT_RATIO)
            {
                return ink;
            }
        }
    }
    best_mixed_ink(accent, grounds)
}

fn best_mixed_ink(accent: [u8; 3], grounds: [[u8; 3]; 6]) -> [u8; 3] {
    let grounds = grounds.map(|ground| relative_luminance(f(ground)) + 0.05);
    let worst = |ink| {
        let luma = relative_luminance(f(ink)) + 0.05;
        grounds
            .iter()
            .map(|&ground| luma.max(ground) / luma.min(ground))
            .fold(f64::INFINITY, f64::min)
    };
    // Mixed light and dark grounds can need an ink between the two extremes.
    (0..=255)
        .map(|grey| [grey; 3])
        .chain(
            [0, 255]
                .into_iter()
                .flat_map(|target| (0..=20).map(move |step| shade(accent, target, step))),
        )
        .map(|ink| (worst(ink), ink))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("the candidate set includes black and white")
        .1
}
