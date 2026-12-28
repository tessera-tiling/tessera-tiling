// SPDX-License-Identifier: GPL-3.0-or-later
//! A window open while its provider asks for more contrast draws its secondary text and its lines
//! stronger at once, and as before when the request ends.

use std::mem::DropGuard;

use crate::support::{adwaita_look, looks, new_pages};
use gtk4::gio;
use gtk4::prelude::*;
use tessera_ui::toolkit::names::Color;
use tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast;
use tessera_ui_tables::adwaita::Libadwaita;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_window_follows_the_contrast_of_its_provider() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        if !crate::support::libadwaita_or_unrun(
            "an_open_window_follows_the_contrast_of_its_provider",
        ) {
            return;
        }
        let display = gtk4::gdk::Display::default().expect("display");
        let roles = [Color::SecondaryText, Color::Separator, Color::Outline];
        let inks = gtk4::CssProvider::new();
        inks.load_from_string(
            &roles
                .iter()
                .enumerate()
                .map(|(n, role)| {
                    format!(
                        ".contrast-probe-{n} {{ color: {}; }}\n",
                        Libadwaita.color(*role)
                    )
                })
                .collect::<String>(),
        );
        gtk4::style_context_add_provider_for_display(
            &display,
            &inks,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
        for (style, look) in looks() {
            let page = new_pages(look).id("high-contrast").open();
            let probes = [0, 1, 2].map(|n| {
                let probe = gtk4::Label::new(None);
                probe.add_css_class(&format!("contrast-probe-{n}"));
                probe.set_parent(&page.window);
                probe
            });
            let shares = || {
                probes.each_ref().map(|probe| {
                    let share = probe.color().alpha() / page.window.color().alpha();
                    (share * 100.0).round() as i32
                })
            };
            set_provider_high_contrast(false);
            assert_eq!(shares(), [66, 15, 12], "{style}: no request");
            set_provider_high_contrast(true);
            assert_eq!(shares(), [90, 50, 50], "{style}: more contrast");
            set_provider_high_contrast(false);
            assert_eq!(shares(), [66, 15, 12], "{style}: the request ended");
            for probe in probes {
                probe.unparent();
            }
        }
        gtk4::style_context_remove_provider_for_display(&display, &inks);
    });
}

/// The "High contrast" switch of the GNOME accessibility settings, turned on and off while the
/// window is open. The desktop gets its own value back, also when the test fails.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_window_follows_the_high_contrast_switch_of_gnome() {
    const TEST: &str = "an_open_window_follows_the_high_contrast_switch_of_gnome";
    const KEY: &str = "high-contrast";
    if !(crate::support::test_env::require_profile(TEST, &["gnome-wayland"])
        && crate::support::libadwaita_or_unrun(TEST))
    {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let desktop = gio::Settings::new("org.gnome.desktop.a11y.interface");
        let original = desktop.user_value(KEY);
        let desktop = DropGuard::new(desktop, move |desktop| {
            if let Some(value) = original {
                desktop
                    .set_value(KEY, &value)
                    .expect("restore high contrast override");
            } else {
                desktop.reset(KEY);
            }
            gio::Settings::sync();
        });
        desktop.set_boolean(KEY, false).expect("switch off");
        gio::Settings::sync();
        let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("libadwaita look is available");
        tessera_ui_adwaita::runtime::start(
            &look.adw(),
            tessera_ui::color_scheme::SchemeChoice::System,
            &crate::support::NoPortal("Adwaita"),
        )
        .expect("libadwaita starts");
        let page = new_pages(adwaita_look()).id("high-contrast-switch").open();
        let display = gtk4::gdk::Display::default().expect("display");
        let inks = gtk4::CssProvider::new();
        inks.load_from_string(&format!(
            ".contrast-probe-secondary {{ color: {}; }}",
            Libadwaita.color(Color::SecondaryText)
        ));
        gtk4::style_context_add_provider_for_display(
            &display,
            &inks,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
        let _inks = DropGuard::new(inks, |inks| {
            gtk4::style_context_remove_provider_for_display(&display, &inks);
        });
        let probe = gtk4::Label::new(None);
        probe.add_css_class("contrast-probe-secondary");
        probe.set_parent(&page.window);
        let probe = DropGuard::new(probe, |probe| probe.unparent());
        let share = || {
            let share = probe.color().alpha() / page.window.color().alpha();
            (share * 100.0).round() as i32
        };
        crate::support::settle_until("the initial secondary text", || share() == 66);
        desktop.set_boolean(KEY, true).expect("switch on");
        gio::Settings::sync();
        crate::support::settle_until("the stronger secondary text", || share() == 90);
        desktop.set_boolean(KEY, false).expect("switch off");
        gio::Settings::sync();
        crate::support::settle_until("the secondary text of before", || share() == 66);
    });
}
