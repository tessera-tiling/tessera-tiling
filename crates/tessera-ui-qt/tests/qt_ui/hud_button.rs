// SPDX-License-Identifier: GPL-3.0-or-later
//! The button of the HUD card has the look the core gives it, in a light and in a dark scheme.

use crate::support;
use crate::support::fixtures::{PinnedScheme, Probe};
use crate::support::show_card;
use tessera_core::geometry::Rect;
use tessera_i18n::TextDirection;
use tessera_ui::hud::{HUD_BUTTON, fit_card};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::{CardContent, HUD_URL, load, qml_color};
use tessera_ui_qt::palette;

crate::support::qt_tests! {
    fn the_button_looks_as_the_core_says_in_both_schemes() {
        let drawn = DrawnValues::DEFAULT;
        let color = |spec| qml_color(palette::resolve(spec, true));
        let area = Rect::new(0, 0, 640, 480).expect("a work area");
        let room = fit_card(&drawn.hud, area, false, None).text_room;
        let content = CardContent { title: "Could not place Files".into(), ..CardContent::default() };
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            let root = support::track(load(HUD_URL, &drawn)).expect("the HUD loads");
            for text in ["Open", &"Open the page of this problem ".repeat(9)] {
                root.set_text("hud", "buttonLabels", &serde_json::json!([text]).to_string());
                show_card(root, &content, &drawn, TextDirection::Ltr, Some(area), 5000);
                support::settle();
                let label = root.number("hudButton0Label", "implicitWidth").ceil() as u32;
                let width = root.number("hudButton0", "width");
                assert_eq!(width, f64::from(HUD_BUTTON.width(label, room)), "{text}");
                assert_eq!(label + 2 * HUD_BUTTON.padding > room, text.len() > 4, "{text}");
                assert!(width <= root.number("card", "width"), "{text}: inside the card");
                // A label longer than the room wraps: the core's height is the smallest one.
                assert_eq!(
                    root.text_of("hudButton0Label", "truncated").as_deref(),
                    Some("false"),
                    "{text}"
                );
                let height = root.number("hudButton0", "height");
                if text.len() > 4 {
                    assert!(height > f64::from(HUD_BUTTON.height), "{text}: {height}");
                } else {
                    assert_eq!(height, f64::from(HUD_BUTTON.height), "{text}");
                }
            }
            assert_eq!(root.number("hudButton0Ground", "radius"), f64::from(HUD_BUTTON.radius));
            assert_eq!(root.text("hudButton0Ground", "color"), color(HUD_BUTTON.fill));
            let label = root.text("hudButton0Label", "color");
            assert_eq!(label, color(HUD_BUTTON.text).replacen("#ff", "#", 1));
        }
    }
}
