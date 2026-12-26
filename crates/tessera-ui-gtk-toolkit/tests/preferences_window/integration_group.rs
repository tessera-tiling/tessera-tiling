// SPDX-License-Identifier: GPL-3.0-or-later
//! The integration group of the About page (the opt-in GNOME Shell extension): the group the
//! core declares, realized by the peers of the look. The group is drawn only when the model
//! carries an integration, it sits where the core puts it (before the Session card when no
//! window manager is reached, after it when one is), it never changes anything before the
//! consent dialog's confirm button, the confirmed change runs off the UI thread and its
//! outcome is said and the state read again.
//!
//! Needs a display: the `x11-bare` live session runs `cargo test -p tessera-ui-gtk --test
//! preferences_window integration_group -- --test-threads=1`.

use crate::support;

use std::rc::Rc;
use std::sync::Arc;

use crate::support::{find_named, settle, settle_until, widgets_under};
use gtk4::prelude::*;
use std::sync::atomic::Ordering;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::integration::{ANCHOR_GROUP, ANCHOR_INSTALL, ANCHOR_REMOVE};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{
    IntegrationError, IntegrationFault, IntegrationHandle, IntegrationProvider, IntegrationState,
    PreferencesModel,
};
use tessera_ui_gtk_toolkit::preferences::{CONSENT_DIALOG_NAME, PlainLook};
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};
use tessera_ui_test_support::test_support::FakeIntegration as Fake;

/// The English catalog text for `id`; the tests open the window in English.
fn en(id: &str) -> String {
    Localizer::with_locale("en").text(id)
}

const DIALOG: &str = CONSENT_DIALOG_NAME;

struct Opened {
    window: gtk4::ApplicationWindow,
    _app: gtk4::Application,
}

/// Opens the window with a session that carries `fake` and reaches no window manager.
fn open(id: &str, fake: Option<Arc<Fake>>) -> Opened {
    open_with(id, fake, false)
}

/// Opens the window with a session that carries `fake`; with `reachable`, the session reaches a
/// window manager, so the core puts the group after the Session card.
fn open_with(id: &str, fake: Option<Arc<Fake>>, reachable: bool) -> Opened {
    let app = support::application(format!("app.tesseratiling.test.integrationGroup.{id}"));
    let fake = fake.clone();
    let model = move || {
        let mut model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        // The handle is made again for each snapshot, so the state is read again after a
        // change, as the session does.
        model.debug.integration = fake.clone().map(|fake| IntegrationHandle::new(fake));
        if !reachable {
            model.debug.backend = Some(support::unreachable_backend());
        }
        model
    };
    let services = PreferencesServices::new(Rc::new(model), Rc::new(|_| Ok(())));
    let window = present_preferences_with_services(&app, &PlainLook, &services);
    window.present();
    settle();
    Opened { window, _app: app }
}

impl Opened {
    fn about_page(&self) -> gtk4::Widget {
        let mut stack = None;
        for widget in widgets_under(self.window.upcast_ref()) {
            if let Some(found) = widget.downcast_ref::<gtk4::Stack>()
                && found.child_by_name("spacing").is_some()
            {
                stack = Some(found.clone());
            }
        }
        let stack = stack.expect("the section stack");
        stack.set_visible_child_name(SectionId::About.id());
        settle();
        stack
            .child_by_name(SectionId::About.id())
            .expect("the About page")
    }

    fn button(&self, anchor: &str) -> Option<gtk4::Button> {
        find_named(&self.about_page(), anchor).and_then(|w| w.downcast::<gtk4::Button>().ok())
    }

    /// The texts of the About page, in reading order.
    fn texts(&self) -> Vec<String> {
        widgets_under(&self.about_page())
            .iter()
            .filter_map(|w| {
                w.downcast_ref::<gtk4::Label>()
                    .map(|l| l.text().to_string())
            })
            .collect()
    }

    /// The texts of the whole window, the toast of the window among them.
    fn window_texts(&self) -> Vec<String> {
        widgets_under(self.window.upcast_ref())
            .iter()
            .filter_map(|w| {
                w.downcast_ref::<gtk4::Label>()
                    .map(|l| l.text().to_string())
            })
            .collect()
    }

    /// Where `anchor` sits in the page, in reading order.
    fn position(&self, anchor: &str) -> usize {
        widgets_under(&self.about_page())
            .iter()
            .position(|w| w.widget_name() == anchor)
            .unwrap_or_else(|| panic!("{anchor} is not on the page"))
    }
}

/// The consent question of `window`: a modal window over it while it is open.
fn dialog(window: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
    gtk4::Window::list_toplevels().into_iter().find(|toplevel| {
        toplevel.widget_name() == DIALOG
            && toplevel.is_visible()
            && toplevel
                .downcast_ref::<gtk4::Window>()
                .and_then(gtk4::Window::transient_for)
                .as_ref()
                == Some(window.upcast_ref::<gtk4::Window>())
    })
}

fn dialog_button(window: &gtk4::ApplicationWindow, label: &str) -> gtk4::Button {
    let dialog = dialog(window).expect("the consent dialog is open");
    widgets_under(&dialog)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk4::Button>().ok())
        .find(|b| b.label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no {label} button in the dialog"))
}

/// The group is the core's: it says what the integration is, what state it is in, and offers
/// the changes that state allows.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_group_states_the_integration_and_offers_what_the_state_allows() {
    gtk4::test_synced(|| {
        let fake = Fake::new(IntegrationState::Absent);
        let opened = open("group", Some(fake));
        let texts = opened.texts();
        assert!(
            texts.iter().any(|t| t == &en("ui-integration-gnome-title")),
            "{texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|t| t.contains(&en("ui-integration-state-absent"))),
            "{texts:?}"
        );
        assert!(opened.button(ANCHOR_REMOVE).is_none());
        let install = opened
            .button(ANCHOR_INSTALL)
            .expect("the group offers the install");
        assert_eq!(
            install.label().as_deref(),
            Some(en("ui-integration-action-install").as_str())
        );
        opened.window.close();
    });
}

/// The core puts the group before the Session card when no window manager is reached: installing
/// the integration is then the way out of the state the session is in.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn with_no_window_manager_reached_the_group_comes_before_the_session_card() {
    gtk4::test_synced(|| {
        let fake = Fake::new(IntegrationState::Absent);
        let opened = open("unreachable", Some(fake));
        assert!(
            opened.position(ANCHOR_INSTALL)
                < opened.position(tessera_ui::preferences::pages::about::DEBUG_REFRESH),
            "the group comes before the Session card"
        );
        opened.window.close();
    });
}

/// With a window manager reached, the group is an option under what the session reports: it
/// comes after the Session card.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn with_a_window_manager_reached_the_group_comes_after_the_session_card() {
    gtk4::test_synced(|| {
        let fake = Fake::new(IntegrationState::Absent);
        let opened = open_with("reachable", Some(fake), true);
        assert!(
            opened.position(ANCHOR_INSTALL)
                > opened.position(tessera_ui::preferences::pages::about::DEBUG_REFRESH),
            "the group comes after the Session card"
        );
        opened.window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_session_without_an_integration_draws_no_group() {
    gtk4::test_synced(|| {
        let opened = open("none", None);
        assert!(opened.button(ANCHOR_INSTALL).is_none());
        assert!(support::find_present(&opened.about_page(), ANCHOR_GROUP).is_none());
        opened.window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_button_asks_before_anything_changes() {
    gtk4::test_synced(|| {
        let fake = Fake::new(IntegrationState::Absent);
        let opened = open("ask", Some(fake.clone()));
        let install = opened
            .button(ANCHOR_INSTALL)
            .expect("the group offers the install");

        install.emit_clicked();
        settle();
        let dialog = dialog(&opened.window).expect("a click opens the consent dialog");
        assert_eq!(
            dialog
                .downcast_ref::<gtk4::Window>()
                .and_then(gtk4::Window::transient_for)
                .as_ref(),
            Some(opened.window.upcast_ref::<gtk4::Window>()),
            "the question is a window over the preferences window"
        );
        assert_eq!(dialog.accessible_role(), gtk4::AccessibleRole::AlertDialog);
        let body = widgets_under(&dialog)
            .into_iter()
            .filter_map(|w| w.downcast::<gtk4::Label>().ok())
            .map(|l| l.text().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let location = IntegrationProvider::status(&*fake).location;
        assert!(body.contains(&location), "{body}");
        assert_eq!(
            fake.applied.load(Ordering::SeqCst),
            0,
            "asking changes nothing"
        );

        dialog_button(&opened.window, &en("ui-integration-cancel")).emit_clicked();
        settle();
        assert!(
            self::dialog(&opened.window).is_none(),
            "cancel closes the dialog"
        );
        assert_eq!(
            fake.applied.load(Ordering::SeqCst),
            0,
            "a declined prompt changes nothing"
        );

        // The prompt can be asked again: the flow went back to idle.
        install.emit_clicked();
        settle();
        let dialog = self::dialog(&opened.window).expect("asked again");
        dialog
            .downcast::<gtk4::Window>()
            .expect("the question is a window")
            .close();
        settle();
        assert!(self::dialog(&opened.window).is_none());
        assert_eq!(
            fake.applied.load(Ordering::SeqCst),
            0,
            "closing the dialog is a no"
        );
        opened.window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn confirming_runs_the_change_says_how_it_went_and_reads_the_state_again() {
    gtk4::test_synced(|| {
        let fake = Fake::new(IntegrationState::Absent);
        let opened = open("confirm", Some(fake.clone()));
        opened.button(ANCHOR_INSTALL).unwrap().emit_clicked();
        settle();
        dialog_button(&opened.window, &en("ui-integration-confirm-install")).emit_clicked();
        settle_until("the change to be applied and announced", || {
            opened
                .window_texts()
                .iter()
                .any(|t| t.contains(&en("ui-integration-result-installed")))
        });
        assert_eq!(fake.applied.load(Ordering::SeqCst), 1);
        assert!(dialog(&opened.window).is_none());
        let texts = opened.texts();
        assert!(
            texts
                .iter()
                .any(|t| t.contains(&en("ui-integration-state-installed"))),
            "the state line was read again: {texts:?}"
        );
        assert!(opened.button(ANCHOR_INSTALL).is_some());
        assert!(opened.button(ANCHOR_REMOVE).is_some());
        opened.window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_failed_change_shows_the_localized_error_and_keeps_the_state() {
    gtk4::test_synced(|| {
        let fake = Fake::new(IntegrationState::Connected);
        *fake.fail.lock().unwrap() = Some(IntegrationError {
            fault: IntegrationFault::Files,
            detail: "permission denied".to_owned(),
        });
        let opened = open("fail", Some(fake.clone()));
        assert!(opened.button(ANCHOR_INSTALL).is_none());
        opened.button(ANCHOR_REMOVE).unwrap().emit_clicked();
        settle();
        dialog_button(&opened.window, &en("ui-integration-confirm-remove")).emit_clicked();
        settle_until("the error to show", || {
            opened
                .window_texts()
                .iter()
                .any(|t| t.contains("permission denied"))
        });
        let texts = opened.texts();
        assert!(
            texts
                .iter()
                .any(|t| t.contains(&en("ui-integration-state-connected"))),
            "{texts:?}"
        );
        assert!(
            opened.button(ANCHOR_REMOVE).is_some(),
            "retry stays offered"
        );
        opened.window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn integration_band_asks_before_applying_once() {
    gtk4::test_synced(|| {
        let fake = Fake::new(IntegrationState::Absent);
        let opened = open_with("band", Some(fake.clone()), false);
        for yes in [false, true] {
            let button = find_named(opened.window.upcast_ref(), ANCHOR_INSTALL)
                .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
                .unwrap();
            assert!(button.is_mapped());
            button.emit_clicked();
            settle();
            assert_eq!(fake.applied(), 0);
            let label = if yes {
                "ui-integration-confirm-install"
            } else {
                "ui-integration-cancel"
            };
            dialog_button(&opened.window, &en(label)).emit_clicked();
            settle();
            assert!(dialog(&opened.window).is_none());
            if !yes {
                assert_eq!(fake.applied(), 0);
            }
        }
        settle_until("the confirmed install", || fake.applied() == 1);
        opened.window.close();
    });
}
