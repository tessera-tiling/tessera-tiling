// SPDX-License-Identifier: GPL-3.0-or-later
//! Retry on the not-saved line: the press that makes the line disappear must not
//! strand the keyboard focus on a hidden button, and the press must say what it
//! did even when the line reads the same afterwards (WCAG 2.4.3, 4.1.3).
use crate::support;

use std::cell::Cell;
use std::rc::Rc;

use crate::support::atspi::{Announcements, registry_or_unrun};
use crate::support::{find_named_as, find_typed, find_widget, settle};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

fn not_saved() -> tessera_ui::ChangeFailure {
    tessera_ui::ChangeFailure::NotSaved {
        message: Localizer::with_locale("en").text("ui-feedback-not-saved"),
        detail: "permission denied".to_owned(),
    }
}

/// A window on the Rules section whose saves fail while `failing` is set,
/// with one change already refused, so the not-saved line and its Retry button show.
fn failed_window(
    id: &str,
    failing: &Rc<Cell<bool>>,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!("app.tesseratiling.test.a11y_feedback_retry.{id}"));
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let save = {
        let failing = Rc::clone(failing);
        Rc::new(move |_: tessera_ui::PreferencesChange| {
            if failing.get() {
                Err(not_saved())
            } else {
                Ok(())
            }
        })
    };
    let window = present_preferences_with_services(
        &app,
        &PlainLook,
        &PreferencesServices::new(Rc::new(move || model.clone()), save),
    );
    window.present();
    let root = window.upcast_ref::<gtk4::Widget>();
    find_typed::<gtk4::Stack>(root)
        .expect("preferences stack")
        .set_visible_child_name("rules");
    settle();

    // The radio the model does not hold: pressing the one it holds changes nothing, so the
    // session would not be asked and no line would show.
    let tile: gtk4::CheckButton =
        find_named_as(root, "rules.mode-tile").expect("the tile-unlisted radio");
    let float: gtk4::CheckButton =
        find_named_as(root, "rules.mode-float").expect("the float-unlisted radio");
    let other = if float.is_active() { &tile } else { &float };
    other.set_active(true);
    settle();

    (app, window)
}

fn retry_button(window: &gtk4::ApplicationWindow) -> gtk4::Button {
    let label = Localizer::with_locale("en").text("ui-feedback-retry");
    find_widget(window.upcast_ref(), &|widget| {
        widget
            .downcast_ref::<gtk4::Button>()
            .is_some_and(|button| support::button_label(button).as_deref() == Some(label.as_str()))
    })
    .and_downcast()
    .expect("the not-saved line shows its Retry button")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_retry_that_saves_leaves_the_focus_on_a_visible_control() {
    gtk4::test_synced(|| {
        let failing = Rc::new(Cell::new(true));
        let (_app, window) = failed_window("focus", &failing);
        let retry = retry_button(&window);
        assert!(retry.is_mapped(), "the refused change shows the Retry line");
        retry.grab_focus();
        assert!(retry.is_focus(), "the test starts with the focus on Retry");

        failing.set(false);
        retry.emit_clicked();
        settle();

        let focus = gtk4::prelude::RootExt::focus(&window)
            .expect("the focus is on a control after the retry line goes away");
        assert!(
            focus.is_mapped() && focus != retry.clone().upcast::<gtk4::Widget>(),
            "the focus left the hidden Retry button for a visible control, got {:?}",
            focus.type_().name()
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_retry_announces_what_it_did_even_when_the_line_reads_the_same() {
    if !registry_or_unrun("a_retry_announces_what_it_did") {
        return;
    }
    gtk4::test_synced(|| {
        let failing = Rc::new(Cell::new(true));
        let (_app, window) = failed_window("announce", &failing);
        let localizer = Localizer::with_locale("en");
        let announcements = Announcements::listen();

        retry_button(&window).emit_clicked();
        settle();
        let again = localizer.text("ui-feedback-retry-failed");
        assert!(
            announcements.wait_for(&again),
            "a retry that fails again says so; heard {:?}",
            announcements.all()
        );

        announcements.clear();
        failing.set(false);
        retry_button(&window).emit_clicked();
        settle();
        let saved = localizer.text("ui-feedback-retry-saved");
        assert!(
            announcements.wait_for(&saved),
            "a retry that saves says so; heard {:?}",
            announcements.all()
        );
        window.destroy();
    });
}
