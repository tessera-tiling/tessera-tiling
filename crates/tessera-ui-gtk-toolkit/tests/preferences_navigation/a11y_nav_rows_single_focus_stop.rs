// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;
use support::{press_keys, wait_until};

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui_gtk_toolkit::preferences::NavigationShell;

fn shell() -> (
    gtk4::Window,
    NavigationShell,
    Rc<std::cell::Cell<SectionId>>,
) {
    gtk4::init().expect("GTK display is available");
    let localizer = Rc::new(Localizer::with_locale("en"));
    let index = build_search_index(&localizer);
    let opened = Rc::new(std::cell::Cell::new(SectionId::all()[0]));
    let on_section = {
        let opened = Rc::clone(&opened);
        move |s| opened.set(s)
    };
    let shell = NavigationShell::build(localizer, index, SectionId::all()[0], on_section, |_| {});

    // The window composes the search bar above the list, the way the chrome does.
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    column.append(&shell.search_bar);
    column.append(&shell.root);
    let window = gtk4::Window::builder()
        .title("a11y nav rows")
        .child(&column)
        .build();
    window.present();
    assert!(wait_until(|| window.is_visible()));
    support::settle_layout();

    (window, shell, opened)
}

/// Puts `widget` right after the navigation, in the column that holds the search bar above it.
fn place_after_the_navigation(shell: &NavigationShell, widget: &gtk4::Button) {
    let column = shell
        .root
        .parent()
        .and_downcast::<gtk4::Box>()
        .expect("the navigation sits in the test's column");
    column.append(widget);
}

fn row(shell: &NavigationShell, index: usize) -> gtk4::ListBoxRow {
    shell
        .list
        .row_at_index(index as i32)
        .unwrap_or_else(|| panic!("row {index} exists"))
}

/// Whether `root` or any widget below it is a `Button`.
fn holds_button(root: &gtk4::Widget) -> bool {
    root.is::<gtk4::Button>()
        || std::iter::successors(root.first_child(), |w| w.next_sibling()).any(|w| holds_button(&w))
}

/// A row is the stop, the activation target and the accessible object: it is
/// focusable and activatable and holds no button.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_row_is_focusable_activatable_and_holds_no_button() {
    gtk4::test_synced(|| {
        let (window, shell, _opened) = shell();
        for (index, section) in SectionId::all().iter().enumerate() {
            let row = row(&shell, index);
            assert!(row.is_focusable(), "row {index} must be the focus stop");
            assert!(row.is_activatable(), "row {index} must activate on Enter");
            assert!(
                !holds_button(row.upcast_ref()),
                "row {index} must not hold a second stop"
            );
            assert_eq!(row.widget_name().as_str(), section.id());
        }
        window.destroy();
    });
}

/// Tab enters the list on one row and the next Tab leaves it: the second row is
/// reached with the arrows, never with Tab.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_enters_the_list_in_one_stop_and_leaves_it() {
    gtk4::test_synced(|| {
        let (window, shell, _opened) = shell();
        let beyond = gtk4::Button::with_label("beyond the navigation");
        place_after_the_navigation(&shell, &beyond);
        shell.search.grab_focus();
        let search: gtk4::Widget = shell.search.clone().upcast();
        assert!(wait_until(|| {
            gtk4::prelude::RootExt::focus(&window)
                .is_some_and(|focus| focus == search || focus.is_ancestor(&search))
        }));

        // Tab from the search entry reaches the list on a single row.
        press_keys(&window, &["Tab"]);
        let list: gtk4::Widget = shell.list.clone().upcast();
        assert!(
            wait_until(|| {
                gtk4::prelude::RootExt::focus(&window)
                    .is_some_and(|focus| focus.is::<gtk4::ListBoxRow>() && focus.is_ancestor(&list))
            }),
            "Tab from the search must land on a row of the list, landed on {:?}",
            gtk4::prelude::RootExt::focus(&window).map(|w| (w.type_(), w.widget_name()))
        );

        // The next Tab does not step to the next row: it leaves the list.
        press_keys(&window, &["Tab"]);
        assert!(
            wait_until(|| beyond.is_focus()),
            "the second Tab must leave the list, focus is on {:?}",
            gtk4::prelude::RootExt::focus(&window).map(|w| (w.type_(), w.widget_name()))
        );

        window.destroy();
    });
}

/// A real `Down` key event moves the focus to the next section's row, and only
/// that: the selection and the opened section stay where they were.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn down_moves_focus_to_the_next_section_without_opening_it() {
    gtk4::test_synced(|| {
        let (window, shell, opened) = shell();
        let first = row(&shell, 0);
        let second = row(&shell, 1);
        first.grab_focus();
        assert!(wait_until(|| first.is_focus()));

        press_keys(&window, &["Down"]);
        assert!(wait_until(|| second.is_focus()));
        assert_eq!(
            opened.get(),
            SectionId::all()[0],
            "Down must not open the section it moves to"
        );
        assert_eq!(
            shell
                .list
                .selected_row()
                .map(|row| row.widget_name().to_string())
                .as_deref(),
            Some(SectionId::all()[0].id()),
            "Down must not select the row it moves to"
        );

        window.destroy();
    });
}

/// A real `Up` key event moves the focus back to the previous section's row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn up_moves_focus_back_to_the_previous_section() {
    gtk4::test_synced(|| {
        let (window, shell, _opened) = shell();
        let first = row(&shell, 0);
        let second = row(&shell, 1);
        second.grab_focus();
        assert!(wait_until(|| second.is_focus()));

        press_keys(&window, &["Up"]);
        assert!(wait_until(|| first.is_focus()));

        window.destroy();
    });
}

/// Real `Return` and `Space` key events on the focused row open its section and
/// select it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn return_and_space_open_the_focused_section() {
    for key in ["Return", "space"] {
        gtk4::test_synced(move || {
            let (window, shell, opened) = shell();
            let target = SectionId::all()[1];
            let second = row(&shell, 1);
            second.grab_focus();
            assert!(wait_until(|| second.is_focus()));

            press_keys(&window, &[key]);
            assert!(
                wait_until(|| opened.get() == target),
                "{key} must open the section of the focused row"
            );
            assert!(
                wait_until(|| {
                    shell
                        .list
                        .selected_row()
                        .is_some_and(|row| row.widget_name().as_str() == target.id())
                }),
                "{key} must select the row of the section it opens"
            );

            window.destroy();
        });
    }
}

/// A real `Tab` key event from the last section's row leaves the navigation
/// list for the next focusable widget after it in the window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_from_the_last_section_leaves_the_navigation() {
    gtk4::test_synced(|| {
        let (window, shell, _opened) = shell();
        let beyond = gtk4::Button::with_label("beyond the navigation");
        place_after_the_navigation(&shell, &beyond);

        let last = row(&shell, SectionId::all().len() - 1);
        last.grab_focus();
        assert!(wait_until(|| last.is_focus()));

        press_keys(&window, &["Tab"]);
        assert!(
            wait_until(|| beyond.is_focus()),
            "Tab from the last section row must leave the navigation list, focus is on {:?}",
            gtk4::prelude::RootExt::focus(&window).map(|w| (
                w.type_(),
                w.widget_name(),
                w.parent().map(|p| p.type_())
            ))
        );

        window.destroy();
    });
}
