// SPDX-License-Identifier: GPL-3.0-or-later
use super::fixture::*;
use super::selection_bar::follows;
use crate::support;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn move_to_on_a_row_moves_that_window_and_offers_undo() {
    gtk4::test_synced(|| {
        let (window, changes) = present("row-move", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let listed = destinations(&row_control::<gtk4::DropDown>(root, "1"));
        assert_eq!(
            listed,
            ["Workspace 2", "Workspace 3"],
            "the area the window is in is not a destination"
        );
        assert!(
            find_by(root, |count: &gtk4::Label| count
                .text()
                .ends_with("selected"))
            .is_none(),
            "moving one row needs no selection"
        );

        pick(root, 1, "Workspace 2");
        assert_eq!(moves(&changes), vec![(1, 1)]);
        assert!(
            texts(root).contains(&"Firefox moved to Workspace 2.".to_owned()),
            "the move is reported: {:?}",
            texts(root)
        );
        assert!(
            support::find_widget(root, &|widget| widget.widget_name() == "1").is_none(),
            "the moved window left the list"
        );
        press_card(&card(root, 1));
        assert!(
            support::find_widget(root, &|widget| widget.widget_name() == "1").is_some(),
            "the moved window is listed in its new area"
        );

        button_labelled(root, "Undo").emit_clicked();
        assert_eq!(moves(&changes)[1..], [(1, 0)]);
        assert!(
            support::find_widget(root, &|widget| widget.widget_name() == "1").is_none(),
            "undo puts the window back"
        );
        press_card(&card(root, 0));
        assert!(support::find_widget(root, &|widget| widget.widget_name() == "1").is_some());
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn focus_stays_on_the_page_after_a_move_and_after_undo() {
    focus_after_move_and_undo("focus-after-move", model);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn focus_stays_on_the_page_after_a_move_and_undo_when_following() {
    focus_after_move_and_undo("focus-after-move-following", follows);
}

fn focus_after_move_and_undo(id: &'static str, build: fn() -> PreferencesModel) {
    gtk4::test_synced(move || {
        let (window, _changes) = present_with(id, build, windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let focused = || gtk4::prelude::RootExt::focus(&window).expect("a widget holds the focus");
        row_control::<gtk4::DropDown>(root, "1").grab_focus();
        pick(root, 1, "Workspace 2");
        support::settle();
        // Near the move: Undo, the filter, or the row's own trigger (a followed move keeps the
        // row, so the drop-down that was used keeps the focus).
        let near = |what: &str, targets: &[gtk4::Widget]| {
            let now = focused();
            assert!(
                targets.iter().any(|t| now == *t || now.is_ancestor(t)),
                "{what}: the focus is on {} ({})",
                now.widget_name(),
                now.type_().name()
            );
        };
        let row = || {
            support::find_widget(root, &|w| {
                w.widget_name() == "1" && w.is::<gtk4::DropDown>()
            })
        };
        let undo = button_labelled(root, "Undo");
        let mut targets = vec![undo.clone().upcast::<gtk4::Widget>()];
        targets.extend(row());
        near("after a move", &targets);
        undo.emit_clicked();
        support::settle();
        let search = support::named::<gtk4::Entry>(root, "session.window-search");
        let mut targets = vec![search.upcast::<gtk4::Widget>()];
        targets.extend(row());
        near("after Undo", &targets);
        window.close();
    });
}

fn one_monitor_model() -> PreferencesModel {
    let mut model = model();
    model.outputs = vec!["DP-2".into(), "DP-0".into()];
    model.scope = tessera_ui::preferences::ScopeChoice::Output("DP-0".into());
    model
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn with_one_monitor_in_scope_a_row_still_moves_and_undoes() {
    gtk4::test_synced(|| {
        let (window, changes) = present_with("one-monitor", one_monitor_model, windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        pick(root, 1, "Workspace 2");
        assert_eq!(moves(&changes), vec![(1, 1)]);
        let undo = button_labelled(root, "Undo");
        undo.emit_clicked();
        assert_eq!(moves(&changes)[1..], [(1, 0)]);
        window.close();
    });
}

fn without_areas_model() -> PreferencesModel {
    let mut model = model();
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "No workspaces here".into());
    model.monitor_move_targets = vec![(1, "Left".into()), (2, "Right".into())];
    model
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn without_areas_the_cards_are_monitors_and_a_row_moves_to_one() {
    gtk4::test_synced(|| {
        let on_left = OpenWindows::Listed(vec![OpenWindowRow {
            app_name: None,
            size: None,
            placement: Some(WindowPlacement {
                output: Some(1),
                ..WindowPlacement::new(tessera_core::layout::WindowId::new(1), 0)
            }),
            ..placed("Firefox", Some("Docs"), 1, 0, false)
        }]);
        let (window, changes) = present_with("no-areas", without_areas_model, on_left, &[]);
        let root = window.upcast_ref::<gtk4::Widget>();

        assert_eq!(board_cards(root).len(), 2, "the cards are the monitors");

        pick(root, 1, "Right");
        assert!(changes.borrow().iter().any(|change| matches!(
            change,
            PreferencesChange::MoveWindowToMonitor {
                window,
                output: 2
            } if window.raw() == 1
        )));
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_states_no_reason_for_a_missing_destination() {
    gtk4::test_synced(|| {
        fn cannot_move() -> PreferencesModel {
            let mut model = model();
            model
                .general
                .unavailable
                .insert("workspaces.assignments".into(), "Cannot move".into());
            model.monitor_move_targets.clear();
            model
        }
        let (window, _) = present_with("no-reason", cannot_move, windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let page = support::section_stack(root)
            .child_by_name("session")
            .expect("the Areas and windows page");

        row_select(&page, "1");
        let shown = texts(&page);
        assert!(
            !shown.iter().any(|text| text.contains("Cannot move")),
            "{shown:?}"
        );
        assert!(
            find_by::<gtk4::DropDown>(
                &support::named::<gtk4::Widget>(&page, "session.windows"),
                |_| true
            )
            .is_none(),
            "a row has no destination control"
        );
        select(&page, 1);
        support::settle();
        assert!(
            label_showing(
                &page,
                &Localizer::with_locale("en").text("ui-areas-move-selected-to")
            )
            .is_none(),
            "the selection bar has no move"
        );
        window.close();
    });
}

/// The "Move to…" chooser of a row shows its whole text on one line, is no smaller than the
/// table's minimum target, and is set in the regular weight.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_move_to_chooser_shows_its_text_at_the_minimum_target_and_the_regular_weight() {
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    let least = tessera_ui_tables::gtk::GnomeHig.metric(Measure::MinTarget) as i32;
    gtk4::test_synced(move || {
        let (window, _changes) = present("move-to-metrics", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let chooser = row_control::<gtk4::DropDown>(root, "1");
        let (_, natural_width, _, _) = chooser.measure(gtk4::Orientation::Horizontal, -1);
        let (_, one_line, _, _) = chooser.measure(gtk4::Orientation::Vertical, natural_width);
        assert!(
            chooser.width() >= natural_width && chooser.height() <= one_line,
            "the Move to chooser is {}x{}, its text needs {natural_width}x{one_line}",
            chooser.width(),
            chooser.height()
        );
        assert!(
            chooser.width() >= least && chooser.height() >= least,
            "the Move to chooser is {}x{}, under the {least} px minimum target",
            chooser.width(),
            chooser.height()
        );
        let weight = chooser
            .pango_context()
            .font_description()
            .map(|d| d.weight());
        assert_eq!(
            weight,
            Some(gtk4::pango::Weight::Normal),
            "the Move to chooser is set in the regular weight"
        );
        window.close();
    });
}
