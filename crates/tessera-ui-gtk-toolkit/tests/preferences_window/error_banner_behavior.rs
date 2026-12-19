// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use support::error_banner::banner;
use support::{find_named_as, find_typed, find_widget, settle, texts_under};
use tessera_i18n::Localizer;
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

fn not_saved() -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: Localizer::with_locale("en").text("ui-feedback-not-saved"),
        detail: "permission denied".to_owned(),
    }
}

/// A window on the Rules section whose saves fail while `failing` is set, with one change
/// refused. `saves` counts the edits the session was asked to save.
fn failed_window(
    failing: &Rc<Cell<bool>>,
    saves: &Rc<Cell<u32>>,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    let app = support::application("app.tesseratiling.test.preferences_error_banner");
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let save = {
        let failing = Rc::clone(failing);
        let saves = Rc::clone(saves);
        Rc::new(move |_: PreferencesChange| {
            saves.set(saves.get() + 1);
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

    // The radio the model does not hold: pressing the one it holds changes nothing.
    let tile: gtk4::CheckButton = find_named_as(root, "rules.mode-tile").expect("the tile radio");
    let float: gtk4::CheckButton =
        find_named_as(root, "rules.mode-float").expect("the float radio");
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
            .is_some_and(|button| button.label().as_deref() == Some(label.as_str()))
    })
    .and_downcast()
    .expect("the band shows its Retry button")
}

fn band_is_showing(window: &gtk4::ApplicationWindow) -> bool {
    banner(window).is_some_and(|band| band.is_visible() && band.is_mapped())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_band_shows_the_tree_text_retry_sends_once_and_the_band_leaves_when_the_failure_clears() {
    gtk4::test_synced(|| {
        let failing = Rc::new(Cell::new(true));
        let saves = Rc::new(Cell::new(0));
        let (_app, window) = failed_window(&failing, &saves);
        let localizer = Localizer::with_locale("en");

        assert!(band_is_showing(&window), "a refused save shows the band");
        let mut texts = Vec::new();
        texts_under(&banner(&window).expect("the band"), &mut texts);
        let message = localizer.text("ui-feedback-not-saved");
        assert!(
            texts.iter().any(|text| text.contains(&message)),
            "the band reads the text the tree declares ({message:?}), got {texts:?}"
        );
        assert_eq!(saves.get(), 1, "the change was sent to the state once");

        failing.set(false);
        retry_button(&window).emit_clicked();
        settle();
        assert_eq!(saves.get(), 2, "Retry sends the refused edit once");
        assert!(
            !band_is_showing(&window),
            "the band leaves when the failure clears"
        );
        window.destroy();
    });
}
