// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget-level checks of the preferences navigation shell.
//!
//! Each check runs under `gtk4::test_synced`, which keeps GTK on one thread. They can use a
//! private Broadway display rather than a desktop: `broadwayd :5 --port=18080
//! --address=127.0.0.1`, then `GDK_BACKEND=broadway BROADWAY_DISPLAY=:5 cargo test -p
//! tessera-ui-gtk --test preferences_navigation_widgets`.
//!
//! The pure matching rules are covered headlessly in
//! `preferences_navigation.rs`; this file proves that the widgets are wired to
//! them: the section list switches the stack, the search narrows the list, and
//! a result opens the section it names.
#![cfg(target_os = "linux")]

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};

/// Finds the first widget of type `T` in the tree of `widget`.
fn find<T: IsA<gtk4::Widget>>(widget: &gtk4::Widget) -> Option<T> {
    support::find_typed(widget)
}

fn english_model() -> PreferencesModel {
    let localizer = Localizer::with_locale("en");
    let config = tessera_settings::Settings {
        screen_padding_top: 8,
        screen_padding_right: 8,
        screen_padding_bottom: 8,
        screen_padding_left: 8,
        ..tessera_settings::Settings::default()
    };
    let mut model = PreferencesModel::from_config(config, &localizer);
    model.selected_layout = LayoutId::Tall;
    model.custom_layouts = tessera_ui::extension::FeatureGate::Available;
    model
}

/// The sections the window lists for `english_model`, in table order: the sidebar shows only
/// the sections its model offers.
fn offered_sections() -> Vec<SectionId> {
    let preferences = english_model();
    SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(&preferences))
        .collect()
}

/// The navigation list of the window: the list that holds the section buttons.
fn navigation_list(window: &gtk4::ApplicationWindow) -> gtk4::ListBox {
    let root = window.child().expect("a child");
    find_navigation_sidebar_list(&root).expect("the window holds the navigation sidebar list")
}

fn find_navigation_sidebar_list(widget: &gtk4::Widget) -> Option<gtk4::ListBox> {
    if let Some(list) = widget.downcast_ref::<gtk4::ListBox>()
        && list.has_css_class("navigation-sidebar")
    {
        return Some(list.clone());
    }

    let mut child = widget.first_child();
    while let Some(candidate) = child {
        if let Some(found) = find_navigation_sidebar_list(&candidate) {
            return Some(found);
        }
        child = candidate.next_sibling();
    }

    None
}

/// The section rows of a navigation list, in order: each is the one focus stop
/// and the activation target of its section, with no button inside.
fn nav_rows(list: &gtk4::ListBox) -> Vec<gtk4::ListBoxRow> {
    let mut rows = Vec::new();
    let mut child = list.first_child();

    while let Some(widget) = child {
        if let Some(row) = widget
            .downcast_ref::<gtk4::ListBoxRow>()
            .filter(|row| row.is_activatable())
        {
            assert!(
                support::find_typed::<gtk4::Button>(row.upcast_ref()).is_none(),
                "a section row holds no button"
            );
            rows.push(row.clone());
        }
        child = widget.next_sibling();
    }

    rows
}

/// The title a section row shows.
fn row_title(row: &gtk4::ListBoxRow) -> String {
    support::find_typed::<gtk4::Label>(row.upcast_ref())
        .map(|label| label.text().to_string())
        .unwrap_or_default()
}

fn build_window(app: &gtk4::Application) -> gtk4::ApplicationWindow {
    let model = english_model();
    let window = tessera_ui_gtk_toolkit::present_preferences(
        app,
        &tessera_ui_gtk_toolkit::preferences::PlainLook,
        &model,
        Rc::new(|_| {}),
    );
    // The surface reports a width of 1 px until the window manager maps it, and the chrome reads
    // that as the narrow form (sidebar hidden, a drop-down holding a `GtkStack` in the tree).
    // The widget checks look at the wide form, so they wait for it.
    assert!(
        support::wait_until(|| {
            window.surface().is_some_and(|surface| {
                surface.width()
                    >= i32::try_from(WindowSpec::PREFERENCES.width())
                        .expect("window width fits i32")
            })
        }),
        "the window must reach the wide form"
    );
    window
}

fn check_sidebar_switches_the_stack(app: &gtk4::Application) {
    let window = build_window(app);
    let stack: gtk4::Stack = find(window.child().as_ref().expect("a child"))
        .expect("the preferences window holds a stack");
    let list = navigation_list(&window);
    let rows = nav_rows(&list);
    let sections = offered_sections();

    assert_eq!(
        rows.len(),
        sections.len(),
        "the sidebar must list every offered section"
    );

    for (row, section) in rows.iter().zip(sections.iter()) {
        let label = row_title(row);
        assert_eq!(
            label,
            section.title(&Localizer::with_locale("en")),
            "the row for {} carries the wrong label",
            section.id()
        );
        // The page carries the name its navigation entry shows.
        let page = stack.page(
            &stack
                .child_by_name(section.id())
                .expect("a page for every section"),
        );
        assert_eq!(
            page.title().as_deref(),
            Some(label.as_str()),
            "the page of {} is named otherwise than its navigation entry",
            section.id()
        );
    }

    // Every section row opens its own section, and the header above it
    // names the section as the navigation does.
    let root = window.child().expect("a child");
    for (row, section) in rows.iter().zip(sections.iter()) {
        row.emit_activate();
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some(section.id()),
            "the row for {} did not open its section",
            section.id()
        );
        // The activation leaves its own row selected: the reader sees where they
        // are.
        let selected = list
            .selected_row()
            .expect("the activated row is the selected one");
        assert_eq!(
            selected.widget_name().as_str(),
            section.id(),
            "the activation of {} did not select its row",
            section.id()
        );
        let name = section.title(&Localizer::with_locale("en"));
        let texts = label_texts(&root);
        assert!(
            texts.contains(&name),
            "the header of {} is not shown",
            section.id()
        );
        assert_eq!(
            name,
            row_title(row),
            "the header names {}, the navigation {:?}",
            section.id(),
            row_title(row)
        );
        assert!(
            !texts
                .iter()
                .any(|text| text == &format!("Preferences / {name}")),
            "the header of {} shows a breadcrumb",
            section.id()
        );
    }
}

/// The sidebar draws the core's navigation rows: one caption header per titled group, each
/// above the first section of its group, and a line header (a separator) above the untitled
/// last group (About); the window opens on Areas and windows.
fn check_sidebar_groups_follow_the_table(app: &gtk4::Application) {
    use tessera_ui_test_support::conformance::{RealizedNavRow, assert_navigation_rows_match};
    let localizer = Localizer::with_locale("en");
    let window = build_window(app);
    let list = navigation_list(&window);

    let sections = offered_sections();
    let mut realized = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        let row = list.row_at_index(index as i32).expect("a row per section");
        if let Some(header) = row.header() {
            if header.is::<gtk4::Separator>() {
                assert!(!header.is_focusable(), "the line takes no focus");
                // The line carries the core separator gaps: the row above keeps
                // Tight under its content, so the line's top margin is the core
                // gap above minus Tight, and the row below keeps gap_below.
                let rule =
                    tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Gnome)
                        .sidebar_separator;
                let tight = tessera_ui_tables::gtk::GnomeHig
                    .spacing(tessera_ui::toolkit::names::Spacing::Tight);
                assert_eq!(
                    header.margin_top(),
                    rule.gap_above.saturating_sub(tight) as i32,
                    "the line keeps the core gap above minus the row's own Tight",
                );
                assert_eq!(
                    header.margin_bottom(),
                    0,
                    "the line keeps no gap below itself",
                );
                if let Some(child) = row.child() {
                    assert_eq!(
                        child.margin_top(),
                        rule.gap_below as i32,
                        "the row below the line keeps the core gap below",
                    );
                }
                realized.push(RealizedNavRow::Separator);
            } else if let Some(label) = support::find_typed::<gtk4::Label>(&header) {
                realized.push(RealizedNavRow::Caption(label.text().to_string()));
            }
        }
        realized.push(RealizedNavRow::Item(*section));
    }
    assert_navigation_rows_match(&sections, &localizer, &realized);

    let selected = list.selected_row().expect("a section is selected on open");
    let areas = sections
        .iter()
        .position(|section| *section == SectionId::Session)
        .expect("the table lists Areas and windows");
    assert_eq!(
        selected.index(),
        areas as i32,
        "the window opens on Areas and windows"
    );
}

/// The text of every label in the tree of `widget`.
fn label_texts(widget: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
        texts.push(label.text().to_string());
    }
    let mut child = widget.first_child();
    while let Some(candidate) = child {
        texts.extend(label_texts(&candidate));
        child = candidate.next_sibling();
    }
    texts
}

fn check_search_narrows_the_list(app: &gtk4::Application) {
    let window = build_window(app);
    let stack: gtk4::Stack = find(window.child().as_ref().expect("a child"))
        .expect("the preferences window holds a stack");
    let search: gtk4::SearchEntry = find(window.child().as_ref().expect("a child"))
        .expect("the preferences window holds a search field");
    let list = navigation_list(&window);
    let found = support::search_results_list(window.child().as_ref().expect("a child"))
        .expect("the window holds the search results list");

    // An empty query shows every section.
    assert_eq!(nav_rows(&list).len(), offered_sections().len());

    // A query that matches fills the results list once the entry's search
    // delay has passed; the section list keeps every section.
    search.set_text("top screen padding");
    assert!(
        support::wait_until(|| !support::nav_buttons(&found).is_empty()),
        "the search must narrow the list down"
    );
    let results = support::nav_buttons(&found);
    assert!(
        !results.is_empty(),
        "the search must find the top screen padding control"
    );
    assert!(
        results.len() < SectionId::all().len(),
        "the search must narrow the list down"
    );

    // A result opens the section it names.
    let index = build_search_index(&Localizer::with_locale("en"));
    let hits = index.search("top screen padding");
    let expected = hits
        .first()
        .expect("the top screen padding control is searchable")
        .entry
        .section;

    results[0].emit_clicked();
    support::settle_layout();
    assert_eq!(
        stack.visible_child_name().as_deref(),
        Some(expected.id()),
        "a search result must open its section"
    );

    let anchor = &hits[0].entry.anchor;
    let target = support::find_named(window.child().as_ref().expect("a child"), anchor)
        .expect("the search result names a widget");
    let focused = gtk4::prelude::RootExt::focus(&window);
    assert!(
        target.has_focus()
            || focused.is_some_and(|widget| widget == target || widget.is_ancestor(&target)),
        "choosing a result must focus its control ({anchor})"
    );

    // Clearing the query brings the sections back.
    search.set_text("");
    assert_eq!(nav_rows(&list).len(), offered_sections().len());
}

fn check_empty_search_state(app: &gtk4::Application) {
    let window = build_window(app);
    let search: gtk4::SearchEntry = find(window.child().as_ref().expect("a child"))
        .expect("the preferences window holds a search field");
    let list = support::search_results_list(window.child().as_ref().expect("a child"))
        .expect("the window holds the search results list");

    search.set_text("zzzzz-not-a-preference");
    assert!(
        support::wait_until(|| support::nav_buttons(&list).is_empty()),
        "a query without a match must not list a result"
    );
}

fn check_every_section_builds(app: &gtk4::Application) {
    let window = build_window(app);
    let stack: gtk4::Stack = find(window.child().as_ref().expect("a child"))
        .expect("the preferences window holds a stack");

    for section in SectionId::all().iter().copied() {
        stack.set_visible_child_name(section.id());
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some(section.id()),
            "the stack has no page for {}",
            section.id()
        );
    }
}

fn check_every_search_anchor_names_a_control(app: &gtk4::Application) {
    let window = build_window(app);
    let root = window.upcast_ref::<gtk4::Widget>();
    let stack: gtk4::Stack = find(window.child().as_ref().expect("a child"))
        .expect("the preferences window holds a stack");
    // The window searches what the session offers (`SearchIndex::offered`, 544c6e64): every
    // entry of that index points at a widget of the window, so a result leads to its control.
    let index = build_search_index(&Localizer::with_locale("en")).offered(&english_model());

    let mut missing = Vec::new();

    for entry in index.entries() {
        // Only the page shown is realized: a result opens its section before it reaches the control.
        stack.set_visible_child_name(entry.section.id());
        if !support::wait_until(|| support::find_named(root, &entry.anchor).is_some()) {
            missing.push(entry.anchor.clone());
        }
    }

    assert!(missing.is_empty(), "anchors without a control: {missing:?}");
}

fn check_narrow_window_stacks_the_navigation(app: &gtk4::Application) {
    let window = build_window(app);
    let body = support::find_typed::<gtk4::Box>(window.child().as_ref().expect("a child"))
        .expect("the window holds a body box");

    // The window starts wide, so the navigation sits beside the sections.
    assert_eq!(
        body.orientation(),
        gtk4::Orientation::Horizontal,
        "a wide window must hold the navigation beside the sections"
    );

    // A narrow window stacks them, so no control is cut off.
    let width = i32::try_from(WindowSpec::PREFERENCES.compact_width()).expect("width fits i32");
    tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
    window.present();
    support::settle_layout();

    assert_eq!(
        body.orientation(),
        gtk4::Orientation::Vertical,
        "a narrow window must stack the navigation above the sections"
    );
}

fn check_workspace_controls_save_and_recover(app: &gtk4::Application) {
    use std::cell::{Cell, RefCell};
    use tessera_ui::preferences::{PreferencesChange, WorkspaceLayoutRow};
    let mut model = english_model();
    // The preference defaults to on; this flow starts from off, the state in which the
    // "where to use" table has one row for every area and the toggle adds a row per area
    // (`the_table_has_a_row_per_area_only_while_the_switch_is_on`, 678b2c74).
    model.per_workspace_layouts = false;
    model.workspace_layout_rows = vec![
        WorkspaceLayoutRow {
            workspace: 0,
            name: "Web".into(),
            layout: LayoutId::Tall,
        },
        WorkspaceLayoutRow {
            workspace: 1,
            name: "Code".into(),
            layout: LayoutId::Wide,
        },
    ];
    // The page is the core's tree: it shows the model the session confirms, so the snapshot
    // the window reads follows the changes the session took.
    let model = Rc::new(RefCell::new(model));
    let reject = Rc::new(Cell::new(true));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let before = app.windows();
    crate::support::configure_with_snapshot(
        app,
        std::rc::Rc::new(tessera_ui_gtk_toolkit::preferences::PlainLook),
        model.borrow().clone(),
        {
            let model = model.clone();
            move || model.borrow().clone()
        },
        {
            let reject = reject.clone();
            let changes = changes.clone();
            let model = model.clone();
            move |change| {
                if reject.get() {
                    Err(tessera_ui::ChangeFailure::Rejected(
                        "simulated save failure".into(),
                    ))
                } else {
                    // The session took the change: its model is what the window reads next.
                    match &change {
                        PreferencesChange::SetPerWorkspaceLayouts(on) => {
                            model.borrow_mut().per_workspace_layouts = *on;
                        }
                        PreferencesChange::SetWorkspaceLayout { workspace, layout } => {
                            let mut model = model.borrow_mut();
                            if let Some(row) = model
                                .workspace_layout_rows
                                .iter_mut()
                                .find(|row| row.workspace == *workspace)
                            {
                                row.layout = *layout;
                            }
                        }
                        _ => {}
                    }
                    changes.borrow_mut().push(change);
                    Ok(())
                }
            }
        },
    );
    app.activate_action("preferences", None);
    let window = app
        .windows()
        .into_iter()
        .find(|window| !before.contains(window))
        .expect("preferences opened");
    // The window builds a page when it is shown: the reader opens Layouts first.
    tessera_ui_gtk_toolkit::preferences::show_section(
        window
            .downcast_ref::<gtk4::ApplicationWindow>()
            .expect("the preferences window is an application window"),
        SectionId::Layouts,
    );
    support::settle();
    let root = window.upcast_ref::<gtk4::Widget>();
    let enabled: gtk4::Switch = support::named(root, "layouts.workspace-layouts");
    // The choice of a workspace is the cell of the "where to use" table that holds it: the
    // tree names the cell after the row of the workspace.
    let per_area = || support::find_present(root, "layouts.workspace-layout-1");
    assert!(per_area().is_none(), "off: no per-area choice");
    enabled.set_active(true);
    assert!(!enabled.is_active(), "rejected toggle must revert");
    assert!(per_area().is_none(), "a refused toggle adds no row");
    reject.set(false);
    enabled.set_active(true);
    let layout: gtk4::DropDown = support::named(root, "layouts.workspace-layout-1");
    assert!(layout.is_sensitive(), "a row per area without reopening");
    let previous = layout.selected();
    // The cell of "where to use" offers the layouts of the cycle and the one it holds
    // (`cell_layouts`), not all of them: pick the next offered.
    let offered = layout.model().expect("the choice has options").n_items();
    assert!(offered > 1, "the cell offers a layout to change to");
    let target = (previous + 1) % offered;
    reject.set(true);
    // A drop-down reports its choice from an idle, so the answer comes on a later turn.
    layout.set_selected(target);
    support::wait_until(|| layout.selected() == previous);
    assert_eq!(layout.selected(), previous, "rejected layout must revert");
    reject.set(false);
    layout.set_selected(target);
    let saved = || {
        changes.borrow().iter().any(|change| {
            matches!(
                change,
                PreferencesChange::SetWorkspaceLayout { workspace: 1, .. }
            )
        })
    };
    support::wait_until(saved);
    assert!(saved(), "the chosen layout is saved for the area");
    window.destroy();
}

fn check_section_row_has_no_duplicate_gesture(app: &gtk4::Application) {
    let window = build_window(app);
    let list = navigation_list(&window);
    let mut child = list.first_child();
    let mut rows = Vec::new();
    while let Some(widget) = child {
        if let Some(row) = widget.downcast_ref::<gtk4::ListBoxRow>() {
            rows.push(row.clone());
        }
        child = widget.next_sibling();
    }
    assert_eq!(rows.len(), offered_sections().len());
    for (idx, row) in rows.iter().enumerate() {
        let controllers = row.observe_controllers();
        let mut gesture_clicks = 0;
        for i in 0..controllers.n_items() {
            if let Some(item) = controllers.item(i)
                && item.downcast_ref::<gtk4::GestureClick>().is_some()
            {
                gesture_clicks += 1;
            }
        }
        assert_eq!(
            gesture_clicks, 0,
            "row {idx} must not carry a duplicate GestureClick on the row itself"
        );
    }
    window.destroy();
}

fn check_mark_active_identifies_row_by_section_id_not_localized_title(_app: &gtk4::Application) {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let shell = tessera_ui_gtk_toolkit::preferences::NavigationShell::build(
        Rc::clone(&localizer),
        build_search_index(&localizer),
        SectionId::all()[0],
        |_| {},
        |_| {},
    );
    let rows = nav_rows(&shell.list);
    assert!(rows.len() >= 2);

    let first_row = rows[0].clone();
    let second_row = rows[1].clone();

    // Intentionally rename first row's label to match section 1's title.
    let target_section = SectionId::all()[1];
    let label: gtk4::Label = find(first_row.upcast_ref()).expect("row label");
    label.set_text(&target_section.title(&localizer));

    // Drive mark_active for section 1 (which has the same title as row 0 now).
    shell.mark_active(target_section);

    // The selected row MUST be the second row, matching by SectionId and not title.
    let selected = shell.list.selected_row();
    assert_eq!(
        selected.as_ref(),
        Some(&second_row),
        "mark_active must select the second row matching section id, despite first row having the same title"
    );
    assert_ne!(
        selected.as_ref(),
        Some(&first_row),
        "mark_active must NOT select the first row with the matching title"
    );
}

/// Focuses the navigation row at `index` of a fresh window and returns the window, the
/// section stack, the list and that row.
fn window_with_row_focused(
    app: &gtk4::Application,
    index: usize,
) -> (
    gtk4::ApplicationWindow,
    gtk4::Stack,
    gtk4::ListBox,
    gtk4::ListBoxRow,
) {
    let window = build_window(app);
    window.present();
    let stack: gtk4::Stack = find(window.child().as_ref().expect("a child"))
        .expect("the preferences window holds a stack");
    let list = navigation_list(&window);
    let row = list
        .row_at_index(i32::try_from(index).expect("a row index"))
        .expect("a section row at the index");
    assert!(
        support::wait_until(|| {
            row.grab_focus();
            gtk4::prelude::RootExt::focus(&window).as_ref() == Some(row.upcast_ref())
        }),
        "the row takes the keyboard focus"
    );
    (window, stack, list, row)
}

/// A row whose section the fresh window does not open: it opens on Session, the second row.
const CLOSED_ROW: usize = 2;

/// Enter on the focused row is the row's `activate`: the stack opens the section
/// and the row becomes the selected one.
fn check_enter_on_a_navigation_row_opens_the_section(app: &gtk4::Application) {
    let (window, stack, list, second) = window_with_row_focused(app, CLOSED_ROW);
    let section = offered_sections()[CLOSED_ROW];
    assert_ne!(
        stack.visible_child_name().as_deref(),
        Some(section.id()),
        "the section is not open before Enter"
    );

    support::press_keys(&window, &["Return"]);
    assert!(
        support::wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
        "Enter on the row of {} must open it",
        section.id()
    );
    assert_eq!(list.selected_row().as_ref(), Some(&second));
    window.destroy();
}

/// Space on the focused row opens the section as Enter does.
fn check_space_on_a_navigation_row_opens_the_section(app: &gtk4::Application) {
    let (window, stack, list, second) = window_with_row_focused(app, CLOSED_ROW);
    let section = offered_sections()[CLOSED_ROW];

    support::press_keys(&window, &["space"]);
    assert!(
        support::wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
        "Space on the row of {} must open it",
        section.id()
    );
    assert_eq!(list.selected_row().as_ref(), Some(&second));
    window.destroy();
}

/// The list is ONE tab stop: Tab from a row leaves the list instead of stepping to
/// the next row, and Down is what moves between rows.
fn check_arrows_move_between_rows_with_one_tab_stop(app: &gtk4::Application) {
    let (window, _stack, list, second) = window_with_row_focused(app, 1);
    let third = list.row_at_index(2).expect("a third section row");

    support::press_keys(&window, &["Tab"]);
    assert!(
        support::wait_until(|| {
            gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| !focus.is_ancestor(&list))
        }),
        "Tab from a row must leave the list, not step to the next row ({:?})",
        gtk4::prelude::RootExt::focus(&window).map(|focus| focus.widget_name())
    );
    assert!(
        !third.is_focus(),
        "Tab must not have stepped to the next row"
    );

    second.grab_focus();
    support::press_keys(&window, &["Down"]);
    assert!(
        support::wait_until(|| third.is_focus()),
        "Down moves the focus to the next row"
    );
    window.destroy();
}

/// Runs `check` on the GTK main thread against a fresh application: each check builds its own
/// window, so one application cannot serve two.
fn run(check: fn(&gtk4::Application)) {
    gtk4::test_synced(move || {
        check(&support::application(
            "app.tesseratiling.Tessera.PreferencesNavigationTest",
        ));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn workspace_controls_save_and_recover_from_persistence_errors() {
    run(check_workspace_controls_save_and_recover);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_lists_every_section_and_switches_the_stack() {
    run(check_sidebar_switches_the_stack);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_groups_follow_the_shared_table() {
    run(check_sidebar_groups_follow_the_table);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_narrows_the_list_and_a_result_opens_its_section() {
    run(check_search_narrows_the_list);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_query_without_a_match_shows_an_empty_state() {
    run(check_empty_search_state);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_section_of_the_window_builds_its_controls() {
    run(check_every_section_builds);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_narrow_window_stacks_the_navigation_above_the_sections() {
    run(check_narrow_window_stacks_the_navigation);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_search_anchor_names_a_control_of_the_window() {
    run(check_every_search_anchor_names_a_control);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_section_row_has_no_duplicate_gesture_click() {
    run(check_section_row_has_no_duplicate_gesture);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn mark_active_identifies_the_row_by_section_id_not_title() {
    run(check_mark_active_identifies_row_by_section_id_not_localized_title);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn enter_on_a_navigation_row_opens_the_section() {
    run(check_enter_on_a_navigation_row_opens_the_section);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn space_on_a_navigation_row_opens_the_section() {
    run(check_space_on_a_navigation_row_opens_the_section);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_arrows_move_between_rows_with_one_tab_stop() {
    run(check_arrows_move_between_rows_with_one_tab_stop);
}
