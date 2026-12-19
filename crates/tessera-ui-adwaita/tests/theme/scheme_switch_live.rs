// SPDX-License-Identifier: GPL-3.0-or-later
//! A window open while its provider flips the scheme dark -> light follows the provider, even
//! when the text colour a fresh window probes still belongs to the previous scheme, and a later
//! GTK settings notify does not take the answer back.
//!
//! Run under the virtual display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test scheme_switch_live`.

use crate::support::{looks, new_pages};
use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::set_provider_dark;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_provider_scheme_wins_over_a_stale_probe_and_later_settings_notifies() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let display = gtk4::gdk::Display::default().expect("display");
        let settings = gtk4::Settings::default().expect("settings");
        // The previous (dark) scheme's light text, still what a fresh window reads.
        let stale = gtk4::CssProvider::new();
        stale.load_from_string("window { color: #ffffff; }");
        gtk4::style_context_add_provider_for_display(
            &display,
            &stale,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
        for (style, look) in looks() {
            let page = new_pages(look).id("scheme-switch").open();
            set_provider_dark(&page.window, true);
            assert!(page.window.has_css_class("tessera-dark"), "{style}: dark");
            set_provider_dark(&page.window, false);
            assert!(
                !page.window.has_css_class("tessera-dark"),
                "{style}: light after dark, whatever the probe says"
            );
            settings.set_gtk_application_prefer_dark_theme(true);
            settings.set_gtk_application_prefer_dark_theme(false);
            assert!(
                !page.window.has_css_class("tessera-dark"),
                "{style}: a settings notify does not override the provider"
            );
            set_provider_dark(&page.window, true);
            assert!(
                page.window.has_css_class("tessera-dark"),
                "{style}: dark again"
            );
        }
        gtk4::style_context_remove_provider_for_display(&display, &stale);
    });
}
