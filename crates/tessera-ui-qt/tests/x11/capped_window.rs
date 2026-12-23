// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page in the real Preferences window when a narrow work area caps it below
//! the window width (`WindowSpec::fit` does that): the page then has less room, and the
//! cards must still hold their content. The offscreen platform's screen is 800 px wide and
//! cannot show a window of `CAPPED` px, so this runs on the X server of the `x11` live session.

use crate::support;
use crate::support::fixtures::State;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_qt::platform::shim::Root;

/// The width the window is capped to: narrower than the default window.
const CAPPED: u32 = 960;
const _: () = assert!(
    CAPPED < WindowSpec::PREFERENCES.width(),
    "the cap simulates a narrower work area"
);

crate::support::qt_tests! {
    fn the_cards_stay_inside_the_window_capped_by_a_narrow_work_area() {
        let (state, root) = crate::window::open("pt-BR", |_| Ok(()));
        show_layouts_at(&state, root, CAPPED);
        support::assert_card_inside_panel(&root, "window");
        // Hidden before the process exits: a window still shown while `exit` runs races its
        // render thread.
        assert!(root.set_bool("visible", false));
        support::settle();
    }

    /// The line that says where the layout shown is in use is the widest thing in its card: it
    /// must wrap, not hold the card wide.
    fn the_cards_hold_their_content_in_a_window_narrower_than_960_px() {
        let (state, root) = crate::window::open("pt-BR", |_| Ok(()));
        for narrow in [800, 720] {
            show_layouts_at(&state, root, narrow);
            support::assert_card_inside_panel(&root, &format!("window {narrow} px"));
        }
        assert!(root.set_bool("visible", false));
        support::settle();
    }

    /// At default window width (which only a real screen shows), the main-pane size control
    /// sits under its label area and fits inside the knobs area, in English and in Portuguese
    /// (the longer label).
    fn the_main_size_label_is_one_line_with_its_control_under_it_at_1120_px() {
        for locale in ["en", "pt-BR"] {
            let (state, root) = crate::window::open(locale, |_| Ok(()));
            show_layouts_at(&state, root, WindowSpec::PREFERENCES.width());
            let bounds = |object: &str| -> (f64, f64, f64, f64) {
                assert!(root.invoke_text("measureItem", object, 0));
                let raw = root
                    .text_of("preferences", "itemBounds")
                    .unwrap_or_else(|| panic!("{object} bounds missing"));
                let parts: Vec<f64> = raw
                    .split(',')
                    .map(|part| {
                        part.parse()
                            .unwrap_or_else(|_| panic!("{object} bounds invalid: {raw}"))
                    })
                    .collect();
                assert_eq!(parts.len(), 4, "{object} bounds invalid: {raw}");
                (parts[0], parts[1], parts[2], parts[3])
            };
            let (_, title_y, _, title_h) = bounds("layout-detail-knobs-title");
            let (slider_x, slider_y, slider_w, _) =
                bounds("layout-knob-session.main-pane-ratio-slider");
            let (knobs_x, _, knobs_w, _) = bounds("layout-detail-knobs");
            let title_end = title_y + title_h;
            assert!(
                slider_y >= title_end,
                "{locale}: at default width the control is not under the label area ({slider_y} < {title_end})"
            );
            let slider_end = slider_x + slider_w;
            let knobs_end = knobs_x + knobs_w;
            assert!(
                slider_end <= knobs_end + 0.5,
                "{locale}: the slider ends at {slider_end}, its area ends at {knobs_end}"
            );
            assert!(root.set_bool("visible", false));
            support::settle();
        }
    }
}

/// The window capped to `width` px, on its Layouts page.
fn show_layouts_at(state: &State, root: Root, width: u32) {
    assert!(root.set_text("preferences", "fixedWidth", &width.to_string()));
    let page = state
        .pages()
        .iter()
        .position(|page| page.section == SectionId::Layouts)
        .expect("a Layouts page");
    assert!(root.invoke_text("selectSection", "", i32::try_from(page).unwrap()));
    let measured = || -> Option<f64> { root.text_of("preferences", "width")?.parse().ok() };
    // The width counts once it holds: on a loaded X server the window manager answers an older
    // size late, and Qt reports that one until the next answer.
    let reached = || measured() == Some(f64::from(width));
    support::until(|| {
        reached() && {
            support::settle();
            reached()
        }
    });
    let got = measured().expect("the window has a width");
    println!("capped_window: the Preferences window is {got} px wide");
    assert!(
        (got - f64::from(width)).abs() < 0.5,
        "the window is {got} px wide, not {width}"
    );
}
