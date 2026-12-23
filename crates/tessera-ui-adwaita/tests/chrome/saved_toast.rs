// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices that float over the preferences window, once per compiled look: "Saved." after
//! each saved edit, and the sample notice after the test button, worded for the channel in use.
//! The notice takes no focus. Plain GTK draws its own pill over the sections; libadwaita floats
//! an `AdwToast`.
//!
//! It needs a display, never `:0`:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_saved_toast -- --test-threads=1`.

use std::rc::Rc;

use crate::support::{
    OpenPreferences, WriteLog, each_look, en, find_named, find_widget, open_with_services, settle,
    wait_until,
};
use gtk4::prelude::*;
use tessera_settings::NotificationStyle;
use tessera_ui::preferences::PreferenceTab;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

fn open(id: &str, look: &Rc<dyn GtkLook>, style: NotificationStyle) -> OpenPreferences {
    OpenPreferences::builder(Rc::clone(look))
        .id(&format!("savedToast.{id}"))
        .model(move |model| {
            model.general.notification_style = style;
            model.active_tab = PreferenceTab::Application;
        })
        .open()
}

/// Whether a label that says `text` is on screen: in the pill, or in the `AdwToast`.
fn says(window: &gtk4::ApplicationWindow, text: &str) -> bool {
    find_widget(&window.clone().upcast(), &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|label| label.text() == text && label.is_mapped())
    })
    .is_some()
}

fn check_contrast(window: &gtk4::ApplicationWindow, text: &str) {
    crate::support::settle_layout();
    let label = find_widget(window.upcast_ref(), &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|l| l.is_mapped() && l.text() == text)
    })
    .expect("visible notice")
    .downcast::<gtk4::Label>()
    .unwrap();
    use tessera_ui_gtk_toolkit::preferences::style::set_provider_high_contrast;
    use tessera_ui_linux_test_support::gtk::badge_contrast::painted_badge_contrast;

    let ratio = painted_badge_contrast(window.upcast_ref(), &label);
    set_provider_high_contrast(true);
    crate::support::settle_layout();
    let strong = painted_badge_contrast(window.upcast_ref(), &label);
    set_provider_high_contrast(false);
    assert!(
        ratio >= 4.5 && strong >= 4.5,
        "{text}: {ratio:.2}:1, high contrast {strong:.2}:1 on the painted pill"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_saved_edit_floats_saved_without_taking_the_focus() {
    each_look(|style, look| {
        for dark in [false, true] {
            let open = open(&format!("saved.{style}"), look, NotificationStyle::Hud);
            let (window, changes) = (open.window.clone(), Rc::clone(&open.changes));
            crate::appearance::force_scheme(&window, dark);
            let tray = find_named(&window.clone().upcast(), ControlId::ShowTrayIcon.id())
                .unwrap_or_else(|| panic!("{style}: no tray switch"));
            let saved = en("ui-feedback-retry-saved");
            assert!(!says(&window, &saved), "{style}: no notice before an edit");

            tray.grab_focus();
            settle();
            let focus = gtk4::prelude::RootExt::focus(&window);
            tray.set_property("active", !tray.property::<bool>("active"));
            assert!(
                wait_until(|| !changes.borrow().is_empty()),
                "{style}: the edit is reported"
            );
            assert!(
                wait_until(|| says(&window, &saved)),
                "{style}: \"Saved.\" floats after the save"
            );
            assert_eq!(
                gtk4::prelude::RootExt::focus(&window),
                focus,
                "{style}: the notice leaves the focus where it was"
            );
            check_contrast(&window, &en("ui-feedback-retry-saved"));
            window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_test_notice_says_what_it_did_on_the_channel_in_use_and_not_saved() {
    each_look(|style, look| {
        for (channel, id) in [
            (NotificationStyle::Hud, "ui-test-notification-shown"),
            (NotificationStyle::System, "ui-test-notification-sent"),
        ] {
            let open = open(&format!("test.{style}.{id}"), look, channel);
            let (window, changes) = (&open.window, &open.changes);
            // The named widget is the libadwaita row (the plain GTK look names the button
            // itself); the row holds its button as the widget it activates.
            let named = find_named(&window.clone().upcast(), ControlId::TestNotification.id())
                .unwrap_or_else(|| panic!("{style}: no test notice control"));
            let button = named
                .clone()
                .downcast::<gtk4::Button>()
                .ok()
                .or_else(|| {
                    named
                        .property::<Option<gtk4::Widget>>("activatable-widget")?
                        .downcast::<gtk4::Button>()
                        .ok()
                })
                .unwrap_or_else(|| panic!("{style}: no test notice button"));
            button.emit_clicked();
            assert!(
                wait_until(|| !changes.borrow().is_empty()),
                "{style}: the press is reported"
            );
            assert!(
                wait_until(|| says(window, &en(id))),
                "{style}/{channel:?}: the notice says {id}"
            );
            assert!(
                !says(window, &en("ui-feedback-retry-saved")),
                "{style}/{channel:?}: a test notice saves nothing"
            );
            window.destroy();
        }
    });
}

/// A write that fails floats the notice that the edit stays on screen but is not written, as
/// the banner first shows it; the refused write floats no "Saved.".
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_write_that_failed_floats_the_not_saved_notice() {
    each_look(|style, look| {
        for dark in [false, true] {
            let writes = WriteLog::default();
            writes.unwritable.set(true);
            let mut model = tessera_ui::PreferencesModel::from_config(
                tessera_settings::Settings::default(),
                &crate::support::en_localizer(),
            );
            model.active_tab = PreferenceTab::Application;
            let (_app, window) = open_with_services(
                &format!("app.tesseratiling.test.savedToast.failed.{style}"),
                &**look,
                &writes.services(move || model.clone()),
            );
            crate::appearance::force_scheme(&window, dark);
            let tray = find_named(&window.clone().upcast(), ControlId::ShowTrayIcon.id())
                .unwrap_or_else(|| panic!("{style}: no tray switch"));
            tray.set_property("active", !tray.property::<bool>("active"));
            assert!(
                wait_until(|| says(&window, &en("ui-feedback-not-saved-toast"))),
                "{style}: the failed write floats the notice"
            );
            assert!(
                !says(&window, &en("ui-feedback-retry-saved")),
                "{style}: a write that failed is not \"Saved.\""
            );
            check_contrast(&window, &en("ui-feedback-not-saved-toast"));
            window.destroy();
        }
    });
}

/// Exercise the bubble handler even when GTK leaves Ctrl+Z unhandled in an empty entry.
fn ctrl_z(window: &gtk4::ApplicationWindow) -> bool {
    let controllers = window.observe_controllers();
    (0..controllers.n_items())
        .filter_map(|i| {
            controllers
                .item(i)?
                .downcast::<gtk4::EventControllerKey>()
                .ok()
        })
        .any(|keys| {
            keys.emit_by_name::<bool>(
                "key-pressed",
                &[
                    &gtk4::gdk::Key::z,
                    &0u32,
                    &gtk4::gdk::ModifierType::CONTROL_MASK,
                ],
            )
        })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn undo_leaves_search_alone_and_restores_the_tray_switch() {
    each_look(|style, look| {
        use tessera_ui::{PreferencesChange::SetHideMenuBarIcon, PreferencesModel};
        let log = WriteLog::default();
        let changes = log.changes.clone();
        let services = log.services(move || {
            let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
            model.active_tab = PreferenceTab::Application;
            model.general.hide_menu_bar_icon =
                matches!(changes.borrow().last(), Some(SetHideMenuBarIcon(true)));
            model
        });
        let (_app, window) = open_with_services(
            &format!("app.tesseratiling.test.undo.{style}"),
            look.as_ref(),
            &services,
        );
        let tray = find_named(window.upcast_ref(), ControlId::ShowTrayIcon.id()).unwrap();
        tray.set_property("active", false);
        assert!(wait_until(|| !log.changes.borrow().is_empty()));
        let field = find_widget(window.upcast_ref(), &|w| {
            w.is_mapped() && w.is::<gtk4::Text>()
        })
        .unwrap()
        .downcast::<gtk4::Text>()
        .unwrap();
        for text in ["", "tray"] {
            field.set_text(text);
            assert!(field.grab_focus());
            settle();
            assert!(!ctrl_z(&window));
            assert_eq!(log.changes.borrow().len(), 1);
        }
        field.set_text("");
        settle();
        assert!(tray.grab_focus());
        assert!(ctrl_z(&window));
        assert!(wait_until(|| log.changes.borrow().len() == 2));
        assert_eq!(
            *log.changes.borrow(),
            [SetHideMenuBarIcon(true), SetHideMenuBarIcon(false)]
        );
        window.destroy();
    });
}
