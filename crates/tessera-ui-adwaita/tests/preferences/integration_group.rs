// SPDX-License-Identifier: GPL-3.0-or-later
//! Exercises Diagnostics integration actions inside the libadwaita preferences window.

use crate::support;
use crate::support::test_env;

use std::rc::Rc;
use std::sync::atomic::Ordering;

use crate::support::{adwaita_look, find_named, settle, settle_until, widgets_under};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{IntegrationHandle, IntegrationState, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;
use tessera_ui_test_support::test_support::FakeIntegration as Fake;

fn button(root: &gtk4::Widget, name: &str) -> Option<gtk4::Button> {
    find_named(root, name).and_then(|w| w.downcast::<gtk4::Button>().ok())
}

/// The consent: an `AdwAlertDialog` inside the Preferences window while it is open.
fn open_dialog(window: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
    find_named(window.upcast_ref(), SHEET_LAYER_NAME).filter(|sheet| sheet.is_mapped())
}

fn dialog(window: &gtk4::ApplicationWindow) -> gtk4::Widget {
    open_dialog(window).expect("consent dialog")
}

fn answer(window: &gtk4::ApplicationWindow, label: &str) {
    widgets_under(&dialog(window))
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
        .expect("dialog button")
        .emit_clicked();
    settle_until("the consent closes", || open_dialog(window).is_none());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn integration_consent_install_and_remove_in_adwaita() {
    if !test_env::require_profile(
        "integration_consent_install_and_remove_in_adwaita",
        support::DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("integration_consent_install_and_remove_in_adwaita") {
        return;
    }
    crate::support::synced(|| {
        let app = support::application("app.tesseratiling.AdwPrefs.Integration");
        let fake = Fake::new(IntegrationState::Absent);
        let localizer = crate::support::en_localizer();
        // The handle is made again for each snapshot, so the state is read again after a change,
        // as the session does.
        let snapshot = {
            let fake = fake.clone();
            move || {
                let mut model = PreferencesModel::from_config(
                    Settings::default(),
                    &crate::support::en_localizer(),
                );
                model.debug.integration = Some(IntegrationHandle::new(fake.clone()));
                model
            }
        };
        let look = adwaita_look();
        let services = tessera_ui_gtk_toolkit::PreferencesServices::new(
            Rc::new(snapshot),
            Rc::new(|_| Ok(())),
        );
        let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
            &app,
            look.as_ref(),
            &services,
        );
        window.present();
        settle();
        let adw = glib::Type::from_name("AdwApplicationWindow").unwrap();
        assert!(window.type_().is_a(adw));
        let stack = widgets_under(window.upcast_ref())
            .into_iter()
            .filter_map(|w| w.downcast::<gtk4::Stack>().ok())
            .find(|s| s.child_by_name("spacing").is_some())
            .expect("section stack");
        stack.set_visible_child_name(SectionId::About.id());
        settle();
        let page = stack.child_by_name(SectionId::About.id()).unwrap();
        let texts = || {
            widgets_under(&page)
                .into_iter()
                .filter_map(|w| w.downcast::<gtk4::Label>().ok())
                .map(|l| l.text().to_string())
                .collect::<Vec<_>>()
        };
        assert!(texts().contains(&localizer.text("ui-integration-gnome-title")));
        assert!(texts().contains(&localizer.text("ui-integration-state-absent")));
        let install = button(&page, "debug.integration-install").unwrap();
        install.emit_clicked();
        settle();
        assert_eq!(
            dialog(&window).accessible_role(),
            gtk4::AccessibleRole::AlertDialog
        );
        assert_eq!(fake.applied.load(Ordering::SeqCst), 0);
        answer(&window, "Cancel");
        assert_eq!(fake.applied.load(Ordering::SeqCst), 0);
        install.emit_clicked();
        settle();
        // The dialog takes the focus on its first frame; Escape goes to the focus.
        settle_until("the consent takes the focus", || {
            gtk4::prelude::GtkWindowExt::focus(&window)
                .is_some_and(|focus| focus.is_ancestor(&dialog(&window)))
        });
        support::press_keys(&window, &["Escape"]);
        settle_until("Escape closes the consent", || {
            open_dialog(&window).is_none()
        });
        assert_eq!(fake.applied.load(Ordering::SeqCst), 0);
        install.emit_clicked();
        settle();
        answer(&window, "Install");
        // The outcome is told in a toast over the window and announced, not written on the page.
        settle_until("install result", || {
            widgets_under(window.upcast_ref())
                .into_iter()
                .filter_map(|w| w.downcast::<gtk4::Label>().ok())
                .any(|label| {
                    label
                        .text()
                        .contains(&localizer.text("ui-integration-result-installed"))
                })
        });
        assert_eq!(fake.applied.load(Ordering::SeqCst), 1);
        settle_until("the page offers Remove", || {
            button(&page, "debug.integration-remove").is_some()
        });
        // Installed but not turned on: the page offers to turn it on, too.
        assert!(button(&page, "debug.integration-install").is_some());
        button(&page, "debug.integration-remove")
            .unwrap()
            .emit_clicked();
        settle();
        answer(&window, "Remove");
        settle_until("Remove disappears and Install is ready", || {
            button(&page, "debug.integration-remove").is_none()
                && button(&page, "debug.integration-install")
                    .is_some_and(|install| install.is_mapped() && install.is_sensitive())
        });
        assert_eq!(fake.applied.load(Ordering::SeqCst), 2);
        assert!(texts().contains(&localizer.text("ui-integration-state-absent")));
        window.close();
    });
}
