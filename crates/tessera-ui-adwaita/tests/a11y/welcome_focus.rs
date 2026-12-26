// SPDX-License-Identifier: GPL-3.0-or-later
//! Walk the real Welcome surface with the accessibility client in a separate process.
use crate::support;
use gtk4::prelude::*;
use std::{process::Command, rc::Rc, time::Duration};
use tessera_ui::{preferences::Welcome, view_model::UiModel};
use tessera_ui_gtk_toolkit::{PreferencesServices, configure_application_with_look};

#[test]
#[ignore = "private desktop with keyboard injection and AT-SPI"]
fn welcome_tab_cycle() {
    let Ok(provider) = std::env::var("TESSERA_WELCOME_LOOK") else {
        support::test_env::skip(
            "welcome_tab_cycle",
            "TESSERA_WELCOME_LOOK names no look: gtk or adwaita, on a private desktop",
        );
        return;
    };
    support::synced(move || {
        use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
        let look: Rc<dyn GtkLook> = match provider.as_str() {
            "gtk" => Rc::new(PlainLook),
            "adwaita" => support::adwaita_look(),
            _ => panic!("unknown Welcome look: {provider}"),
        };
        let app = support::application("app.tesseratiling.test.WelcomeFocus");
        let mut model = UiModel::for_locale("en").preferences;
        model.welcome = Some(Welcome {
            can_arrange: true,
            needs_permission: false,
            start_at_login: Some(true),
        });
        let snapshot = model.clone();
        configure_application_with_look(
            &app,
            look,
            model,
            PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        app.activate_action("preferences", None);
        assert!(support::wait_until(|| app.windows().len() == 1));
        let window = &app.windows()[0];
        window.present();
        let mut reader = Command::new("timeout")
            .args(["35s", "python3", "-c", include_str!("welcome_focus.py")])
            .arg(std::process::id().to_string())
            .spawn()
            .expect("start the accessibility client");
        let mut status = None;
        support::wait_until_within(Duration::from_secs(40), || {
            status = reader.try_wait().expect("accessibility client");
            status.is_some()
        });
        let status = status.expect("the accessibility client ends within its own 35 seconds");
        window.destroy();
        assert!(status.success(), "{provider} Welcome walk: {status}");
    });
}
