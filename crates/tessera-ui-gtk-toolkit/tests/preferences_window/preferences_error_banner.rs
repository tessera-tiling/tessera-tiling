// SPDX-License-Identifier: GPL-3.0-or-later
//! The not-saved banner of the plain GTK look is a highlighted notice inside the content,
//! under the title, clear of the sidebar and its footer, with "Try again" at its end.
//! Needs a live GTK display with a renderer.

use std::rc::Rc;

use gtk4::prelude::*;

use crate::support::error_banner::{
    application, assert_banner_aligned_with_groups, assert_banner_holds_its_text,
    assert_banner_in_content, assert_banner_is_filled_with_surface, assert_banner_is_highlighted,
    capture, window_with_failed_save,
};
use tessera_ui_gtk_toolkit::preferences::PlainLook;

const WIDTH: i32 = 1280;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_banner_is_a_notice_inside_the_content_at_1280_px() {
    gtk4::test_synced(|| {
        let app = application("gtk-content");
        let window = window_with_failed_save(&app, Rc::new(PlainLook), WIDTH);
        assert_banner_in_content(&window);
        assert_banner_holds_its_text(&window);
        assert_banner_aligned_with_groups(&window, 12.0);
        window.destroy();
    });
}

#[allow(deprecated)] // the theme's named colours have no other lookup before GTK 4.16
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_banner_is_highlighted_with_the_danger_colour_at_1280_px() {
    gtk4::test_synced(|| {
        let app = application("gtk-highlight");
        // Themes without libadwaita (XFCE) do not define `card_bg_color`; the card colour is the
        // one the look names, so give it a value for the test to read back.
        let provider = gtk4::CssProvider::new();
        provider.load_from_string("@define-color card_bg_color rgb(250, 250, 250);");
        gtk4::style_context_add_provider_for_display(
            &gtk4::gdk::Display::default().expect("a display"),
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_FALLBACK,
        );
        let window = window_with_failed_save(&app, Rc::new(PlainLook), WIDTH);
        let style = window.style_context();
        let named = |name: &str| {
            style
                .lookup_color(name)
                .unwrap_or_else(|| panic!("the theme defines {name}"))
        };
        let hex = |r: f32, g: f32, b: f32| {
            format!(
                "#{:02x}{:02x}{:02x}",
                (r * 255.0).round() as u8,
                (g * 255.0).round() as u8,
                (b * 255.0).round() as u8
            )
        };
        let danger = tessera_ui::accent::to_hex(
            tessera_ui::toolkit::names::Color::Danger
                .srgb(window.has_css_class(tessera_ui_tables::gtk::DARK_CLASS)),
        );
        // The fill is the theme's card colour: the failure pair's background is `card`.
        let card = named("card_bg_color");
        let fill = [hex(card.red(), card.green(), card.blue())];
        assert_banner_is_highlighted(&window, &[danger.as_str()]);
        assert_banner_is_filled_with_surface(
            &window,
            &fill.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        capture(&window, "gtk-pt-BR-1-estado-erro-ao-salvar-1280");
        window.destroy();
    });
}

#[test]
#[ignore = "needs a GTK display for the rendered failure glyph"]
fn failure_icon_contrast_in_both_schemes() {
    gtk4::test_synced(|| {
        let app = application("gtk-contrast");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let original = settings.is_gtk_application_prefer_dark_theme();
        let theme = settings.gtk_theme_name();
        let window = window_with_failed_save(&app, Rc::new(PlainLook), WIDTH);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for dark in [false, true] {
                settings.set_gtk_application_prefer_dark_theme(dark);
                tessera_ui_linux_test_support::gtk::error_banner::assert_icon_contrast(&window);
            }
            settings.set_gtk_application_prefer_dark_theme(false);
            for name in ["Greybird", "Greybird-dark"] {
                settings.set_gtk_theme_name(Some(name));
                tessera_ui_linux_test_support::gtk::error_banner::assert_icon_contrast(&window);
            }
            let _contrast = std::mem::DropGuard::new((), |()| {
                tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(false);
            });
            tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(true);
            for dark in [false, true] {
                settings.set_gtk_theme_name(Some(if dark { "Greybird-dark" } else { "Greybird" }));
                tessera_ui_linux_test_support::gtk::error_banner::assert_icon_contrast(&window);
            }
        }));
        settings.set_gtk_theme_name(theme.as_deref());
        settings.set_gtk_application_prefer_dark_theme(original);
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
        window.destroy();
    });
}

#[test]
#[ignore = "needs a GTK display and AT-SPI"]
fn native_failure_announcements() {
    gtk4::test_synced(|| {
        let app = application("gtk-live");
        tessera_ui_linux_test_support::gtk::error_banner::native_failure_announcements(
            &app,
            Rc::new(PlainLook),
        );
    });
}
