// SPDX-License-Identifier: GPL-3.0-or-later
//! The keyboard-only way to move the selected windows and undo the move: Tab walks to the
//! rows' selects and the selection bar's "Move to…", the keys pick the destination, and the
//! Undo of the report takes the Space of the focused button. The refused window stays
//! selected; with "Move along" on the followed move keeps its row on the page. The focused
//! Undo toast is kept as a capture in both schemes.
//!
//! The page lives in a GTK window with a live keyboard: the `x11` live session runs
//! `cargo test -p tessera-ui-gtk --test preferences_areas -- --test-threads=1`.

use super::fixture::*;
use super::selection_bar::follows;
use crate::support;

/// Tabs until `target` holds the focus, as a reader gets there. The walk follows the
/// parent chain from the focused widget, so the match is exact-or-inside without
/// guessing `is_ancestor` direction.
fn tab_to(
    window: &gtk4::ApplicationWindow,
    keyboard: &support::KeyboardInput,
    target: &gtk4::Widget,
    what: &str,
) {
    for _ in 0..120 {
        let mut w = gtk4::prelude::RootExt::focus(window);
        while let Some(cur) = w {
            if cur == *target {
                return;
            }
            w = cur.parent();
        }
        keyboard.press("Tab");
    }
    panic!("Tab must reach {what}");
}

/// The move and its undo with keys only. `build` turns "Move along" on or off and `dark`
/// flips the scheme before the page is built. `partial` adds a second window the backend
/// refuses. Core follows a move only when every selected window went (`areas_state::send`
/// needs `outcome.failed == 0`), so a refused window keeps the page put and `following`
/// asserts the moved row's presence exactly on a clean move.
fn keyboard_move_and_undo(
    id: &str,
    build: fn() -> PreferencesModel,
    partial: bool,
    following: bool,
    dark: bool,
) {
    let scheme = if dark { "dark" } else { "light" };
    gtk4::init().expect("GTK display");
    gtk4::Settings::default()
        .expect("GTK settings")
        .set_gtk_application_prefer_dark_theme(dark);
    let (window, changes) = present_with(id, build, windows(), if partial { &[2] } else { &[] });
    let root = window.upcast_ref::<gtk4::Widget>();
    let keyboard = support::KeyboardInput::new(&window);

    // Rows of the first workspace, selected row by row; `partial` adds the window
    // the backend refuses.
    tab_to(
        &window,
        &keyboard,
        row_select(root, "1").upcast_ref(),
        "the first row's select",
    );
    keyboard.press("space");
    support::settle();
    assert!(
        label_showing(root, "1 selected window").is_some(),
        "the first row is selected by Space"
    );
    if partial {
        tab_to(
            &window,
            &keyboard,
            row_select(root, "2").upcast_ref(),
            "the second row's select",
        );
        keyboard.press("space");
        support::settle();
        assert!(
            label_showing(root, "2 selected windows").is_some(),
            "the second row is selected by Space"
        );
    }

    // The destination comes from the selection bar's pop-up: Enter opens, Down picks
    // Workspace 2, Enter confirms. Each key gets its own input route, as the responsive
    // navigation test drives its section selector.
    let chooser = selection_move(root);
    let dest = entries(&chooser)
        .iter()
        .position(|e| e.starts_with("Workspace 2"))
        .expect("Workspace 2 is a destination");
    eprintln!(
        "probe: move entries {:?} selected {:?} dest {dest}",
        entries(&chooser),
        chooser.selected()
    );
    tab_to(
        &window,
        &keyboard,
        chooser.clone().upcast_ref(),
        "the selection bar's move",
    );
    support::press_keys(&window, &["Return"]);
    for _ in 0..dest {
        support::press_keys(&window, &["Down"]);
    }
    support::press_keys(&window, &["Return"]);
    support::settle();
    eprintln!("probe: selected after {:?}", chooser.selected());

    if partial {
        assert_eq!(
            moves(&changes),
            vec![(1, 1), (2, 1)],
            "both windows tried, keys only"
        );
        assert!(
            texts(root).contains(
                &"1 window moved to Workspace 2. 1 could not be moved and stays selected. Reason: no such window"
                    .to_owned()
            ),
            "{:?}",
            texts(root)
        );
    } else {
        assert_eq!(moves(&changes), vec![(1, 1)], "one window moved, keys only");
        assert!(
            texts(root).contains(&"Firefox moved to Workspace 2.".to_owned()),
            "{:?}",
            texts(root)
        );
    }
    assert_eq!(
        support::find_widget(root, &|w| w.widget_name() == "1").is_some(),
        following,
        "a followed move keeps the row; without following the window leaves the list"
    );
    if partial {
        assert!(
            row_select(root, "2").is_active(),
            "the refused window stays selected"
        );
    }

    // The report offers Undo; the reader Tabs to it and takes it with Space.
    let undo = button_labelled(root, "Undo");
    tab_to(&window, &keyboard, undo.upcast_ref(), "the report's Undo");
    if !partial {
        support::error_banner::capture_window(
            &window,
            &if following {
                format!("toast-undo-keyboard-follow-{scheme}")
            } else {
                format!("toast-undo-keyboard-{scheme}")
            },
        );
    }
    keyboard.press("space");
    support::settle();
    // The undo may name the refused window too; the moved one must go home.
    assert!(
        moves(&changes)[1..].contains(&(1, 0)),
        "the undo takes the moved window home: {:?}",
        moves(&changes)
    );
    if partial {
        assert!(
            support::find_widget(root, &|w| w.widget_name() == "1").is_some(),
            "undo puts the window back on the list"
        );
    }
    window.close();
    gtk4::Settings::default()
        .expect("GTK settings")
        .set_gtk_application_prefer_dark_theme(false);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_keyboard_moves_and_undoes_a_window_and_keeps_the_refused_one_selected() {
    for dark in [false, true] {
        let id = format!("keyboard-stay-{}", if dark { "dark" } else { "light" });
        gtk4::test_synced(move || keyboard_move_and_undo(&id, follows, true, false, dark));
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn with_move_along_the_keyboard_move_keeps_the_row_and_undoes() {
    for dark in [false, true] {
        let id = format!("keyboard-follow-{}", if dark { "dark" } else { "light" });
        gtk4::test_synced(move || keyboard_move_and_undo(&id, follows, false, true, dark));
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn without_move_along_the_keyboard_move_stays_and_undoes() {
    for dark in [false, true] {
        let id = format!("keyboard-off-{}", if dark { "dark" } else { "light" });
        gtk4::test_synced(move || keyboard_move_and_undo(&id, model, false, false, dark));
    }
}
