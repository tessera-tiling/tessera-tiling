// SPDX-License-Identifier: GPL-3.0-or-later
//! A real pointer click on the accent swatch opens GTK's colour dialog, and choosing a colour
//! in it reaches the file.
//!
//! The GTK row is a `ColorDialogButton`; this clicks it with xdotool over a session, clicks a
//! palette swatch of the dialog it opens and confirms with Return, then reads the YAML the pick
//! left on disk. Needs a display, a window manager and xdotool:
//! `cargo test -p tessera-app --test lifecycle accent_swatch -- --ignored`.
// linux-only: needs gtk4 and zbus, Linux-only dependencies

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_app::wiring::{preferences_model, preferences_on_change};
use tessera_settings::NotificationStyle;
use tessera_ui::notification::{NotificationStrategy, Notifier};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::{PlainLook, PreferencesServices};

#[allow(unused_imports)]
use crate::common;

use crate::support;

use crate::gtk_loop::settle_until;
use common::Silent;

#[test]
#[ignore = "needs the all profile: a display, a window manager and xdotool"]
fn a_real_click_on_the_accent_swatch_opens_the_dialog_and_a_pick_is_written() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let fx =
            common::fixture("layouts: [tall]\naccent-follow: false\naccent-color: '#336699'\n");
        let config_path = fx.config.clone();
        let session = Rc::new(RefCell::new(fx.session));
        let notifier = Notifier::with_strategies(
            NotificationStyle::Hud,
            Rc::new(Silent) as Rc<dyn NotificationStrategy>,
            Rc::new(Silent) as Rc<dyn NotificationStrategy>,
        );
        let on_change = preferences_on_change(
            Rc::clone(&session),
            Rc::default(),
            Rc::new(RefCell::new(notifier)),
            Rc::new(Cell::new("en")),
            tessera_i18n::LocaleEnv::default(),
        );
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.test.AccentSwatchClick")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gtk4::gio::Cancellable>)
            .expect("the test application registers");
        let snapshot: Rc<dyn Fn() -> tessera_ui::PreferencesModel> = {
            let session = Rc::clone(&session);
            Rc::new(move || preferences_model(&session.borrow()))
        };
        configure_application_with_look(
            &app,
            Rc::new(PlainLook),
            snapshot(),
            PreferencesServices::new(Rc::clone(&snapshot), Rc::new(on_change)),
        );
        app.activate_action("preferences", None);
        settle_until("the window to open", || app.windows().len() == 1);
        let window = app.windows()[0].clone();
        window.present();
        window.set_default_size(1280, 900);
        settle_until("the window to take the wide layout", || {
            window.width()
                > tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width() as i32
        });
        // The swatch is on the Application page: until its sidebar row is activated the page is
        // not mapped and the swatch has no size, so nothing can hit it.
        let row = support::find_widget(window.upcast_ref(), &|w| {
            w.is::<gtk4::ListBoxRow>() && w.widget_name() == "application"
        })
        .expect("the sidebar has the Application row");
        row.activate();
        let swatch = support::find_widget(window.upcast_ref(), &|w| {
            w.widget_name() == "application.accent-color"
        })
        .expect("the Application page has the accent swatch");
        assert!(swatch.is::<gtk4::ColorDialogButton>(), "{swatch:?}");
        let before = std::fs::read_to_string(&config_path).unwrap_or_default();
        // The row may sit below the fold: focus scrolls it into view, as a reader tabbing would.
        swatch.grab_focus();
        settle_until("the swatch to scroll into view", || {
            swatch.compute_bounds(&window).is_some_and(|bounds| {
                bounds.y() >= 0.0 && bounds.y() + bounds.height() <= window.height() as f32
            })
        });
        support::click_widget(&window, &swatch);
        let dialog = {
            let mut found = None;
            settle_until("the colour dialog to open", || {
                found = gtk4::Window::list_toplevels()
                    .into_iter()
                    .filter_map(|w| w.downcast::<gtk4::Window>().ok())
                    .find(|w| *w != window.clone().upcast::<gtk4::Window>() && w.is_visible());
                found.is_some()
            });
            found.expect("the click opened a second window")
        };
        let palette = support::find_widget(dialog.upcast_ref(), &|w| {
            w.css_name() == "colorswatch" && !w.has_css_class("add-custom")
        })
        .expect("the colour dialog offers a palette swatch");
        support::click_widget(&dialog, &palette);
        // The dialog's own accept button, clicked as a pointer would: a key press goes to
        // whatever holds the keyboard, not necessarily the dialog.
        let accept = support::find_widget(dialog.upcast_ref(), &|w| {
            w.is::<gtk4::Button>() && w.has_css_class("suggested-action")
        })
        .expect("the colour dialog has its accept button");
        support::click_widget(&dialog, &accept);
        settle_until("the pick to reach the configuration file", || {
            std::fs::read_to_string(&config_path).unwrap_or_default() != before
        });
        let after = std::fs::read_to_string(&config_path).unwrap_or_default();
        assert!(
            after.contains("accent-color:") && !after.contains("#336699"),
            "{after}"
        );
        window.destroy();
    });
}
