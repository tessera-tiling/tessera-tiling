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

/// Each control of the card, used through its widget while the page shows monitor 7: the change
/// goes to the session for that monitor, and the widget shows what the session then holds.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_control_of_the_card_sends_its_change_and_shows_the_answer() {
    use tessera_ui::preferences::pages::layouts::RATIO_PRESETS;
    each_page_with(
        |model| {
            model.layout_output = Some(7);
            model.main_pane_ratio_percent = 50;
        },
        |page| {
            let style = page.style;
            let session = || page._open.session.borrow();
            // The last change went to the monitor of the page.
            let on_monitor = |wanted: PreferencesChange| {
                assert_eq!(
                    page.emitted.borrow().last(),
                    Some(&PreferencesChange::OnOutput {
                        output: 7,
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

            for percent in RATIO_PRESETS {
                let title = format!("{percent}%");
                let chip = || {
                    support::widgets_under(&page.shown_card())
                        .into_iter()
                        .find(|widget| {
                            widget.is::<gtk4::ToggleButton>()
                                && Page::labels(widget)
                                    .iter()
                                    .any(|label| label.text() == title)
                        })
                        .and_downcast::<gtk4::ToggleButton>()
                        .unwrap_or_else(|| panic!("{style}: the {title} button is shown"))
                };
                chip().emit_clicked();
                settle();
                on_monitor(PreferencesChange::SetMainPaneRatio(percent));
                assert_eq!(slider().value(), f64::from(percent), "{style}");
                assert!(chip().is_active(), "{style}: {title} shows as chosen");
            }

            slider().set_value(40.0);
            settle();
            on_monitor(PreferencesChange::SetMainPaneRatio(40));
            assert_eq!(slider().value(), 40.0, "{style}");

            row("session.main-pane-count").spin(gtk4::SpinType::StepForward, 1.0);
            settle();
            on_monitor(PreferencesChange::SetMainPaneCount(
                session().main_pane_count,
            ));
            assert_eq!(
                row("session.main-pane-count").value(),
                f64::from(session().main_pane_count),
                "{style}"
            );

            // The stepper under the picture is the first number field of the card.
            let sample = || spin(&page.shown_card());
            assert_eq!(sample().value(), 4.0, "{style}: the sample windows");
            sample().spin(gtk4::SpinType::StepForward, 1.0);
            settle();
            assert_eq!(sample().value(), 5.0, "{style}");

            row("layouts.resize-interval").set_value(12.0);
            settle();
            assert_eq!(session().layouts.window_resize_step, 12.0, "{style}");
            assert_eq!(row("layouts.resize-interval").value(), 12.0, "{style}");

            // Wide, the second card, is the layout in use.
            let cycle = || session().layouts.active_cycle.clone();
            let before = cycle();
            let (menu, _) = page.card_controls(1);
            menu.activate_action("menu.pick", Some(&0_u32.to_variant()))
                .expect("menu.pick activates");
            settle();
            assert_ne!(cycle(), before, "{style}: the layout moved");
            let place = cycle()
                .iter()
                .position(|id| *id == LayoutId::Wide)
                .expect("Wide");
            page.card_controls(place).1.emit_clicked();
            settle();
            assert!(
                !cycle().contains(&LayoutId::Wide),
                "{style}: the layout left the cycle"
            );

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
