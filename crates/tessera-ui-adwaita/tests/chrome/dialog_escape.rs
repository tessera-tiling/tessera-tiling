// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Escape on a question answers what the question's cancel button answers: the core's state
//! takes it as the press of `cancel` and closes the question, so nothing is restored and the
//! question can be asked again. A close that skipped the cancel button would leave the state
//! open (the next ask is refused as busy) or restore the layouts.
//!
//! Needs a display and an input focus, never `:0`: `TESSERA_REQUIRE_ADWAITA=1 the live-session harness
//! all cargo test -p tessera-ui-adwaita --test dialog_escape`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::{each_look, en, en_localizer, find_named, press_keys, settle, wait_until};
use gtk4::gio::prelude::*;
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::{PreferencesChange, PreferencesModel, RESET_LAYOUTS_ACTION};
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;

fn question(app: &gtk4::Application) -> Option<gtk4::Widget> {
    let window: gtk4::Widget = app.windows().first()?.clone().upcast();
    find_named(&window, SHEET_LAYER_NAME).filter(|layer| layer.is_mapped())
}

fn button_labelled(question: &gtk4::Widget, label: &str) -> bool {
    support::widgets_under(question)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Button>().ok())
        .any(|button| {
            button.label().as_deref() == Some(label)
                || button
                    .child()
                    .and_then(|c| {
                        support::widgets_under(&c)
                            .into_iter()
                            .filter_map(|w| w.downcast::<gtk4::Label>().ok())
                            .next()
                    })
                    .map(|l| l.text().as_str() == label)
                    .unwrap_or(false)
        })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_answers_the_cancel_button_of_a_question() {
    // Escape is sent with xdotool, which reaches X11 windows only.
    if !support::test_env::require_profile(
        "escape_answers_the_cancel_button_of_a_question",
        support::DISPLAY_PROFILES,
    ) {
        return;
    }
    each_look(|style, look| {
        // The plain look shows a question as a window of its own, which `tessera-ui-gtk` tests.
        if style != "adwaita" {
            return;
        }
        let app = support::application(format!("app.tesseratiling.test.dialogEscape.{style}"));
        let snapshot = || PreferencesModel::from_config(Settings::default(), &en_localizer());
        let changes = Rc::new(RefCell::new(Vec::<PreferencesChange>::new()));
        crate::support::configure_with_snapshot(&app, Rc::clone(look), snapshot(), snapshot, {
            let changes = Rc::clone(&changes);
            move |change| {
                changes.borrow_mut().push(change);
                Ok(())
            }
        });

        app.activate_action(RESET_LAYOUTS_ACTION, None);
        settle();
        assert!(
            wait_until(|| question(&app).is_some()),
            "{style}: the question is open"
        );
        let window = app.windows()[0].clone();
        let first = question(&app).expect("the question is open");
        assert!(
            button_labelled(&first, &en("ui-reset-layouts-cancel")),
            "{style}: the question carries the cancel button"
        );

        press_keys(&window, &["Escape"]);
        assert!(
            wait_until(|| question(&app).is_none()),
            "{style}: Escape closes the question"
        );
        assert!(
            changes.borrow().is_empty(),
            "{style}: Escape answers cancel, so nothing is restored"
        );

        // The state took Escape as the press of `cancel`: it is closed, so it asks again. A
        // question that stayed open in the state would be refused as busy and show nothing.
        app.activate_action(RESET_LAYOUTS_ACTION, None);
        settle();
        assert!(
            wait_until(|| question(&app).is_some()),
            "{style}: the state answered, so the question opens again"
        );
        assert!(
            changes.borrow().is_empty(),
            "{style}: asking again restores nothing"
        );

        for window in app.windows() {
            window.destroy();
        }
        settle();
    });
}
