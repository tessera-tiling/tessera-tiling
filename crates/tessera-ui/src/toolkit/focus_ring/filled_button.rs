// SPDX-License-Identifier: GPL-3.0-or-later
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::names::Color;

#[test]
fn filled_button_paints_leave_a_visible_gap_before_the_ring() {
    let mut wrong = Vec::new();
    for (name, track, fill, ink, flat, separate) in [
        ("primary", None, Some(Color::Accent), None, false, true),
        (
            "primary ink",
            None,
            None,
            Some(Color::OnAccent),
            false,
            true,
        ),
        ("destructive", None, Some(Color::Danger), None, false, true),
        (
            "chosen level",
            Some((Color::Card, true)),
            None,
            None,
            false,
            true,
        ),
        (
            "free level",
            Some((Color::Card, false)),
            None,
            None,
            false,
            false,
        ),
        ("text", None, None, None, true, false),
        (
            "selection text",
            None,
            None,
            Some(Color::OnSelection),
            false,
            false,
        ),
        ("secondary", None, None, None, false, false),
    ] {
        let paint = DrawnValues::iced_button_paint(track, fill, ink, flat);
        let (width, outset, _) = paint.focus_outline();
        let correct = if separate {
            outset > width
        } else {
            outset == 0.0
        };
        if !correct {
            wrong.push(format!(
                "{name}: width={width}, outset={outset}, separate={separate}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "filled button ring has no gap: {wrong:#?}"
    );
}
