// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;
use tessera_ui_test_support::assert_eq;

fn button(name: &'static str, frame: (u32, u32, u32, u32), chosen_level: bool) -> Item {
    let mut style = crate::surface_draw::Style::default();
    style.levels = chosen_level.then(|| (DrawnValues::DEFAULT.levels(), true));
    Item {
        id: window_id().child(name),
        frame,
        widget: Widget::Button("See".into()),
        enabled: true,
        style,
        semantics: crate::surface_draw::Semantics::default(),
    }
}

/// What covers a control covers its focus ring too, as a toast at the foot of the page does.
#[test]
fn a_cover_hides_the_focus_ring_of_the_control_under_it() {
    for chosen_level in [false, true] {
        let control = button("control", (20, 20, 80, 30), chosen_level);
        let cover = button("cover", (4, 4, 112, 62), false);
        let items = [control, cover];
        for dark in [false, true] {
            let pixels = |focus| render_scaled(&items, (120, 70), dark, focus, 2);
            assert!(
                pixels(Some(&items[0].id)) == pixels(None),
                "the ring shows through the cover, level={chosen_level}, dark={dark}"
            );
        }
    }
}

/// The outline of a chosen level and the ring around it are two lines with the page between them.
#[test]
fn a_chosen_level_shows_its_outline_and_its_focus_ring() {
    let level = button("level", (20, 20, 80, 30), true);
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

#[test]
fn a_filled_button_keeps_a_gap_before_its_focus_ring() {
    for fill in [Color::Accent, Color::Danger] {
        let mut control = button("filled", (20, 20, 80, 30), false);
        control.style.fill = Some(fill);
        for dark in [false, true] {
            let draw =
                |focus| render_scaled(std::slice::from_ref(&control), (120, 70), dark, focus, 2);
            let (plain, focused) = (draw(None), draw(Some(&control.id)));
            let at = |pixels: &[u8], x: usize| -> [u8; 3] {
                let pixel = 70 * 240 + 2 * x;
                pixels[pixel * 4..][..3].try_into().unwrap()
            };
            let [r, g, b, _] = theme(dark).palette().background.into_rgba8();
            for pixels in [&plain, &focused] {
                assert!(
                    at(pixels, 19)
                        .iter()
                        .zip([r, g, b])
                        .all(|(a, b)| a.abs_diff(b) <= 2),
                    "filled button has no painted gap: {fill:?}, dark={dark}"
                );
            }
            let [r, g, b, _] = crate::surface_draw::role(Color::Focus, dark).into_rgba8();
            assert!(
                at(&focused, 17)
                    .iter()
                    .zip([r, g, b])
                    .all(|(a, b)| a.abs_diff(b) <= 2),
                "filled button focus ring is missing: {fill:?}, dark={dark}"
            );
            assert_eq!(at(&plain, 24), at(&focused, 24), "focus changed the fill");
        }
    }
}
