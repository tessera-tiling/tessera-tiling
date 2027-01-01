// SPDX-License-Identifier: GPL-3.0-or-later
//! The slider of the main pane size, in both looks: the real pointer on its track and its handle,
//! and a size that is not one of its steps.

use super::*;
use tessera_ui_test_support::conformance::{MAIN_PANE_KEPT_SIZES, main_pane_pointer_cases};

fn slider(page: &Page) -> gtk4::Scale {
    find_named(&page.scope, "session.main-pane-ratio-slider")
        .expect("the size slider")
        .downcast()
        .expect("a slider")
}

/// The part of `slider` with the CSS name `name`.
fn part(slider: &gtk4::Scale, name: &str) -> gtk4::Widget {
    find_widget(slider.upcast_ref(), &|widget| widget.css_name() == name)
        .unwrap_or_else(|| panic!("the slider has no {name}"))
}

/// Lets the pointer go at the place of each shared case, pressed there or on the handle.
fn each_pointer_case(test: &'static str, from_the_handle: bool) {
    if !support::test_env::require_profile(test, &["x11", "all"]) {
        return;
    }
    for case in main_pane_pointer_cases() {
        each_page_with(
            move |model| model.main_pane_ratio_percent = case.initial,
            move |page| {
                let slider = slider(page);
                // The page scrolls to the control that takes the focus.
                assert!(slider.grab_focus());
                support::settle_layout();
                let track = part(&slider, "trough");
                let middle = f64::from(track.height()) / 2.0;
                let release = (f64::from(track.width()) * case.at, middle);
                let press = if from_the_handle {
                    let handle = part(&slider, "slider")
                        .compute_bounds(&track)
                        .expect("the handle is on the track");
                    (f64::from(handle.x() + handle.width() / 2.0), middle)
                } else {
                    release
                };
                support::press_and_release(&page.window, &track, press, release);
                assert!(
                    wait_until(
                        || page._open.session.borrow().main_pane_ratio_percent == case.expected
                    ),
                    "{}: {case:?}, changes {:?}",
                    page.style,
                    page.emitted.borrow()
                );
                assert_eq!(slider.value(), f64::from(case.expected), "{}", page.style);
                assert_eq!(
                    page.emitted.borrow().last(),
                    Some(&PreferencesChange::SetMainPaneRatio(case.expected)),
                    "{}",
                    page.style
                );
            },
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_on_the_track_goes_to_the_step_of_the_shared_case() {
    each_pointer_case(
        "a_click_on_the_track_goes_to_the_step_of_the_shared_case",
        false,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_drag_of_the_handle_ends_on_the_step_of_the_shared_case() {
    each_pointer_case(
        "a_drag_of_the_handle_ends_on_the_step_of_the_shared_case",
        true,
    );
}

/// The page shows and speaks the size the session holds, and asks for no other.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_size_that_is_no_step_is_shown_spoken_and_kept() {
    for kept in MAIN_PANE_KEPT_SIZES {
        each_page_with(
            move |model| model.main_pane_ratio_percent = kept,
            move |page| {
                support::settle_layout();
                let slider = slider(page);
                let line = slider.parent().expect("the slider stands in its line");
                let shown = Page::labels(&line);
                assert!(
                    shown.iter().any(|label| label.text() == kept.to_string()
                        && support::is_shown(label.upcast_ref())),
                    "{}: {kept} is not shown",
                    page.style
                );
                let spoken =
                    support::accessible_property_text(&slider, gtk4::AccessibleProperty::ValueText)
                        .unwrap_or_default();
                assert!(
                    spoken.contains(&kept.to_string()),
                    "{}: a reader hears {spoken:?} for {kept}",
                    page.style
                );
                assert!(
                    page.emitted.borrow().is_empty(),
                    "{}: {:?}",
                    page.style,
                    page.emitted.borrow()
                );
                assert_eq!(
                    page._open.session.borrow().main_pane_ratio_percent,
                    kept,
                    "{}",
                    page.style
                );
            },
        );
    }
}
