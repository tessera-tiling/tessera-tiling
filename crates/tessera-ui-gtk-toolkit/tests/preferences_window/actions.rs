// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget tests of the GTK application actions and the preferences window. They need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window actions::`.
//! The pure half (message ids, shortcuts, HUD text) lives in `tessera-ui/tests`.

use crate::support;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::{PreferencesModel, action_names};

/// An English model with a single named output.
fn english_model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.outputs = vec!["eDP-1".to_owned()];
    model
}

/// Building a `GtkApplication` and its window tree needs a running display
/// server, so this test only runs in a live X11/GTK session:
/// the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window actions::`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn application_registers_every_named_action() {
    gtk4::test_synced(|| {
        use gtk4::gio::prelude::*;
        use gtk4::prelude::*;

        gtk4::init().expect("GTK display is available");
        let model = english_model();
        let app = application_for_pages("Actions");

        for name in action_names(&model) {
            assert!(
                app.lookup_action(&name).is_some(),
                "action {name} is not registered"
            );
        }

        // The preferences window can be built from the same model.
        let preferences = tessera_ui_gtk_toolkit::present_preferences(
            &app,
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &model,
            std::rc::Rc::new(|_| {}),
        );
        assert!(!preferences.title().unwrap_or_default().is_empty());
        preferences.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_action_requests_a_fresh_snapshot_each_time() {
    gtk4::test_synced(|| {
        use gtk4::gio::prelude::*;
        use gtk4::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;

        gtk4::init().expect("GTK display is available");
        let model = english_model();
        let snapshots = Rc::new(Cell::new(0));
        let snapshot_counter = Rc::clone(&snapshots);
        let snapshot_model = model.clone();
        let app = application_with_snapshot("Snapshot", model, move || {
            snapshot_counter.set(snapshot_counter.get() + 1);
            snapshot_model.clone()
        });

        // Each page reads the session while it is built (choice rows take their options from
        // it, fb8e957f), so the count is not one per window: what matters is that every
        // `preferences` action that opens the window reads again instead of reusing the first
        // model. A window still on screen only comes forward (its drafts stay), so the reader
        // closes it first, which hides it.
        app.activate_action("preferences", None);
        let after_first = snapshots.get();
        assert!(after_first > 0, "the first window reads the session");
        app.active_window()
            .expect("the preferences window")
            .set_visible(false);
        app.activate_action("preferences", None);
        assert!(
            snapshots.get() > after_first,
            "the reopened window reads the session again"
        );
        for window in app.windows() {
            window.destroy();
        }
    });
}

/// A registered application whose preferences window is built from `model`, with a fresh
/// `snapshot` on every presentation.
fn application_with_snapshot(
    id: &str,
    model: PreferencesModel,
    snapshot: impl Fn() -> PreferencesModel + 'static,
) -> gtk4::Application {
    let app = support::application(format!("app.tesseratiling.Tessera.Test.{id}"));
    support::configure_with_snapshot(
        &app,
        std::rc::Rc::new(tessera_ui_gtk_toolkit::preferences::PlainLook),
        model,
        snapshot,
        |_| Ok(()),
    );
    app
}

/// An application whose preferences window is built from `english_model`.
fn application_for_pages(id: &str) -> gtk4::Application {
    let model = english_model();
    application_with_snapshot(id, model.clone(), move || model.clone())
}

/// The page the one preferences window of `app` shows.
fn shown_page(app: &gtk4::Application) -> String {
    let window = app.active_window().expect("the preferences window exists");
    support::find_stack_with(window.upcast_ref(), "about")
        .expect("the sections stack")
        .visible_child_name()
        .expect("a page is shown")
        .to_string()
}

/// The reader moves to `section` inside the open window.
fn navigate(app: &gtk4::Application, section: &str) {
    let window = app
        .active_window()
        .and_then(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
        .expect("the preferences window exists");
    let section = tessera_ui::SectionId::from_id(section).expect("a section id");
    assert!(tessera_ui_gtk_toolkit::preferences::show_section(
        &window, section
    ));
    support::settle();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_window_comes_forward_on_that_page() {
    gtk4::test_synced(|| {
        use gtk4::gio::prelude::*;

        let app = application_for_pages("PageForward");
        app.activate_action("preferences-page-about", None);
        support::settle();
        assert_eq!(shown_page(&app), "about");
        let window = app.active_window().expect("the window opened");

        app.activate_action("preferences-page-mouse", None);
        support::settle();

        assert_eq!(shown_page(&app), "mouse");
        assert_eq!(app.windows().len(), 1, "no second window");
        assert_eq!(
            app.active_window().as_ref(),
            Some(&window),
            "the same window comes forward"
        );
        assert!(window.is_visible());
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_reopens_the_last_preference_page() {
    gtk4::test_synced(|| {
        use gtk4::gio::prelude::*;

        let app = application_for_pages("LastPage");
        // First time: the page the window opens on.
        app.activate_action("preferences", None);
        support::settle();
        assert_eq!(shown_page(&app), tessera_ui::SectionId::Session.id());

        navigate(&app, "mouse");
        app.active_window().unwrap().set_visible(false);
        app.activate_action("preferences", None);
        support::settle();
        assert_eq!(shown_page(&app), "mouse", "reopens where the reader left");

        // About does not count as the last preference page.
        navigate(&app, "about");
        assert_eq!(shown_page(&app), "about");
        app.active_window().unwrap().set_visible(false);
        app.activate_action("preferences", None);
        support::settle();
        assert_eq!(shown_page(&app), "mouse");
        for window in app.windows() {
            window.destroy();
        }
    });
}
