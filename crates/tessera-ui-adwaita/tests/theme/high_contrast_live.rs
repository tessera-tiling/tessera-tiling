// SPDX-License-Identifier: GPL-3.0-or-later
//! A window open while its provider asks for more contrast draws its secondary text and its lines
//! stronger at once, and as before when the request ends.

use crate::support::{looks, new_pages};
use gtk4::prelude::*;
use tessera_ui::toolkit::names::Color;
use tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast;
use tessera_ui_tables::adwaita::Libadwaita;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_window_follows_the_contrast_of_its_provider() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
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
