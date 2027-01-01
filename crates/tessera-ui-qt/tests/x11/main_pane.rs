// SPDX-License-Identifier: GPL-3.0-or-later
//! The slider of the main pane size under the real pointer (`xdotool`), in the Preferences window:
//! a click on its track and a drag of its handle.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use crate::x11::xdotool;
use tessera_ui::{PreferencesChange, SectionId};
use tessera_ui_test_support::conformance::main_pane_pointer_cases;

const SLIDER: &str = "layout-knob-session.main-pane-ratio-slider";
const VALUE: &str = "layout-knob-session.main-pane-ratio-unit";

/// Lets the pointer go at the place of each shared case, pressed there or on the handle.
fn each_pointer_case(from_the_handle: bool) {
    for case in main_pane_pointer_cases() {
        let open = OpenWindow::builder()
            .locale("en")
            .edit(move |model| model.main_pane_ratio_percent = case.initial)
            .follow(|model, change| {
                if let PreferencesChange::SetMainPaneRatio(size) = change {
                    model.main_pane_ratio_percent = *size;
                }
            })
            .open();
        open.show(SectionId::Layouts);
        assert!(
            open.root.scroll_to_item(SLIDER),
            "the slider comes into view"
        );
        support::settle();
        assert!(
            open.text(VALUE, "text")
                .starts_with(&case.initial.to_string())
        );
        assert!(open.sent().is_empty(), "{:?}", open.sent());

        let [x, y, _, height] = open
            .root
            .item_rect(SLIDER)
            .expect("the slider is in the window");
        let part = |name: &str| open.number(SLIDER, name);
        let release = x + part("background.x") + part("background.width") * case.at;
        let press = if from_the_handle {
            x + part("handle.x") + part("handle.width") / 2.0
        } else {
            release
        };
        let id = open.root.window_id().to_string();
        let down = ((y + height / 2.0) as i32).to_string();
        let move_to = |along: f64| {
            xdotool(&[
                "mousemove",
                "--window",
                &id,
                &(along as i32).to_string(),
                &down,
            ]);
            support::settle();
        };
        xdotool(&["windowfocus", "--sync", &id]);
        move_to(press);
        xdotool(&["mousedown", "1"]);
        support::settle();
        if from_the_handle {
            // A drag moves through the way between, as a hand does.
            move_to(f64::midpoint(press, release));
            move_to(release);
        }
        xdotool(&["mouseup", "1"]);
        assert!(
            support::until(|| open.held.borrow().main_pane_ratio_percent == case.expected),
            "{case:?}, changes {:?}",
            open.sent()
        );
        support::settle();
        assert_eq!(
            open.sent().last(),
            Some(&PreferencesChange::SetMainPaneRatio(case.expected))
        );
        assert_eq!(open.number(SLIDER, "value"), f64::from(case.expected));
        assert!(
            open.text(VALUE, "text")
                .starts_with(&case.expected.to_string())
        );
        // Hidden before the next window loads: a window still shown races its render thread.
        assert!(open.root.set_bool("visible", false));
        support::settle();
    }
}

crate::support::qt_tests! {
    fn a_click_on_the_track_goes_to_the_step_of_the_shared_case() {
        each_pointer_case(false);
    }

    fn a_drag_of_the_handle_ends_on_the_step_of_the_shared_case() {
        each_pointer_case(true);
    }
}
