// SPDX-License-Identifier: GPL-3.0-or-later
//! The ring that shows which control has the keyboard: when it shows, where it runs and how it is
//! drawn. Lengths are in points.

use super::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};
use crate::accent::{AccentPalette, accent_in_force};

/// The width of the ring.
pub const WIDTH: f64 = 2.0;
/// The width of the ring while the person asks for more contrast.
pub const WIDTH_INCREASED_CONTRAST: f64 = 3.0;

/// The width, the outset and the colour of a ring the provider paints itself. `outlined` is a
/// control with an outline on its edge: the ring leaves the edge to it.
pub const fn painted_outline(outlined: bool) -> (f64, f64, Color) {
    let outset = if outlined {
        Ringed::Filled.outset()
    } else {
        0.0
    };
    (WIDTH, outset, Color::Focus)
}
/// The ring class of a row that takes the keyboard at its own ID.
#[must_use]
pub const fn row_outline(
    kind: super::component::NodeKind,
    look: super::component::Look,
) -> Option<Ringed> {
    use super::component::{Look, NodeKind};
    match (kind, look) {
        (NodeKind::NavItem, _) | (NodeKind::ListRow, Look::CycleRow) => Some(Ringed::ListRow),
        _ => None,
    }
}

/// The corner of a ring around a control that rounds nothing itself.
const FALLBACK_RADIUS: f64 = 6.0;

/// What the ring runs around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ringed {
    /// A control with free room around it.
    Control,
    /// A control filled with the accent. The ring has nearly the same colour, so a gap keeps the
    /// two apart.
    Filled,
    /// A row that a list holds edge to edge: the box of the list cuts what lies outside the row,
    /// and the next row covers it.
    ListRow,
}

/// Where a row stands in the round box that cuts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InBox {
    /// The corner radius of the box.
    pub radius: f64,
    /// The room between the side of the box and the row.
    pub beside: f64,
    /// The room between the row and the nearer of the upper and lower end of the box.
    pub to_end: f64,
}

impl InBox {
    /// The corner that keeps the row parallel to the box at an end of it; `None` for a row that
    /// stands away from both ends. The border of the box may stand between the row and the end.
    #[must_use]
    pub fn corner(self) -> Option<f64> {
        (self.to_end.abs() <= WIDTH).then(|| (self.radius - self.beside).max(0.0))
    }
}

impl Ringed {
    /// Whether the ring shows, given whether the last input of the person was a key. A row shows
    /// its choice by its fill, so a click needs no ring there.
    #[must_use]
    pub const fn shows(self, by_key: bool) -> bool {
        !matches!(self, Self::ListRow) || by_key
    }

    /// How far the ring runs outside the edge of what it surrounds.
    #[must_use]
    pub const fn outset(self) -> f64 {
        match self {
            Self::Control => 2.0,
            Self::Filled => 4.0,
            Self::ListRow => 0.0,
        }
    }

    /// The corner radius of a ring `height` high around something with corners of `own_radius`.
    /// At an end of a round box the ring of a row runs parallel to the corner of the box.
    #[must_use]
    pub fn corner(self, own_radius: f64, height: f64, in_box: Option<InBox>) -> f64 {
        match in_box
            .filter(|_| self == Self::ListRow)
            .and_then(InBox::corner)
        {
            Some(parallel) => parallel,
            None if own_radius > 0.0 => own_radius + self.outset(),
            None => FALLBACK_RADIUS.min(height / 2.0),
        }
    }
}

/// The width of the ring.
#[must_use]
pub const fn width(increased_contrast: bool) -> f64 {
    if increased_contrast {
        WIDTH_INCREASED_CONTRAST
    } else {
        WIDTH
    }
}

/// The ink of a thin line in the accent of the system: a ring, or the edge where a dragged row
/// lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineInk {
    /// The accent as the system gives it.
    Accent,
    /// The accent of the ring, which the scheme moves away from the ground.
    Ring,
}

/// The ink of a thin line that stands on a row, which can be the selected one. Some accents read
/// under 3:1 on the fill of a selected row.
#[must_use]
pub const fn line_ink(on_selected_row: bool) -> LineInk {
    if on_selected_row {
        LineInk::Ring
    } else {
        LineInk::Accent
    }
}

/// The colour of the ring in `dark` or light: the focus role in the accent in force.
#[must_use]
pub fn color(dark: bool) -> [u8; 3] {
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let drawn = match accent_in_force(dark) {
        Some(accent) => {
            AccentPalette::new(&DefaultThemePalette, accent).color(Color::Focus, scheme)
        }
        None => DefaultThemePalette.color(Color::Focus, scheme),
    };
    [drawn.red, drawn.green, drawn.blue]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accent::{AccentPaint, legible_user_accent, set_user_accent};

    #[rstest::rstest]
    #[case::control_after_a_key(Ringed::Control, true, true)]
    #[case::control_after_a_click(Ringed::Control, false, true)]
    #[case::row_after_a_key(Ringed::ListRow, true, true)]
    #[case::row_after_a_click(Ringed::ListRow, false, false)]
    fn a_row_shows_its_ring_only_after_a_key(
        #[case] ringed: Ringed,
        #[case] by_key: bool,
        #[case] shows: bool,
    ) {
        assert_eq!(ringed.shows(by_key), shows);
    }

    const fn place(radius: f64, beside: f64, to_end: f64) -> Option<InBox> {
        Some(InBox {
            radius,
            beside,
            to_end,
        })
    }

    #[rstest::rstest]
    #[case::first_row(Ringed::ListRow, 0.0, 64.0, place(10.0, 1.0, 1.0), 9.0)]
    #[case::middle_row(Ringed::ListRow, 0.0, 64.0, place(10.0, 1.0, 65.0), 6.0)]
    #[case::end_of_a_square_box(Ringed::ListRow, 0.0, 64.0, place(0.0, 1.0, 1.0), 0.0)]
    #[case::row_in_no_box(Ringed::ListRow, 0.0, 64.0, None, 6.0)]
    #[case::round_control(Ringed::Control, 5.0, 24.0, None, 7.0)]
    #[case::control_at_the_end_of_a_box(Ringed::Control, 5.0, 24.0, place(10.0, 1.0, 0.0), 7.0)]
    #[case::filled_control(Ringed::Filled, 5.0, 24.0, None, 9.0)]
    #[case::low_control(Ringed::Control, 0.0, 8.0, None, 4.0)]
    fn the_corner_of_the_ring(
        #[case] ringed: Ringed,
        #[case] own_radius: f64,
        #[case] height: f64,
        #[case] in_box: Option<InBox>,
        #[case] expected: f64,
    ) {
        let found = ringed.corner(own_radius, height, in_box);
        assert!((found - expected).abs() < f64::EPSILON, "{found}");
    }

    #[test]
    fn a_line_on_a_selected_row_leaves_the_plain_accent() {
        assert_eq!(line_ink(true), LineInk::Ring);
        assert_eq!(line_ink(false), LineInk::Accent);
    }

    #[test]
    fn the_ring_of_a_row_stays_inside_it() {
        assert!(Ringed::ListRow.outset().abs() < f64::EPSILON);
        assert!(Ringed::Control.outset() > 0.0);
    }

    #[test]
    fn the_ring_of_a_filled_control_keeps_a_gap_at_either_width() {
        for increased_contrast in [false, true] {
            assert!(Ringed::Filled.outset() > width(increased_contrast));
        }
    }

    #[test]
    fn a_painted_ring_leaves_the_edge_of_an_outlined_control() {
        let gap = |outlined| {
            let (width, outset, _) = painted_outline(outlined);
            outset - width
        };
        assert!(gap(true) > 0.0);
        assert!(
            gap(false) < 0.0,
            "the ring of a plain control is on its edge"
        );
    }

    #[test]
    fn the_mark_of_a_control_is_the_ring_in_every_accent() {
        let steps = [0, 51, 102, 153, 204, 255];
        for [r, g] in steps.iter().flat_map(|&r| steps.map(|g| [r, g])) {
            for accent in steps.map(|b| [r, g, b]) {
                set_user_accent(Some(accent));
                for dark in [false, true] {
                    let paint = AccentPaint::new(accent, dark, Color::Card.srgb(dark));
                    assert_eq!(paint.control_mark(), color(dark), "{accent:?}, dark={dark}");
                }
            }
        }
        set_user_accent(None);
    }

    #[test]
    fn the_ring_takes_the_accent_in_force() {
        for chosen in [[0xc2, 0x41, 0x0c], [0x2e, 0x7d, 0x32]] {
            set_user_accent(Some(chosen));
            for dark in [false, true] {
                assert_eq!(Some(color(dark)), legible_user_accent(dark));
            }
        }
        set_user_accent(None);
    }
}

#[cfg(test)]
mod filled_button;
