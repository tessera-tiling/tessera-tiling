// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;
use std::sync::Mutex;

use gtk4::glib;
use gtk4::prelude::*;
use support::{find_stack, wait_until};
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::{PlainLook, PreferencesServices};

static CRITICALS: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_page_opens_without_a_critical() {
    gtk4::test_synced(|| {
        glib::log_set_writer_func(|level, fields| {
            if level == glib::LogLevel::Critical {
                let message = fields.iter().find(|field| field.key() == "MESSAGE");
                let text = message.and_then(|field| field.value_str());
                CRITICALS
                    .lock()
                    .expect("the list is not poisoned")
                    .push(text.unwrap_or_default().to_owned());
            }
            glib::log_writer_default(level, fields)
        });
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.pages_without_critical");
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let snapshot = model.clone();
        configure_application_with_look(
            &app,
            Rc::new(PlainLook),
            model.clone(),
            PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        app.activate_action("preferences", None);
        assert!(wait_until(|| app.windows().iter().any(|w| w.is_visible())));
        let window = app.windows().remove(0);
        let stack = find_stack(window.upcast_ref()).expect("the window holds the page stack");

        let mut found = Vec::new();
        for section in SectionId::all().iter().filter(|page| page.offered(&model)) {
            let action = preferences_page_action(*section);
            app.activate_action(&action, None);
            assert!(
                wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
                "{action} opens its page"
            );
            support::settle_layout();
            for text in CRITICALS
                .lock()
                .expect("the list is not poisoned")
                .drain(..)
            {
                found.push(format!("{}: {text}", section.id()));
            }
        }
        window.destroy();
        found.dedup();
        assert!(found.is_empty(), "GTK wrote critical lines: {found:#?}");
    });
}
