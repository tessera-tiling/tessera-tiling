// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! "Restore layouts" asks before it acts, from the tray and from the About page alike: the
//! provider registers the tray's named action, the action shows the confirmation over the About
//! page, the About button shows the same one, and only the confirm button emits the reset.
//!
//! Needs a display, never `:0` (the Escape test needs an X session): the `x11` live session runs `cargo test -p tessera-ui-adwaita --test
//! reset_layouts_confirmation -- --test-threads=1`.

#[path = "support/reset_confirmation.rs"]
mod support;

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::{each_look, en, find_named, settle, wait_until, widgets_under};
use gtk4::gio::prelude::*;
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{PreferencesChange, PreferencesModel, RESET_LAYOUTS_ACTION};
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;

struct Session {
    app: gtk4::Application,
    changes: Rc<RefCell<Vec<PreferencesChange>>>,
    /// The plain GTK look: its question is a toplevel of its own, not a layer of the window.
    plain: bool,
}

/// The Preferences window, the first of the application.
fn preferences(session: &Session) -> gtk4::Window {
    session.app.windows()[0].clone()
}

/// The plain look's confirmation while it is open: a toplevel owned by the Preferences window
/// (GTK 4 has no in-window dialog, so the native question is a transient window).
fn question_window(session: &Session) -> Option<gtk4::Window> {
    let owner = session.app.windows().first()?.clone();
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|window| window.downcast::<gtk4::Window>().ok())
        .find(|window| window.transient_for().as_ref() == Some(&owner) && window.is_visible())
}

/// The confirmation while it is open: a modal toplevel of the plain look, or the layer the
/// libadwaita look presents inside the Preferences window (an `AdwAlertDialog`, named
/// `SHEET_LAYER_NAME`).
fn dialog(session: &Session) -> Option<gtk4::Widget> {
    if session.plain {
        return question_window(session).map(|window| window.upcast());
    }
    let window: gtk4::Widget = session.app.windows().first()?.clone().upcast();
    find_named(&window, SHEET_LAYER_NAME).filter(|sheet| sheet.is_mapped())
}

fn dialog_button(session: &Session, label: &str) -> gtk4::Button {
    let dialog = dialog(session).expect("the confirmation is open");
    widgets_under(&dialog)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk4::Button>().ok())
        .find(|b| {
            b.label().as_deref() == Some(label)
                || b.child()
                    .and_then(|c| {
                        widgets_under(&c)
                            .into_iter()
                            .filter_map(|w| w.downcast::<gtk4::Label>().ok())
                            .next()
                    })
                    .map(|l| l.text().as_str() == label)
                    .unwrap_or(false)
        })
        .unwrap_or_else(|| panic!("no {label} button in the confirmation"))
}

/// Presses `label` and waits for the confirmation to go (libadwaita animates it out).
fn answer(session: &Session, label: &str) {
    dialog_button(session, label).emit_clicked();
    assert!(
        wait_until(|| dialog(session).is_none()),
        "the confirmation closes after {label}"
    );
}

fn open(
    style: &str,
    look: &Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>,
    test: &str,
) -> Session {
    let app = support::application(format!(
        "app.tesseratiling.test.resetLayoutsConfirmation.{test}.{style}"
    ));
    let snapshot =
        || PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
    let changes = Rc::new(RefCell::new(Vec::new()));
    crate::support::configure_with_snapshot(&app, Rc::clone(look), snapshot(), snapshot, {
        let changes = Rc::clone(&changes);
        move |change| {
            changes.borrow_mut().push(change);
            Ok(())
        }
    });
    Session {
        app,
        changes,
        plain: style == "gtk",
    }
}

fn close_all(session: &Session) {
    for window in session.app.windows() {
        window.destroy();
    }
    settle();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_provider_registers_the_tray_action() {
    each_look(|style, look| {
        let session = open(style, look, "registered");
        assert!(
            session.app.lookup_action(RESET_LAYOUTS_ACTION).is_some(),
            "{style}: the provider registers {RESET_LAYOUTS_ACTION}"
        );
        close_all(&session);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tray_integration_install_action_opens_consent() {
    use std::sync::atomic::Ordering;
    use tessera_ui_test_support::test_support::FakeIntegration;

    each_look(|style, look| {
        let app = support::application(format!("app.tesseratiling.test.integrationTray.{style}"));
        let fake = FakeIntegration::new(tessera_ui::IntegrationState::Absent);
        let snapshot = {
            let fake = fake.clone();
            move || {
                let mut model =
                    PreferencesModel::from_config(Settings::default(), &support::en_localizer());
                model.debug.integration = Some(tessera_ui::IntegrationHandle::new(fake.clone()));
                model
            }
        };
        support::configure_with_snapshot(&app, Rc::clone(look), snapshot(), snapshot, |_| Ok(()));
        let session = Session {
            app,
            changes: Rc::default(),
            plain: style == "gtk",
        };
        session
            .app
            .activate_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION, None);
        settle();
        assert!(dialog(&session).is_some());
        assert_eq!(fake.applied.load(Ordering::SeqCst), 0);
        answer(&session, "Cancel");
        assert_eq!(fake.applied.load(Ordering::SeqCst), 0);
        session
            .app
            .activate_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION, None);
        settle();
        answer(&session, "Install");
        assert!(wait_until(|| fake.applied.load(Ordering::SeqCst) == 1));
        close_all(&session);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_action_asks_over_the_about_page_and_resets_only_on_confirm() {
    each_look(|style, look| {
        let session = open(style, look, "tray");
        session.app.activate_action(RESET_LAYOUTS_ACTION, None);
        settle();

        let window = session.app.windows()[0]
            .clone()
            .downcast::<gtk4::ApplicationWindow>()
            .expect("the preferences window is an application window");
        let shown = support::section_stack(window.upcast_ref()).visible_child_name();
        assert_eq!(
            shown.as_deref(),
            Some(SectionId::About.id()),
            "{style}: the About page is the one shown"
        );
        assert!(
            dialog(&session).is_some(),
            "{style}: the confirmation is open"
        );
        assert!(
            session.changes.borrow().is_empty(),
            "{style}: nothing is restored before the answer"
        );

        answer(&session, &en("ui-reset-layouts-cancel"));
        assert!(
            dialog(&session).is_none(),
            "{style}: cancel closes the confirmation"
        );
        assert!(
            session.changes.borrow().is_empty(),
            "{style}: cancel leaves the layouts"
        );

        session.app.activate_action(RESET_LAYOUTS_ACTION, None);
        settle();
        answer(&session, &en("ui-reset-layouts-confirm"));
        assert_eq!(
            *session.changes.borrow(),
            vec![PreferencesChange::ResetLayouts],
            "{style}: the confirm button restores once"
        );
        close_all(&session);
    });
}

/// Read from the accessibility tree, as a screen reader does. The plain look is not described: a
/// screen reader reads the texts of its window by itself.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_message_describes_the_confirmation_each_time_it_opens() {
    use support::atspi::{RELATION_DESCRIBED_BY, registry_or_unrun, tree_when};

    if !registry_or_unrun("the_message_describes_the_confirmation_each_time_it_opens") {
        return;
    }
    let title = en("ui-reset-layouts-confirm-title");
    each_look(move |style, look| {
        let session = open(style, look, "described");
        let expected = if session.plain {
            Vec::new()
        } else {
            vec![en("ui-reset-layouts-confirm-body")]
        };
        for opening in ["first", "second"] {
            session.app.activate_action(RESET_LAYOUTS_ACTION, None);
            settle();
            assert!(dialog(&session).is_some(), "the confirmation is open");
            let tree = tree_when(std::time::Duration::from_secs(10), settle, |tree| {
                tree.with_role("alert dialog")
                    .iter()
                    .any(|it| it.name == title)
            })
            .unwrap_or_else(|error| panic!("{style}, {opening} opening: {error}"));
            let alerts = tree.with_role("alert dialog");
            let alert = alerts.iter().find(|it| it.name == title).expect("found");
            let texts: Vec<String> = alert
                .related(RELATION_DESCRIBED_BY)
                .into_iter()
                .map(|(_, name)| name.clone())
                .collect();
            assert_eq!(texts, expected, "{style}, {opening} opening");
            answer(&session, &en("ui-reset-layouts-cancel"));
        }
        close_all(&session);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_about_button_asks_first() {
    each_look(|style, look| {
        let session = open(style, look, "button");
        session.app.activate_action(
            &tessera_ui::preferences::navigation::preferences_page_action(SectionId::About),
            None,
        );
        settle();
        let root: gtk4::Widget = session.app.windows()[0].clone().upcast();
        let button = find_named(
            &root,
            tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
        )
        .and_then(|w| w.downcast::<gtk4::Button>().ok())
        .unwrap_or_else(|| panic!("{style}: the restore button is on the About page"));

        button.emit_clicked();
        settle();
        assert!(
            dialog(&session).is_some(),
            "{style}: the button opens the confirmation"
        );
        assert!(
            session.changes.borrow().is_empty(),
            "{style}: the button restores nothing by itself"
        );

        answer(&session, &en("ui-reset-layouts-cancel"));
        assert!(session.changes.borrow().is_empty(), "{style}: cancel keeps");

        button.emit_clicked();
        settle();
        answer(&session, &en("ui-reset-layouts-confirm"));
        assert_eq!(
            *session.changes.borrow(),
            vec![PreferencesChange::ResetLayouts],
            "{style}: confirm restores"
        );
        close_all(&session);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_sheet_blocks_the_titlebar_and_escape_closes_it() {
    // xdotool sends the Escape to the focused X surface: no X session, no key to send.
    if !support::test_env::require_profile(
        "an_open_sheet_blocks_the_titlebar_and_escape_closes_it",
        support::DISPLAY_PROFILES,
    ) {
        return;
    }
    each_look(|style, look| {
        let session = open(style, look, "titlebar");
        session.app.activate_action(RESET_LAYOUTS_ACTION, None);
        settle();
        // The visible ones: the toplevels of the process that a reader can see.
        let toplevels = gtk4::Window::list_toplevels()
            .iter()
            .filter(|window| window.is_visible())
            .count();
        assert!(
            dialog(&session).is_some(),
            "{style}: the confirmation is open"
        );
        let window = preferences(&session);
        if session.plain {
            let question = question_window(&session).expect("the confirmation is open");
            assert_eq!(
                toplevels,
                session.app.windows().len() + 1,
                "{style}: the confirmation is the one toplevel besides the window"
            );
            assert!(
                question.is_modal(),
                "{style}: the confirmation is modal, so the titlebar of the window is held"
            );
            assert_eq!(
                question.transient_for().as_ref(),
                Some(&window),
                "{style}: the confirmation is transient for the Preferences window"
            );
            assert!(
                gtk4::prelude::GtkWindowExt::titlebar(&window).is_some(),
                "{style}: the plain look has a titlebar of its own"
            );
        } else {
            // An `AdwDialog` blocks the whole window itself (the header bar included).
            assert_eq!(
                toplevels,
                session.app.windows().len(),
                "{style}: the confirmation maps no toplevel of its own"
            );
        }

        // The key goes to the window that holds the confirmation: its own toplevel in the plain
        // look, the Preferences window in the libadwaita one (an `AdwDialog` takes the focus on
        // its first frame).
        let layer = dialog(&session).expect("the confirmation is open");
        let target = question_window(&session).unwrap_or_else(|| window.clone());
        wait_until(|| {
            gtk4::prelude::GtkWindowExt::focus(&target)
                .is_some_and(|focus| focus == layer || focus.is_ancestor(&layer))
        });
        support::press_keys(&target, &["Escape"]);
        assert!(
            wait_until(|| dialog(&session).is_none()),
            "{style}: Escape closes it"
        );
        assert!(
            session.changes.borrow().is_empty(),
            "{style}: Escape restores nothing"
        );
        close_all(&session);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hiding_the_window_closes_the_sheet() {
    each_look(|style, look| {
        let session = open(style, look, "hide");
        session.app.activate_action(RESET_LAYOUTS_ACTION, None);
        settle();
        assert!(dialog(&session).is_some(), "the confirmation is open");
        let window = preferences(&session);

        window.set_visible(false);
        settle();
        assert!(
            wait_until(|| dialog(&session).is_none()),
            "{style}: hiding the window closes the confirmation, not only unmaps it"
        );
        let root: gtk4::Widget = window.clone().upcast();
        assert!(
            find_named(&root, SHEET_LAYER_NAME).is_none(),
            "{style}: no layer of the confirmation stays in the hidden window"
        );
        assert!(
            session.changes.borrow().is_empty(),
            "{style}: hiding the window restores nothing"
        );

        close_all(&session);
    });
}
