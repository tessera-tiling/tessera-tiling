// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;

/// The outline of a chosen level and the ring around it are two lines with the page between them.
#[test]
fn a_chosen_level_shows_its_outline_and_its_focus_ring() {
    let mut style = crate::surface_draw::Style::default();
    style.levels = Some((DrawnValues::DEFAULT.levels(), true));
    let level = Item {
        id: window_id().child("level"),
        frame: (20, 20, 80, 30),
        widget: Widget::Button("See".into()),
        enabled: true,
        style,
        semantics: crate::surface_draw::Semantics::default(),
    };
    let size = (120, 70);
    for dark in [false, true] {
        let pixels = |focus| render_scaled(std::slice::from_ref(&level), size, dark, focus, 2);
        // The colour on the middle line of the button, `x` points from the left of the window.
        let at = |pixels: &[u8], x: f64| -> [u8; 3] {
            let pixel = (70 * size.0 * 2) as usize + (x * 2.0) as usize;
            pixels[pixel * 4..][..3].try_into().unwrap()
        };
        let near = |found: [u8; 3], wanted: iced::Color, part: &str| {
            let [r, g, b, _] = wanted.into_rgba8();
            let apart = found
                .iter()
                .zip([r, g, b])
                .map(|(a, b)| a.abs_diff(b))
                .max();
            assert!(
                apart <= Some(2),
                "{part}: {found:?}, {wanted:?}, dark={dark}"
            );
        };
        let native = theme(dark);
        let ground = native.palette().background;
        let button = crate::surface_draw::button_style(
            &level.style,
            &native,
            iced::widget::button::Status::Active,
            dark,
        );
        let (plain, focused) = (pixels(None), pixels(Some(&level.id)));
        for shown in [&plain, &focused] {
            near(at(shown, 20.5), button.border.color, "outline");
            near(at(shown, 19.0), ground, "gap");
        }
        near(at(&plain, 17.0), ground, "no ring");
        near(
            at(&focused, 17.0),
            crate::surface_draw::role(Color::Focus, dark),
            "ring",
        );
    }
}
