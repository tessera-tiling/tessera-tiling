// SPDX-License-Identifier: GPL-3.0-or-later
//! The button of the HUD card has the look the core gives it, in a light and in a dark scheme.

use crate::support;
use crate::support::fixtures::{PinnedScheme, Probe};
use tessera_ui::hud::HUD_BUTTON;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::{HUD_URL, load, qml_color};
use tessera_ui_qt::palette;

crate::support::qt_tests! {
    fn the_button_looks_as_the_core_says_in_both_schemes() {
        let color = |spec| qml_color(palette::resolve(spec, true));
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            let root = support::track(load(HUD_URL, &DrawnValues::DEFAULT)).expect("the HUD loads");
            root.set_text("hud", "buttonLabels", r#"["Open"]"#);
            let content = serde_json::json!({
                "message": "Could not place Files", "detail": "", "summary": "", "frames": "",
                "mark": true, "sign": "",
            });
            assert!(root.invoke_text("present", &content.to_string(), 5000));
            support::settle();
            assert_eq!(root.number("hudButton0", "height"), f64::from(HUD_BUTTON.height));
            assert_eq!(
                root.number("hudButton0", "width"),
                root.number("hudButton0Label", "implicitWidth").ceil() + 2.0 * f64::from(HUD_BUTTON.padding)
            );
            assert_eq!(root.number("hudButton0Ground", "radius"), f64::from(HUD_BUTTON.radius));
            assert_eq!(root.text("hudButton0Ground", "color"), color(HUD_BUTTON.fill));
            let label = root.text("hudButton0Label", "color");
            assert_eq!(label, color(HUD_BUTTON.text).replacen("#ff", "#", 1));
        }
    }
}
