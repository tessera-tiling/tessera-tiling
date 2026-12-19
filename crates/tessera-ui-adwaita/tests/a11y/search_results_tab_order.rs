// SPDX-License-Identifier: GPL-3.0-or-later
//! Proves the keyboard path from the search entry to the results it produces
//! (WCAG 2.1.1, 4.1.3):
//!
//! Typing fills the results that sit right after the search entry in the
//! search bar above the sidebar. Tab from the entry therefore reaches the first
//! result on its own, so the results are reachable with the same key a reader
//! uses everywhere else, and the reader is told how many results the query
//! produced.
//!
//! The widgets need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y_search_results_tab_order`.

use crate::support;

use crate::support::{en, en_localizer, navigation_search, press_keys, settle_for, wait_until};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

fn settle() {
    settle_for(25, Duration::from_millis(10));
}

/// The open preferences window, drawn with the desktop GTK look in English.
fn preferences_window(id: &str) -> (gtk4::Application, gtk4::ApplicationWindow) {
    preferences_window_with_look(id, &PlainLook)
}

/// The open preferences window, drawn with the supplied look in English.
fn preferences_window_with_look(
    id: &str,
    look: &dyn tessera_ui_gtk_toolkit::preferences::GtkLook,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!("app.tesseratiling.test.a11y_search_results.{id}"));

    let model =
        PreferencesModel::from_config(tessera_settings::Settings::default(), &en_localizer());
    let window = present_preferences(&app, look, &model, Rc::new(|_| {}));
    window.present();
    settle();

    (app, window)
}

/// The list of results the sidebar shows below the search field while a query
/// is active.
fn nav_list(root: &gtk4::Widget) -> gtk4::ListBox {
    support::search_results_list(root).expect("the preferences window has a search results list")
}

/// The list of sections, which stays visible while a query is active.
fn sections_list(root: &gtk4::Widget) -> gtk4::ListBox {
    support::sections_list(root).expect("the preferences window has a navigation sidebar list")
}

/// The focus stops of the current list contents, sections or results alike: a
/// section row is its own stop; a result row is not focusable and holds its
/// button.
fn list_buttons(list: &gtk4::ListBox) -> Vec<gtk4::Widget> {
    let mut stops = Vec::new();
    let mut child = list.first_child();
    while let Some(widget) = child {
        if let Some(row) = widget.downcast_ref::<gtk4::ListBoxRow>() {
            if row.is_focusable() {
                stops.push(widget.clone());
            } else if let Some(button) = row.child().filter(|inner| inner.is::<gtk4::Button>()) {
                stops.push(button);
            }
        }
        child = widget.next_sibling();
    }
    stops
}

/// Whether the window's focus sits in the search entry: a `SearchEntry`
/// delegates focus to its inner text widget, so the entry itself is never
/// `is_focus`.
fn focus_in(window: &gtk4::ApplicationWindow, search: &gtk4::SearchEntry) -> bool {
    RootExt::focus(window).is_some_and(|w| w == *search || w.is_ancestor(search))
}

/// Whether the window's focus sits in `container` or is it.
fn focus_within(window: &gtk4::ApplicationWindow, container: &impl IsA<gtk4::Widget>) -> bool {
    let container = container.upcast_ref::<gtk4::Widget>();
    RootExt::focus(window).is_some_and(|w| w == *container || w.is_ancestor(container))
}

/// Tab from the search entry lands on the first result the query produced: the
/// results follow the entry inside the search bar, so the focus order needs no
/// redirect, in either look.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_from_the_search_entry_reaches_the_first_result() {
    if !crate::support::test_env::require_profile(
        "tab_from_the_search_entry_reaches_the_first_result",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (name, look) in support::looks() {
            let (_app, window) =
                preferences_window_with_look(&format!("tab_order_{name}"), look.as_ref());
            let root = window.upcast_ref::<gtk4::Widget>();
            let search = navigation_search(root, &en("ui-nav-search-placeholder"));
            let list = nav_list(root);

            search.set_text("padding");
            settle();
            let results = list_buttons(&list);
            assert!(
                !results.is_empty(),
                "{name}: the query must produce at least one result to tab to"
            );
            let first = &results[0];

            search.grab_focus();
            assert!(
                wait_until(|| focus_in(&window, &search)),
                "{name}: the entry takes focus"
            );

            press_keys(&window, &["Tab"]);
            assert!(
                wait_until(|| first.is_focus()),
                "{name}: Tab from the search entry must land on the first result"
            );
            window.destroy();
        }
    });
}

/// With an empty query nothing is redirected and the results list is hidden:
/// Tab from the entry lands on the one stop of the section list, its open row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_from_the_search_entry_with_empty_query_lands_on_the_open_section() {
    if !crate::support::test_env::require_profile(
        "tab_from_the_search_entry_with_empty_query_lands_on_the_open_section",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (name, look) in support::looks() {
            let (_app, window) =
                preferences_window_with_look(&format!("empty_query_tab_{name}"), look.as_ref());
            let root = window.upcast_ref::<gtk4::Widget>();
            let search = navigation_search(root, &en("ui-nav-search-placeholder"));
            let sections = sections_list(root);
            let open_row: gtk4::Widget =
                sections.selected_row().expect("a section is open").upcast();

            search.grab_focus();
            assert!(
                wait_until(|| focus_in(&window, &search)),
                "{name}: the entry takes focus"
            );
            press_keys(&window, &["Tab"]);
            assert!(
                wait_until(|| open_row.is_focus()),
                "{name}: Tab from an empty search must land on the open section, landed on {:?}",
                RootExt::focus(&window).map(|w| (w.type_(), w.widget_name()))
            );
            window.destroy();
        }
    });
}

/// Forward Tab from the last result goes on to the section list, and Shift+Tab
/// from the section list returns to that result: one order, in both looks
/// (WCAG 2.4.3).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_walks_from_the_last_result_to_the_sections_and_back() {
    if !crate::support::test_env::require_profile(
        "tab_walks_from_the_last_result_to_the_sections_and_back",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (name, look) in support::looks() {
            let (_app, window) =
                preferences_window_with_look(&format!("last_result_{name}"), look.as_ref());
            let root = window.upcast_ref::<gtk4::Widget>();
            let search = navigation_search(root, &en("ui-nav-search-placeholder"));
            let results_list = nav_list(root);
            let sections = sections_list(root);
            let open_row: gtk4::Widget =
                sections.selected_row().expect("a section is open").upcast();

            search.set_text("windows");
            settle();
            let last = list_buttons(&results_list)
                .pop()
                .expect("the query has results");
            last.grab_focus();
            assert!(
                wait_until(|| last.is_focus()),
                "{name}: the last result takes focus"
            );

            press_keys(&window, &["Tab"]);
            assert!(
                wait_until(|| focus_within(&window, &sections)),
                "{name}: Tab from the last result must reach the section list, landed on {:?}",
                RootExt::focus(&window).map(|w| (w.type_(), w.widget_name()))
            );

            press_keys(&window, &["shift+Tab"]);
            assert!(
                wait_until(|| last.is_focus()),
                "{name}: Shift+Tab from the section list must return to the last result"
            );
            assert!(open_row.parent().is_some());
            window.destroy();
        }
    });
}

/// Up/Down arrow keys step through search results instead of dropping out to GTK default navigation.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn arrows_step_through_search_results() {
    crate::support::synced(|| {
        let (_app, window) = preferences_window("arrows_results");
        let root = window.upcast_ref::<gtk4::Widget>();
        let search = navigation_search(root, &en("ui-nav-search-placeholder"));
        let list = nav_list(root);

        search.set_text("windows");
        settle();
        let results = list_buttons(&list);
        assert!(
            results.len() >= 2,
            "query must produce at least 2 results to test arrows"
        );
        let first = &results[0];
        let second = &results[1];

        first.grab_focus();
        assert!(wait_until(|| first.is_focus()), "first result takes focus");

        press_keys(&window, &["Down"]);
        assert!(
            wait_until(|| second.is_focus()),
            "Down arrow must step from first result to second result"
        );

        press_keys(&window, &["Up"]);
        assert!(
            wait_until(|| first.is_focus()),
            "Up arrow must step back from second result to first result"
        );

        window.destroy();
    });
}

/// The reader is told how many results the query produced, through a live
/// region that exposes the localized count and the Status role.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_entry_exposes_the_result_count() {
    crate::support::synced(|| {
        let (_app, window) = preferences_window("result_count");
        let root = window.upcast_ref::<gtk4::Widget>();
        let search = navigation_search(root, &en("ui-nav-search-placeholder"));
        let list = nav_list(root);

        let mut status = None;
        // Scoped to the search bar that holds the results: other pages carry their own Status labels.
        let bar = list
            .ancestor(gtk4::Box::static_type())
            .expect("the results sit in the search bar");
        support::walk(&bar, &mut |widget| {
            if widget.is::<gtk4::Label>()
                && widget.accessible_role() == gtk4::AccessibleRole::Status
            {
                status = Some(widget.clone());
            }
        });
        let status = status.expect("the navigation exposes a live status region");

        search.set_text("windows");
        settle();
        let count = list_buttons(&list).len();
        assert!(count > 0, "query must yield at least one result");
        let with_one = status
            .downcast_ref::<gtk4::Label>()
            .expect("the status region is a label")
            .text()
            .to_string();

        let expected =
            tessera_ui::preferences::navigation::navigation_result_count(&en_localizer(), count);
        assert_eq!(
            with_one, expected,
            "the status region must show the exact localized result count"
        );

        // Check single result rendering for plural singular form:
        search.set_text("top screen padding");
        settle();
        let count_single = list_buttons(&list).len();
        assert_eq!(
            count_single, 1,
            "'top screen padding' should match exactly 1 result"
        );
        let status_single = status
            .downcast_ref::<gtk4::Label>()
            .expect("the status region is a label")
            .text()
            .to_string();
        assert_eq!(
            status_single,
            tessera_ui::preferences::navigation::navigation_result_count(
                &en_localizer(),
                count_single,
            ),
            "single match must produce the localized singular form"
        );

        search.set_text("");
        settle();
        let cleared = status
            .downcast_ref::<gtk4::Label>()
            .expect("the status region is a label")
            .text()
            .to_string();
        assert_eq!(
            cleared, "",
            "clearing the query must clear the status region text"
        );

        window.destroy();
    });
}

/// The search entry declares that it controls the navigation list its query
/// narrows, so a reader can reach the results from the entry (WCAG 1.3.1).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_entry_controls_the_navigation_list() {
    crate::support::synced(|| {
        let (_app, window) = preferences_window("controls");
        let root = window.upcast_ref::<gtk4::Widget>();
        let search = navigation_search(root, &en("ui-nav-search-placeholder"));

        assert!(
            gtk4::test_accessible_has_relation(&search, gtk4::AccessibleRelation::Controls),
            "the search entry must declare the list it controls"
        );
        window.destroy();
    });
}
