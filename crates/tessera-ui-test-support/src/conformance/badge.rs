// SPDX-License-Identifier: GPL-3.0-or-later
//! What a library draws for the error badge of the sidebar, against the core's values. A caller
//! hands the library changed values ([`DrawnValues::PROBE`]) so a value of its own shows.

use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;

/// The badge of a failure on the selected row, as the library draws it.
#[derive(Debug)]
pub struct BadgeDrawn {
    pub fill: [u8; 3],
    pub ink: [u8; 3],
    /// Width and role of the outline.
    pub outline: Option<(u32, Color)>,
    pub spoken: String,
    /// The native state of the selected row.
    pub emphasized: bool,
}

/// Panics unless `drawn` is what `values` declare for a failure that says `spoken`.
pub fn assert_badge_is_core(values: &DrawnValues, dark: bool, spoken: &str, drawn: &BadgeDrawn) {
    let (fill, ink) = values.nav_badge.colors(Level::Failure, dark);
    assert_eq!(drawn.fill, fill, "the fill of the badge");
    assert_eq!(drawn.ink, ink, "the ink of the badge");
    let outline = values
        .nav_badge
        .outline(Level::Failure)
        .map(|width| (width, values.badge_outline_ink(drawn.emphasized)));
    assert_eq!(drawn.outline, outline, "the outline of the badge");
    assert_eq!(drawn.spoken, spoken, "the spoken name of the badge");
}
