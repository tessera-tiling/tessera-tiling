// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget-level proof of the parts of the "Areas and windows" page that work
//! with the monitors: the segmented monitor selector above the cards, which
//! narrows the cards' counts and the list to the windows of one monitor,
//! "Create rule…", which hands the rule editor the window's application and
//! its title, and the "When moving" group, drawn only while areas move windows.
//!
//! The page lives in a GTK window, so these need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_areas_monitors`.

use crate::support;

use support::{cards, find_by, find_named, press_card, row_control, texts_under};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferenceTab, PreferencesModel, WindowPlacement,
    WorkspaceLayoutRow,
};

/// The select control of the row of the window `id`: the check box the core draws there.
fn row_select(root: &gtk4::Widget, id: &str) -> gtk4::CheckButton {
    let rule = row_control::<gtk4::Button>(root, id);
    let row = rule
        .ancestor(gtk4::ListBoxRow::static_type())
        .expect("the row of the control");
    find_by(&row, |_: &gtk4::CheckButton| true)
        .unwrap_or_else(|| panic!("no select control in the row of {id}"))
}

fn on(app: &str, title: Option<&str>, window: u64, area: u32, output: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: title.map(str::to_owned),
        placement: Some(WindowPlacement {
            output: Some(output),
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

/// Two workspaces and `monitors` able to receive a window, the session on the first workspace.
fn model(monitors: &[(u32, &str)]) -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    );
    model.active_tab = PreferenceTab::Session;
    model.workspace_layout_rows = (0..2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Workspace {}", workspace + 1),
            layout: tessera_core::layout::LayoutId::Tall,
        })
        .collect();
    model.monitor_move_targets = monitors
        .iter()
        .map(|(id, name)| (*id, (*name).to_owned()))
        .collect();
    model
}

/// Firefox alone on the first monitor; Mail and Notes on the second, all on the first workspace.
fn windows() -> OpenWindows {
    OpenWindows::Listed(vec![
        on("Firefox", Some("Docs"), 1, 0, 1),
        on("Mail", Some("Inbox"), 2, 0, 2),
        on("Notes", None, 4, 0, 2),
    ])
}

fn present(id: &str, model: PreferencesModel) -> gtk4::ApplicationWindow {
    gtk4::init().expect("GTK display");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_areas_monitors.{id}"
    ));
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
        &app,
        &tessera_ui_gtk_toolkit::preferences::PlainLook,
        &tessera_ui_gtk_toolkit::PreferencesServices::new(
            Rc::new(move || model.clone()),
            Rc::new(|_| Ok(())),
        )
        .with_open_windows(Rc::new(windows)),
    );
    window.present();
    support::settle();
    window
}

/// The system refuses area moves, so the page moves windows to the monitors instead.
fn monitor_moves(mut model: PreferencesModel) -> PreferencesModel {
    model.general.unavailable.insert(
        "workspaces.assignments".to_owned(),
        "Cannot move".to_owned(),
    );
    model
}

fn card_texts(root: &gtk4::Widget, area: usize) -> Vec<String> {
    let mut texts = Vec::new();
    let board = support::named::<gtk4::Widget>(root, "session.board");
    texts_under(&cards(&board).swap_remove(area), &mut texts);
    texts
}

/// The tab of the monitor called `name`: a chip, the segment of one control.
fn tab(root: &gtk4::Widget, name: &str) -> Option<gtk4::ToggleButton> {
    find_by(root, |tab: &gtk4::ToggleButton| {
        tab.label().is_some_and(|label| label.ends_with(name))
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn with_two_monitors_a_selector_narrows_the_list_to_one_of_them() {
    gtk4::test_synced(|| {
        let window = present("tabs", model(&[(1, "DP-1"), (2, "HDMI-1")]));
        let root = window.upcast_ref::<gtk4::Widget>();

        let first = tab(root, "DP-1").expect("two monitors offer the selector");
        let second = tab(root, "HDMI-1").expect("a tab for each monitor");
        assert!(
            first.is_active(),
            "the first monitor is chosen at the start"
        );
        let lists = |app: &str| {
            let mut texts = Vec::new();
            texts_under(
                &support::named::<gtk4::Widget>(root, "session.windows"),
                &mut texts,
            );
            texts.iter().any(|text| text.starts_with(app))
        };
        assert!(lists("Firefox"));
        assert!(!lists("Mail"), "Mail is on the other monitor");

        second.emit_clicked();
        assert!(!first.is_active(), "the segments are exclusive");
        assert!(lists("Mail"));
        assert!(lists("Notes"));
        assert!(!lists("Firefox"));
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_monitor_boxes_are_a_compact_row_as_wide_as_their_boxes() {
    // The row is inline: it ends at the last monitor box, not at the page edge.
    gtk4::test_synced(|| {
        let window = present("tabs-compact", model(&[(1, "DP-1"), (2, "HDMI-1")]));
        let root = window.upcast_ref::<gtk4::Widget>();
        let last = tab(root, "HDMI-1").expect("a tab for each monitor");
        let track = last.parent().expect("the boxes sit in one row");
        let page = track
            .ancestor(gtk4::ScrolledWindow::static_type())
            .expect("the track is on a scrolled page");
        assert!(
            track.width() < page.width() / 2,
            "the track hugs its tabs ({} of {} px)",
            track.width(),
            page.width()
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_monitor_box_is_drawn_at_the_size_of_its_monitor() {
    // A portrait monitor left of a landscape one (`.mon-node`): each box is the core's share of
    // its monitor, so the map shows the arrangement, not two equal chips.
    gtk4::test_synced(|| {
        let mut model = model(&[(1, "DP-0"), (2, "DP-2")]);
        model.monitor_sizes = [(1, (1080, 1920)), (2, (2560, 1440))].into();
        let window = present("tabs-sized", model);
        let root = window.upcast_ref::<gtk4::Widget>();
        let portrait = tab(root, "DP-0").expect("a box for each monitor");
        let landscape = tab(root, "DP-2").expect("a box for each monitor");
        // The box is the chip's border box: `width()` leaves its padding out.
        let size = |chip: &gtk4::ToggleButton| {
            let bounds = chip.compute_bounds(chip).expect("a laid-out box");
            (
                bounds.width().round() as i32,
                bounds.height().round() as i32,
            )
        };
        assert!(
            size(&portrait).0 >= 76 && size(&portrait).1 >= 92,
            "the portrait box is 76 x 92: {:?}",
            size(&portrait)
        );
        assert!(
            size(&landscape).0 >= 123 && size(&landscape).1 >= 69,
            "the landscape box is 123 x 69: {:?}",
            size(&landscape)
        );
        assert!(
            size(&portrait).1 > size(&portrait).0 && size(&landscape).0 > size(&landscape).1,
            "the boxes keep their monitors' shapes: {:?} {:?}",
            size(&portrait),
            size(&landscape)
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cards_count_the_windows_of_the_chosen_monitor() {
    gtk4::test_synced(|| {
        let window = present("counts", model(&[(1, "DP-1"), (2, "HDMI-1")]));
        let root = window.upcast_ref::<gtk4::Widget>();

        assert!(
            card_texts(root, 0)
                .iter()
                .any(|text| text.contains("1 window")),
            "one window on the first monitor: {:?}",
            card_texts(root, 0)
        );
        tab(root, "HDMI-1").expect("a tab").emit_clicked();
        assert!(
            card_texts(root, 0)
                .iter()
                .any(|text| text.contains("2 windows")),
            "two windows on the second monitor: {:?}",
            card_texts(root, 0)
        );
        window.close();
    });
}

/// The entries of the pop-up `dropdown`, in order.
fn entries(dropdown: &gtk4::DropDown) -> Vec<String> {
    let model = dropdown.model().expect("the pop-up has a model");
    (0..model.n_items())
        .filter_map(|position| model.item(position))
        .filter_map(|item| item.downcast::<gtk4::StringObject>().ok())
        .map(|text| text.string().to_string())
        .collect()
}

/// The destinations a pop-up offers: the entries after the one that says what it does, each
/// without the count of windows it carries.
fn destinations(dropdown: &gtk4::DropDown) -> Vec<String> {
    entries(dropdown)
        .into_iter()
        .skip(1)
        .map(|entry| entry.split(" · ").next().unwrap_or_default().to_owned())
        .collect()
}

/// The pop-up of the selection bar, named for accessibility by its own label.
fn selection_move(root: &gtk4::Widget) -> gtk4::DropDown {
    let label = Localizer::with_locale("en").text("ui-areas-move-selected-to");
    find_by(root, |dropdown: &gtk4::DropDown| {
        support::accessible_label_is(dropdown, &label)
    })
    .expect("the selection bar offers its move")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn moving_to_monitors_the_cards_show_their_size_and_the_move_skips_the_shown_one() {
    gtk4::test_synced(|| {
        let mut model = monitor_moves(model(&[(1, "DP-1"), (2, "HDMI-1")]));
        model.monitor_sizes.insert(1, (1920, 1080));
        let window = present("monitor-cards", model);
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(
            card_texts(root, 0)
                .iter()
                .any(|text| text.starts_with("1920 × 1080")),
            "{:?}",
            card_texts(root, 0)
        );
        assert!(
            !card_texts(root, 1).iter().any(|text| text.contains('×')),
            "a monitor of unknown size shows none"
        );
        let mut all = Vec::new();
        texts_under(root, &mut all);
        assert!(
            all.contains(&Localizer::with_locale("en").text("ui-header-desc-session-monitors")),
            "the header speaks of monitors"
        );
        assert!(all.contains(&"Windows in DP-1".to_owned()), "{all:?}");

        row_select(root, "1").set_active(true);
        assert_eq!(
            destinations(&selection_move(root)),
            ["HDMI-1"],
            "the shown monitor is not a destination"
        );
        let board = support::named::<gtk4::Widget>(root, "session.board");
        press_card(&cards(&board).swap_remove(1));
        assert_eq!(destinations(&selection_move(root)), ["DP-1"]);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn with_one_monitor_there_is_nothing_to_choose() {
    gtk4::test_synced(|| {
        let window = present("one", model(&[(1, "DP-1")]));
        let root = window.upcast_ref::<gtk4::Widget>();

        assert!(
            tab(root, "DP-1").is_none(),
            "a lone monitor offers no selector"
        );
        assert!(row_select(root, "1").is_visible());
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn create_rule_hands_the_editor_the_application_and_the_title() {
    gtk4::test_synced(|| {
        let window = present("rule-title", model(&[(1, "DP-1"), (2, "HDMI-1")]));
        let root = window.upcast_ref::<gtk4::Widget>();
        row_control::<gtk4::Button>(root, "1").emit_clicked();

        let editor = support::find_named_or_in_dialogs(root, "rules.editor")
            .filter(|sheet| sheet.is_mapped())
            .expect("the Rules editor opens as a dialog over the window");
        let editor = &editor;
        assert_eq!(
            support::named::<gtk4::Entry>(editor, "rules.editor.app").text(),
            "Firefox"
        );
        assert_eq!(
            support::named::<gtk4::Entry>(editor, "rules.editor.title").text(),
            "Docs"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn create_rule_on_an_untitled_window_leaves_the_title_empty() {
    gtk4::test_synced(|| {
        let window = present("rule-untitled", model(&[(1, "DP-1"), (2, "HDMI-1")]));
        let root = window.upcast_ref::<gtk4::Widget>();
        tab(root, "HDMI-1").expect("a tab").emit_clicked();
        row_control::<gtk4::Button>(root, "4").emit_clicked();

        let editor = support::find_named_or_in_dialogs(root, "rules.editor")
            .filter(|sheet| sheet.is_mapped())
            .expect("the Rules editor opens as a dialog over the window");
        let editor = &editor;
        assert_eq!(
            support::named::<gtk4::Entry>(editor, "rules.editor.app").text(),
            "Notes"
        );
        assert!(
            support::find_present(editor, "rules.editor.title").is_none(),
            "a rule that matches an application carries no title, so the title of an untitled window stays empty"
        );
        window.close();
    });
}

/// "When moving" holds the follow-to-area switch while areas move windows, and is not drawn
/// while windows move to monitors only.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_when_moving_group_is_drawn_only_while_areas_move_windows() {
    gtk4::test_synced(|| {
        let says_when_moving = |root: &gtk4::Widget| {
            let mut texts = Vec::new();
            texts_under(root, &mut texts);
            texts.iter().any(|text| text == "When moving")
        };
        let window = present("follow-area-moves", model(&[(1, "DP-1"), (2, "HDMI-1")]));
        let root = window.upcast_ref::<gtk4::Widget>();
        support::named::<gtk4::Switch>(root, "workspaces.follow-thrown");
        assert!(says_when_moving(root));
        window.close();

        let window = present(
            "follow-monitor-moves",
            monitor_moves(model(&[(1, "DP-1"), (2, "HDMI-1")])),
        );
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(
            find_named(root, "workspaces.follow-thrown").is_none(),
            "windows move to monitors only: there is no area to follow"
        );
        assert!(find_named(root, "session.follow-monitor").is_none());
        assert!(!says_when_moving(root));
        window.close();
    });
}

/// The single monitor selector carries the scope strip the core declares, and the list heading
/// names the monitor beside the area: `Janelas em <Área> · <Monitor>`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_monitor_selector_names_the_scope_and_the_list_heading() {
    gtk4::test_synced(|| {
        let mut model = model(&[(1, "DP-1"), (2, "HDMI-1")]);
        model.workspace_layout_rows[0].name = "Main".to_owned();
        model.monitor_sizes = [(1, (2560, 1440)), (2, (1920, 1080))].into();
        let window = present("scope-strip", model);
        let root = window.upcast_ref::<gtk4::Widget>();

        assert!(
            find_by(root, |widget: &gtk4::Widget| support::accessible_label_is(
                widget,
                "Workspaces on DP-1 · 2560 × 1440"
            ))
            .is_some(),
            "the scope strip names the active monitor and its resolution"
        );
        let mut texts = Vec::new();
        support::texts_under(root, &mut texts);
        assert!(
            texts.iter().any(|text| text == "Windows in Main · DP-1"),
            "the list heading carries the monitor: {texts:?}"
        );
        window.close();
    });
}

/// The mark of the card the user is on and a name longer than its line move nothing: the names
/// and the selectors of both cards start at one height, and the long name ends in an ellipsis.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cards_of_a_portrait_and_a_landscape_monitor_line_up() {
    const LONG: &str = "A portrait monitor with a name longer than the line of its card";
    gtk4::test_synced(|| {
        let mut model = monitor_moves(model(&[(1, "Left"), (2, LONG)]));
        model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
        model.focused_output = Some(1);
        let window = present("line-up", model);
        let root = window.upcast_ref::<gtk4::Widget>();
        let cards = cards(&support::named::<gtk4::Widget>(root, "session.board"));
        let top = |widget: &gtk4::Widget| {
            widget
                .compute_bounds(root)
                .expect("the part is laid out")
                .y()
        };
        let [left, long] = [(0, "Left"), (1, LONG)].map(|(card, name)| {
            let label = find_by(&cards[card], |label: &gtk4::Label| label.text() == name)
                .unwrap_or_else(|| panic!("the name of card {card}"));
            let selector = find_by(&cards[card], |_: &gtk4::DropDown| true).expect("a selector");
            (label, top(selector.upcast_ref()))
        });
        assert!(
            (left.1 - long.1).abs() < 0.5,
            "the selectors start at one height: {} and {}",
            left.1,
            long.1
        );
        assert!(
            (top(left.0.upcast_ref()) - top(long.0.upcast_ref())).abs() < 0.5,
            "the names start at one height"
        );
        assert!(
            long.0.layout().is_ellipsized() && long.0.layout().line_count() == 1,
            "the long name ends in an ellipsis on its line"
        );
        window.close();
    });
}
