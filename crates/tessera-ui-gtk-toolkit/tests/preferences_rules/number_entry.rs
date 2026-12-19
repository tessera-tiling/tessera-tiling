// SPDX-License-Identifier: GPL-3.0-or-later
//! The number field of a real Layouts page: the edit reaches the core as it is made, and the
//! field shows the value the session confirmed. The field keeps no draft of its own: the value
//! the reader typed is the core's.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::{self, find_named_as, settle};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

/// The changes a preferences window reported, in order.
type Seen = Rc<RefCell<Vec<PreferencesChange>>>;

/// A window showing Layouts whose edits are all saved, recorded, and kept in the model the
/// window reads next: the page is the core's tree, so it shows the model the session confirms.
fn layouts_window(id: &str) -> (gtk4::Application, gtk4::ApplicationWindow, Seen) {
    let seen: Seen = Rc::default();
    let model = Rc::new(RefCell::new(PreferencesModel::new(
        &Localizer::with_locale("en"),
    )));
    let save = {
        let (seen, model) = (Rc::clone(&seen), Rc::clone(&model));
        move |change| {
            if let PreferencesChange::SetWindowMinimumWidth(width) = change {
                model.borrow_mut().general.window_minimum_width = width;
            }
            seen.borrow_mut().push(change);
            Ok(())
        }
    };
    let app = support::application(format!("app.tesseratiling.test.preferences_rules.{id}"));
    support::configure_with_snapshot(
        &app,
        Rc::new(PlainLook),
        model.borrow().clone(),
        {
            let model = Rc::clone(&model);
            move || model.borrow().clone()
        },
        save,
    );
    app.activate_action("preferences", None);
    let window = app
        .windows()
        .first()
        .cloned()
        .and_downcast::<gtk4::ApplicationWindow>()
        .expect("the preferences window");
    let root = window.upcast_ref::<gtk4::Widget>();
    support::section_stack(root).set_visible_child_name("layouts");
    settle();
    // The Layouts page starts its folds closed; the reader opens the one that holds the field.
    support::open_fold_of(&min_width_field(&window));
    (app, window, seen)
}

/// The field of the minimum width of a window: the number control of the page.
fn min_width_field(window: &gtk4::ApplicationWindow) -> gtk4::SpinButton {
    find_named_as(window.upcast_ref(), "layouts.min-width").expect("the minimum width field")
}

/// An edit reaches the core as it is made: the core decides what it means.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_edit_is_sent_as_it_is_made() {
    gtk4::test_synced(|| {
        let (_app, window, seen) = layouts_window("edit-is-sent");
        let field = min_width_field(&window);

        field.set_value(400.0);
        settle();

        assert_eq!(
            *seen.borrow(),
            [PreferencesChange::SetWindowMinimumWidth(400)],
            "the edit reaches the core as it is made"
        );
        window.destroy();
    });
}

/// The field shows the value the session confirmed.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_field_shows_the_value_the_session_confirmed() {
    gtk4::test_synced(|| {
        let (_app, window, _seen) = layouts_window("confirmed-value");
        let field = min_width_field(&window);

        field.set_value(400.0);
        settle();

        assert_eq!(
            field.value(),
            400.0,
            "the field shows the value the session confirmed"
        );
        window.destroy();
    });
}

/// The field keeps no draft: Escape closes the window, the value is the core's.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_closes_the_window_the_field_holds_no_draft() {
    gtk4::test_synced(|| {
        let (_app, window, seen) = layouts_window("escape-closes");
        let field = min_width_field(&window);
        field.grab_focus();
        settle();

        field.set_value(400.0);
        settle();
        support::press_keys(&window, &["Escape"]);
        settle();

        assert!(
            !window.is_visible(),
            "Escape closes the window: the value is the core's"
        );
        assert_eq!(
            *seen.borrow(),
            [PreferencesChange::SetWindowMinimumWidth(400)],
            "the edit the reader made is the core's"
        );
        window.destroy();
    });
}
