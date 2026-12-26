// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// Each card holds a Move menu and a remove button that act on its own layout, named after it;
/// the menu offers only the moves that change its place.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_card_moves_and_removes_its_own_layout() {
    each_page(|page| {
        let named = |key: &str, layout: &str| en_with(key, &[("name", layout)]);
        let moves = |menu: &gtk4::MenuButton| menu.menu_model().map_or(0, |model| model.n_items());
        // Wide, the second card.
        let wide = en("ui-layout-wide");
        let (menu, remove) = page.card_controls(1);
        assert!(
            support::accessible_label_is(&menu, &named("ui-label-move-layout", &wide)),
            "the Move menu is named after its layout"
        );
        assert!(
            support::accessible_label_is(&remove, &named("ui-label-remove-layout", &wide)),
            "the remove button is named after its layout"
        );
        assert_eq!(
            moves(&page.card_controls(0).0),
            2,
            "the first moves only later or to the end"
        );
        assert_eq!(
            moves(&page.card_controls(3).0),
            2,
            "the last moves only earlier or to the start"
        );

        // The first move the second card offers after "Move to start" and "Move earlier".
        page.card_controls(1)
            .0
            .activate_action("menu.pick", Some(&2_u32.to_variant()))
            .expect("menu.pick activates");
        settle();
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetLayoutCycle(vec![
                LayoutId::Tall,
                LayoutId::Maximized,
                LayoutId::Wide,
                LayoutId::Column
            ]))
        );
        page.card_controls(0).1.emit_clicked();
        settle();
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SetLayoutCycle(vec![
                LayoutId::Maximized,
                LayoutId::Wide,
                LayoutId::Column
            ]))
        );
    });
}

/// "Use on {area}" names the area the reader is in, and using the layout reports the choice. The
/// notice that the order did not change is spoken, not drawn: `a11y::announced_outcomes`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_use_button_names_the_current_area() {
    each_page(|page| {
        page.select(2);
        assert_eq!(
            page.use_button()
                .expect("the use button")
                .label()
                .as_deref(),
            Some(
                en_with(
                    "ui-layouts-use-in",
                    &[("place", &en("ui-layouts-all-areas"))]
                )
                .as_str()
            ),
            "without named areas the layout goes to every area"
        );
    });
    each_page_with(two_areas_on_two_monitors, |page| {
        page.select(2);
        assert_eq!(
            page.use_button()
                .expect("the use button")
                .label()
                .as_deref(),
            Some(en_with("ui-layouts-use-in", &[("place", "A")]).as_str())
        );
        page.use_button().expect("the use button").emit_clicked();
        settle();
        assert_eq!(
            page.emitted.borrow().last(),
            Some(&PreferencesChange::SelectLayout(LayoutId::Maximized))
        );
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn main_pane_arrow_keys_follow_the_shared_cases() {
    for case in tessera_ui_test_support::conformance::main_pane_arrow_cases() {
        each_page_with(
            move |model| model.main_pane_ratio_percent = case.initial,
            move |page| {
                let slider = find_named(&page.scope, "session.main-pane-ratio-slider")
                    .expect("the size slider")
                    .downcast::<gtk4::Scale>()
                    .expect("a slider");
                assert_eq!(slider.value(), f64::from(case.initial), "{}", page.style);
                assert!(slider.grab_focus());
                assert!(wait_until(|| slider.has_focus()));
                press_keys(
                    &page.window,
                    &[if case.increase { "Right" } else { "Left" }],
                );
                assert!(
                    wait_until(
                        || page._open.session.borrow().main_pane_ratio_percent == case.expected
                    ),
                    "{}: {case:?}",
                    page.style
                );
                assert_eq!(slider.value(), f64::from(case.expected), "{}", page.style);
            },
        );
    }
}

/// The box and the buttons of a stepper.
struct Stepper {
    minus: gtk4::Button,
    shown: gtk4::Entry,
    plus: gtk4::Button,
}

impl Stepper {
    /// The first stepper in `widget`, which may be the box of one.
    #[track_caller]
    fn under(widget: &gtk4::Widget) -> Self {
        let shown: gtk4::Entry = support::find_by(widget, |entry: &gtk4::Entry| {
            entry.has_css_class("tessera-stepper-value")
        })
        .unwrap_or_else(|| panic!("no stepper with a box in {:?}", widget.widget_name()));
        Self {
            minus: shown.prev_sibling().and_downcast().expect("minus"),
            plus: shown.next_sibling().and_downcast().expect("plus"),
            shown,
        }
    }

    #[track_caller]
    fn of_the_main_windows(page: &Page) -> Self {
        Self::under(&find_named(&page.scope, "session.main-pane-count").expect("the number"))
    }
}

/// The number of main windows takes a typed number on Return and when the reader leaves the box,
/// steps from the text in the box, and shows the number in use again after Escape and after a
/// text that is no number.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_number_of_main_windows_can_be_typed() {
    each_page(|page| {
        let style = page.style;
        let number = || Stepper::of_the_main_windows(page);
        // The number in use, what its box shows, and how many changes the page asked for.
        let state = || {
            (
                page._open.session.borrow().main_pane_count,
                number().shown.text().to_string(),
                page.emitted.borrow().len(),
            )
        };
        // Wide is in use, so its card is shown and its number can be changed.
        let (first, shown, asked) = state();
        assert_eq!(shown, first.to_string(), "{style}");

        number().shown.set_text("3");
        number().shown.emit_activate();
        settle();
        assert_eq!(state(), (3, "3".into(), asked + 1), "{style}: Return");

        // A click on plus leaves the focus in the box and counts from the text in it.
        number().shown.grab_focus();
        number().shown.set_text("1");
        assert!(
            !number().minus.is_sensitive(),
            "{style}: minus at the least"
        );
        assert!(!number().plus.gets_focus_on_click(), "{style}");
        number().plus.emit_clicked();
        settle();
        assert_eq!(state(), (2, "2".into(), asked + 2), "{style}: a step");

        number().shown.grab_focus();
        number().shown.set_text("3");
        number().plus.grab_focus();
        settle();
        assert_eq!(state(), (3, "3".into(), asked + 3), "{style}: left the box");

        number().shown.set_text("none");
        number().shown.emit_activate();
        settle();
        assert_eq!(state(), (3, "3".into(), asked + 3), "{style}: a wrong text");
        // The reason leads with the sign of a failure until the reader confirms a good number.
        let signs = || {
            let icon = |image: &gtk4::Image| {
                image.is_mapped() && image.icon_name().as_deref() == Some("dialog-warning-symbolic")
            };
            support::find_by(&page.shown_card(), icon).is_some()
        };
        assert!(signs(), "{style}: the reason has no sign");
        number().shown.emit_activate();
        settle();
        assert!(!signs(), "{style}: the reason stayed");
        assert_eq!(state(), (3, "3".into(), asked + 3), "{style}: nothing new");

        number().shown.grab_focus();
        number().shown.set_text("1");
        press_keys(&page.window, &["Escape"]);
        settle();
        assert_eq!(state(), (3, "3".into(), asked + 3), "{style}: Escape");
        assert!(
            page.window.is_visible(),
            "{style}: Escape closed the window"
        );
        // The arrows step from the number in the box.
        number().shown.grab_focus();
        press_keys(&page.window, &["Down"]);
        settle();
        assert_eq!(state(), (2, "2".into(), asked + 4), "{style}: Down");
        press_keys(&page.window, &["Up"]);
        settle();
        assert_eq!(state(), (3, "3".into(), asked + 5), "{style}: Up");
    });
}

/// Each control of the card, used through its widget while the page shows monitor A: the change
/// goes to the session for that monitor, and the widget shows what the session then holds.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_control_of_the_card_sends_its_change_and_shows_the_answer() {
    use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
    each_session(
        true,
        |_| {},
        |page, card| {
            let card = card.expect("private settings session");
            let style = page.style;
            let session = || page._open.session.borrow();
            // The last change went to the monitor of the page.
            let on_monitor = |wanted: PreferencesChange| {
                assert_eq!(
                    page.emitted.borrow().last(),
                    Some(&PreferencesChange::OnOutput {
                        output: card.model().layout_output.unwrap(),
                        change: Box::new(wanted)
                    }),
                    "{style}"
                );
            };
            let slider = || -> gtk4::Scale {
                find_named(&page.scope, "session.main-pane-ratio-slider")
                    .expect("the size slider")
                    .downcast()
                    .expect("a slider")
            };
            let spin = |under: &gtk4::Widget| -> gtk4::SpinButton {
                support::find_by(under, |_: &gtk4::SpinButton| true).expect("a number field")
            };
            let row = |name: &str| spin(&find_named(&page.scope, name).expect("the control"));

            // A drag, which GTK calls a jump, stops at the nearest mark.
            use gtk4::ScrollType::{End, Jump, Start, StepBackward, StepForward};
            for (scroll, to, size) in [
                (Start, 30.0, 30),
                (StepForward, 40.0, 40),
                (StepForward, 50.0, 50),
                (StepBackward, 40.0, 40),
                (Jump, 57.0, 60),
                (Jump, 62.0, 60),
                (End, 70.0, 70),
                (Jump, 40.0, 40),
            ] {
                slider().emit_by_name::<bool>("change-value", &[&scroll, &to]);
                settle();
                on_monitor(PreferencesChange::SetMainPaneRatio(size));
                assert_eq!(slider().value(), f64::from(size), "{style}");
            }
            let shown: Vec<_> = support::widgets_under(&page.scope)
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                .map(|label| label.text().to_string())
                .collect();
            let numbers = MAIN_PANE_SIZES.map(|size| size.to_string());
            assert!(
                shown
                    .windows(numbers.len())
                    .any(|labels| *labels == numbers),
                "{style}: the numbers under the slider: {shown:?}"
            );

            let count = || Stepper::of_the_main_windows(page);
            count().plus.emit_clicked();
            settle();
            on_monitor(PreferencesChange::SetMainPaneCount(2));
            assert_eq!(count().shown.text(), "2", "{style}");

            // The stepper under the picture is the first of the card.
            let before = card.saved();
            let sample = || Stepper::under(&page.shown_card());
            assert_eq!(sample().shown.text(), "4", "{style}: the sample windows");
            sample().plus.emit_clicked();
            settle();
            assert_eq!(sample().shown.text(), "5", "{style}");

            assert_eq!(card.saved(), before);
            row("layouts.resize-interval").set_value(12.0);
            settle();
            assert_eq!(session().layouts.window_resize_step, 12.0, "{style}");
            assert_eq!(row("layouts.resize-interval").value(), 12.0, "{style}");

            // Tall starts second. Move it to the start, then remove it.
            let cycle = || session().layouts.active_cycle.clone();
            let mut titles = page.card_titles();
            titles.swap(0, 1);
            let (menu, _) = page.card_controls(1);
            menu.activate_action("menu.pick", Some(&0_u32.to_variant()))
                .expect("menu.pick activates");
            settle();
            assert_eq!(cycle(), [LayoutId::Tall, LayoutId::Wide, LayoutId::Column]);
            assert_eq!(page.card_titles(), titles);
            page.card_controls(0).1.emit_clicked();
            settle();
            assert_eq!(cycle(), [LayoutId::Wide, LayoutId::Column]);
            assert_eq!(page.card_titles(), titles[1..]);

            // The next card is not in use: its main pane is not offered until it is.
            page.select(0);
            assert!(!slider().is_sensitive(), "{style}");
            page.use_button()
                .expect("the button is shown")
                .emit_clicked();
            settle();
            on_monitor(PreferencesChange::SelectLayout(cycle()[0]));
            assert!(slider().is_sensitive(), "{style}");
        },
    );
}
