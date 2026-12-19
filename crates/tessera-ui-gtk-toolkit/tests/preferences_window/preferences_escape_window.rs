// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use support::{find_named_as, settle, wait_until};
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

/// A window on `section` over the default model whose changes are all taken.
fn window_on(id: &str, section: &str) -> gtk4::ApplicationWindow {
    gtk4::init().expect("GTK display is available");
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let app = support::application(format!("app.tesseratiling.test.escape_window.{id}"));
    let services = PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
    let window = present_preferences_with_services(&app, &PlainLook, &services);
    window.present();
    support::section_stack(window.upcast_ref()).set_visible_child_name(section);
    settle();
    assert!(wait_until(|| window.is_active()), "the window is active");
    window
}

fn press_escape(target: &impl IsA<gtk4::Widget>) -> usize {
    let handled = support::press_key(
        target,
        gtk4::gdk::Key::Escape,
        gtk4::gdk::ModifierType::empty(),
    );
    settle();
    handled
}

/// The reader types text that is no number in the box `name`, then moves the focus to the first
/// row of the sidebar. Returns the box and the value it showed before.
fn draft_then_sidebar<T: IsA<gtk4::Widget> + IsA<gtk4::Editable>>(
    window: &gtk4::ApplicationWindow,
    name: &str,
) -> (T, String) {
    let field = find_named_as::<T>(window.upcast_ref(), name)
        .unwrap_or_else(|| panic!("the page has a box named {name} of the expected kind"));
    support::open_fold_of(&field);
    let stored = field.text().to_string();
    field.grab_focus();
    field.set_text("12a");
    settle();
    assert_eq!(field.text(), "12a", "the box shows what the reader typed");

    let sidebar = support::sidebar(window.upcast_ref());
    let row = support::sidebar_rows(&sidebar)
        .into_iter()
        .next()
        .expect("the sidebar has a row");
    row.grab_focus();
    settle();
    assert!(
        support::focus_is_inside(window, &row),
        "the focus is on the sidebar"
    );
    (field, stored)
}

fn assert_window_stays_then_closes(
    window: &gtk4::ApplicationWindow,
    field: &impl IsA<gtk4::Editable>,
    stored: &str,
) {
    press_escape(window);
    assert_eq!(field.text(), stored, "Escape shows the stored value again");
    assert!(
        window.is_visible(),
        "the Escape that dropped a draft keeps the window"
    );
    press_escape(window);
    assert!(
        !window.is_visible(),
        "an Escape with nothing to drop closes the window"
    );
}

/// A box that holds text the core refuses keeps it as the draft after the focus leaves it (a
/// spin button would round it to a number on focus-out, leaving no draft).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_on_the_sidebar_drops_a_layouts_draft_and_the_next_one_closes() {
    gtk4::test_synced(|| {
        let window = window_on("layouts", "layouts");
        let (field, stored) =
            draft_then_sidebar::<gtk4::SpinButton>(&window, "layouts.resize-interval");
        assert_window_stays_then_closes(&window, &field, &stored);
        window.destroy();
    });
}

/// A page with no state to drop never keeps the window open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_on_the_sidebar_closes_the_window_on_a_page_with_no_draft() {
    gtk4::test_synced(|| {
        let window = window_on("plain", "layouts");
        let sidebar = support::sidebar(window.upcast_ref());
        support::sidebar_rows(&sidebar)[0].grab_focus();
        settle();
        press_escape(&window);
        assert!(!window.is_visible(), "nothing to drop: the window closes");
        window.destroy();
    });
}

/// The window's own Escape, handed to the window whatever holds the focus, asks the Rules page
/// too: the spin button keeps its draft only while it has the focus, so the key goes to the
/// window's controllers directly.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_escape_drops_a_rules_draft_and_the_next_one_closes() {
    gtk4::test_synced(|| {
        let window = window_on("rules", "rules");
        let field =
            find_named_as::<gtk4::SpinButton>(window.upcast_ref(), "rules.small-window-threshold")
                .expect("the rules page has its limit box");
        support::open_fold_of(&field);
        let stored = field.text().to_string();
        field.grab_focus();
        field.set_text("9x");
        settle();

        assert_eq!(press_escape(&window), 1, "the window takes the Escape");
        assert_eq!(
            field.text(),
            stored,
            "the page shows the stored limit again"
        );
        assert!(window.is_visible(), "the draft went; the window stays");
        press_escape(&window);
        assert!(!window.is_visible(), "with no draft the window closes");
        window.destroy();
    });
}

/// A Settings page holds nothing to drop on the sidebar either: its answer is `Pass`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_on_the_sidebar_closes_the_window_on_a_settings_page() {
    gtk4::test_synced(|| {
        let window = window_on("settings", "spacing");
        let sidebar = support::sidebar(window.upcast_ref());
        support::sidebar_rows(&sidebar)[0].grab_focus();
        settle();
        press_escape(&window);
        assert!(!window.is_visible(), "nothing to drop: the window closes");
        window.destroy();
    });
}
