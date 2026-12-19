// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD stylesheet and the HUD window's own timeout, size and text, driven through the
//! `GtkHud` and nothing else of the GTK interface.

use std::time::Duration;

use crate::support;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudSurface;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::hud::GtkHud;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hud_window_grows_with_the_message_text() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.Test.HudResize")
            .build();
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            tessera_ui::hud::HUD_TIMEOUT,
            &Localizer::with_locale("en"),
        );
        hud.place_within(crate::work_area());
        let surface_width =
            |hud: &GtkHud| hud.window().surface().map_or(0, |surface| surface.width());

        hud.set_timeout(Duration::from_millis(600));
        support::show_text(&hud, "Tall");
        support::settle_for(16, std::time::Duration::ZERO);
        let short_width = hud.window().default_width();
        support::wait_until_within(Duration::from_secs(2), || surface_width(&hud) >= 1);
        let short_surface = surface_width(&hud);

        let long = "Layout changed to Three columns, scope All outputs, and the \
                    arrangement is Independent per output";
        support::show_text(&hud, long);
        let requested_width = hud.window().default_width();
        support::wait_until_within(Duration::from_secs(2), || {
            surface_width(&hud) > short_surface
        });
        let long_surface = surface_width(&hud);

        assert!(
            requested_width > short_width,
            "the HUD window must request a wider frame: {short_width} -> {requested_width}"
        );
        assert!(
            long_surface > short_surface,
            "the HUD surface must grow with the text: {short_surface} -> {long_surface}"
        );
        assert!(hud.window().is_visible(), "the HUD stays on screen");
        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hud_widget_creation_and_timeout_configuration() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.Test.HudWidget")
            .build();
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_millis(600),
            &Localizer::with_locale("en"),
        );
        assert_eq!(hud.timeout(), Duration::from_millis(600));
        hud.set_timeout(Duration::from_millis(1000));
        assert_eq!(hud.timeout(), Duration::from_millis(1000));
    });
}

/// The HUD is built once the application has started up: GTK and whatever
/// toolkit the provider initializes on `startup` (libadwaita) are ready, and
/// the HUD's window does not exist yet when they initialize.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_is_created_after_the_toolkit_is_initialised() {
    gtk4::test_synced(|| {
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.Test.HudOrder")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let at_startup = std::rc::Rc::new(std::cell::RefCell::new(None));
        app.connect_startup({
            let at_startup = std::rc::Rc::clone(&at_startup);
            move |_| *at_startup.borrow_mut() = Some(gtk4::Window::list_toplevels())
        });

        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            tessera_ui::hud::HUD_TIMEOUT,
            &Localizer::with_locale("en"),
        );

        let toplevels = at_startup
            .borrow_mut()
            .take()
            .expect("the application started up before the HUD was built");
        assert!(
            !toplevels.contains(hud.window().upcast_ref()),
            "the HUD window is built after the toolkit initialized"
        );
        hud.destroy();
    });
}
