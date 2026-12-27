// SPDX-License-Identifier: GPL-3.0-or-later

use super::HudCard;
use crate::application::RgbaIcon;

/// Rasterize the shadow for a separate window. Leave the card's own rounded face clear.
#[must_use]
pub fn card_shadow(card: &HudCard, (wide, high): (u32, u32)) -> Option<RgbaIcon> {
    let blur = card.shadow_blur;
    if blur == 0 || card.shadow.alpha_percent == 0 || wide == 0 || high == 0 {
        return None;
    }
    let (top, side, bottom) = card.shadow_room();
    let width = wide + 2 * side;
    let height = high + top + bottom;
    let (wide, high) = (f64::from(wide), f64::from(high));
    let radius = f64::from(card.radius).min(wide.min(high) / 2.0);
    let offset = f64::from(card.shadow_offset_y);
    // A CSS blur is a Gaussian with sigma equal to half the radius. This CDF approximation
    // lets each axis contribute independently, including where the two edges meet.
    let cdf = |x: f64| 1.0 / (1.0 + (-3.404 * x / f64::from(blur)).exp());
    let blur_axis = |x, length| cdf(x) - cdf(x - length);
    let columns: Vec<_> = (0..width)
        .map(|x| blur_axis(f64::from(x) + 0.5 - f64::from(side), wide))
        .collect();
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    let opacity = f64::from(card.shadow.alpha_percent) * 2.55;
    for y in 0..height {
        let y = f64::from(y) + 0.5 - f64::from(top);
        let row = opacity * blur_axis(y - offset, high);
        for (x, column) in columns.iter().enumerate() {
            let x = x as f64 + 0.5 - f64::from(side);
            let inside = x >= 0.0 && x < wide && y >= 0.0 && y < high;
            let dx = x - x.clamp(radius, wide - radius);
            let dy = y - y.clamp(radius, high - radius);
            let alpha = if inside && dx * dx + dy * dy <= radius * radius {
                0
            } else {
                (row * column).round() as u8
            };
            rgba.extend([card.shadow.red, card.shadow.green, card.shadow.blue, alpha]);
        }
    }
    Some(RgbaIcon {
        width,
        height,
        pixels: rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::HUD_CARD;

    #[test]
    fn the_lower_corners_show_the_desktop_under_the_diffuse_shadow() {
        let image = card_shadow(&HUD_CARD, (235, 94)).expect("card shadow");
        let (top, side, _) = HUD_CARD.shadow_room();
        let alpha = |x, y| image.pixels[((y * image.width + x) * 4 + 3) as usize];
        let y = top + 93;
        // At the side edge only half of the horizontal blur reaches the corner.
        let under = alpha(side + 117, y + 1);
        for x in [side, side + 234] {
            let corner = alpha(x, y);
            assert!(
                corner.abs_diff(under / 2) <= 2,
                "corner {corner}, edge {under}"
            );
        }
        assert_eq!(
            alpha(side + 117, y),
            0,
            "the shadow does not paint the face"
        );
    }
}
