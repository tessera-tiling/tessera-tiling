// SPDX-License-Identifier: GPL-3.0-or-later
//! The bytes a unit channel takes at the edges of what a system reports: the ends of the range,
//! the half a rounding lands on, what lies outside it and what is not reported at all.

use super::super::*;

/// The card's line gap is the pixels of the gap its tree names: the two readers of the one
/// decision never drift.
#[test]
fn the_line_gap_is_the_gap_the_tree_names() {
    assert_eq!(
        HUD_CARD.line_gap,
        crate::toolkit::design_values::DesignValues::spacing(LINES_GAP)
    );
}

/// What a system can report for one unit channel.
const EDGES: [f64; 12] = [
    0.0,
    1.0,
    -0.0,
    0.5 / 255.0,
    0.5 / 100.0,
    0.499_999 / 255.0,
    0.500_001 / 255.0,
    1.0 / 255.0,
    254.5 / 255.0,
    2.0,
    -1.0,
    f64::NAN,
];

/// The conversion a library evaluated inline before [`HudColor::from_unit`] owned it.
fn inline(channel: f64, full: f64) -> u8 {
    (channel.clamp(0.0, 1.0) * full).round() as u8
}

#[test]
fn a_unit_colour_takes_the_bytes_the_inline_conversion_took() {
    for channel in EDGES {
        let colour = HudColor::from_unit(channel, channel, channel, channel);
        assert_eq!(colour.red, inline(channel, 255.0), "{channel}");
        assert_eq!(colour.green, inline(channel, 255.0), "{channel}");
        assert_eq!(colour.blue, inline(channel, 255.0), "{channel}");
        assert_eq!(colour.alpha_percent, inline(channel, 100.0), "{channel}");
    }
}

#[test]
fn a_channel_outside_the_unit_range_or_unreported_lands_on_an_end() {
    assert_eq!(
        HudColor::from_unit(2.0, -1.0, f64::INFINITY, f64::NEG_INFINITY),
        HudColor {
            red: 255,
            green: 0,
            blue: 255,
            alpha_percent: 0
        }
    );
    assert_eq!(
        HudColor::from_unit(f64::NAN, f64::NAN, f64::NAN, f64::NAN),
        HudColor {
            red: 0,
            green: 0,
            blue: 0,
            alpha_percent: 0
        }
    );
}

#[test]
fn a_half_way_channel_rounds_away_from_zero() {
    assert_eq!(
        HudColor::from_unit(0.5 / 255.0, 0.499_999 / 255.0, 254.5 / 255.0, 0.5 / 100.0),
        HudColor {
            red: 1,
            green: 0,
            blue: 255,
            alpha_percent: 1
        }
    );
}
