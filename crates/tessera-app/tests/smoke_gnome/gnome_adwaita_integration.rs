// SPDX-License-Identifier: GPL-3.0-or-later
//! The real GNOME integration through the libadwaita preferences window.

#[allow(unused_imports)]
use crate::common;
use crate::support;
use common::test_env;

use std::rc::Rc;
use std::sync::Arc;

use gtk4::prelude::*;
use shell_control::RecordingShell;
use support::{adwaita_look, find_named, settle, settle_until, widgets_under};
use tessera_app::platform::gnome::DesktopIntegration;
use tessera_backend_gnome::extension::extension_dir;
use tessera_backend_gnome::integrity::{SHIPPED_EXTENSION_JS, SHIPPED_METADATA};
use tessera_config::AppConfig;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{IntegrationHandle, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;

use crate::shell_control;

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
        .find(|b| b.label().as_deref() == Some(label))
        .expect("localized dialog button")
        .emit_clicked();
    settle();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn real_gnome_integration_in_localized_adwaita_window() {
    tessera_app_test_support::test_env::require_disposable_login();
    if !test_env::require_profile(
        "real_gnome_integration_in_localized_adwaita_window",
        &["gnome-wayland", "x11-bare", "x11", "all"],
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("real_gnome_integration_in_localized_adwaita_window") {
        return;
    }
    gtk4::test_synced(|| {
        let home = tempfile::tempdir().unwrap();
        let dir = extension_dir(home.path());
        let shell = RecordingShell::default();
        let provider = Arc::new(DesktopIntegration::new(
            Box::new(shell_control::extension(home.path(), &shell)),
            Box::new(|| false),
        ));
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.AdwPrefs.RealIntegration")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gtk4::gio::Cancellable>).unwrap();
        let localizer = Localizer::with_locale("pt-BR");
        // The session builds the handle again for each snapshot, so the window reads the state
        // the change left.
        let snapshot = move || {
            let mut model = PreferencesModel::from_config(
                &AppConfig::default(),
                &Localizer::with_locale("pt-BR"),
            );
            model.debug.backend = Some(tessera_ui::preferences::BackendFacts::default());
            model.debug.integration = Some(IntegrationHandle::new(provider.clone()));
            model
        };
        let look = adwaita_look();
        let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
            &app,
            look.as_ref(),
            &tessera_ui_gtk_toolkit::PreferencesServices::new(
                Rc::new(snapshot),
                Rc::new(|_| Ok(())),
            ),
        );
        window.present();
        settle();
        assert!(
            window
                .type_()
                .is_a(gtk4::glib::Type::from_name("AdwApplicationWindow").unwrap())
        );
        let stack = widgets_under(window.upcast_ref())
            .into_iter()
            .filter_map(|w| w.downcast::<gtk4::Stack>().ok())
            .find(|s| s.child_by_name("spacing").is_some())
            .expect("section stack");
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some(SectionId::Session.id())
        );
        settle();
        let first = stack.child_by_name(SectionId::Session.id()).unwrap();
        button(&first, "debug.integration-install")
            .expect("first-page offer")
            .emit_clicked();
        settle();
        answer(&window, &localizer.text("ui-integration-cancel"));
        assert!(!dir.exists() && shell.calls().is_empty());
        stack.set_visible_child_name(SectionId::About.id());
        settle();
        let page = stack.child_by_name(SectionId::About.id()).unwrap();
        let texts_of = |root: &gtk4::Widget| {
            widgets_under(root)
                .into_iter()
                .filter_map(|w| w.downcast::<gtk4::Label>().ok())
                .map(|l| l.text().to_string())
                .collect::<Vec<_>>()
        };
        let texts = || texts_of(&page);
        // The outcome of a change is a toast over the window, not a label of the page.
        let window_texts = || texts_of(window.upcast_ref());
        assert_ne!(
            localizer.text("ui-integration-state-absent"),
            "ui-integration-state-absent",
            "the selected locale resolves the status catalog entry"
        );
        assert!(texts().contains(&localizer.text("ui-integration-gnome-title")));
        assert!(texts().contains(&localizer.text("ui-integration-state-absent")));
        let install = button(&page, "debug.integration-install").unwrap();
        install.emit_clicked();
        settle();
        assert_eq!(
            dialog(&window).accessible_role(),
            gtk4::AccessibleRole::AlertDialog
        );
        answer(&window, &localizer.text("ui-integration-cancel"));
        assert!(!dir.exists());
        assert!(shell.calls().is_empty());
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
        assert!(!dir.exists());
        assert!(shell.calls().is_empty());
        stack.set_visible_child_name(SectionId::Session.id());
        settle();
        let first = stack.child_by_name(SectionId::Session.id()).unwrap();
        button(&first, "debug.integration-install")
            .unwrap()
            .emit_clicked();
        settle();
        answer(&window, &localizer.text("ui-integration-confirm-install"));
        settle_until("install result", || {
            window_texts()
                .iter()
                .any(|t| t.contains(&localizer.text("ui-integration-result-installed")))
        });
        assert_eq!(
            std::fs::read(dir.join("extension.js")).unwrap(),
            SHIPPED_EXTENSION_JS
        );
        assert_eq!(
            std::fs::read(dir.join("metadata.json")).unwrap(),
            SHIPPED_METADATA
        );
        assert_eq!(shell.calls(), ["enable"]);
        stack.set_visible_child_name(SectionId::About.id());
        settle();
        let page = stack.child_by_name(SectionId::About.id()).unwrap();
        button(&page, "debug.integration-remove")
            .unwrap()
            .emit_clicked();
        settle();
        answer(&window, &localizer.text("ui-integration-confirm-remove"));
        settle_until("absent state", || {
            !dir.exists()
                && texts_of(&page).contains(&localizer.text("ui-integration-state-absent"))
        });
        assert!(!dir.exists(), "removal left extension files on disk");
        assert_eq!(shell.calls(), ["enable", "disable", "forget"]);
        assert!(texts_of(&page).contains(&localizer.text("ui-integration-state-absent")));
        window.close();
    });
}
