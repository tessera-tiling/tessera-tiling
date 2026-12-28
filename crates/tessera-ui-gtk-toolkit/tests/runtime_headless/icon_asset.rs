// SPDX-License-Identifier: GPL-3.0-or-later
use gtk4::gio::prelude::*;
use std::rc::Rc;

use tessera_ui::AppLifecycle;
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

/// The URI of an icon in the bundled resources: the prefix the crate's `gresource` declares.
fn bundled_icon_uri(name: &str) -> String {
    format!("resource:///app/tesseratiling/Tessera/icons/scalable/apps/{name}.svg")
}

/// Registers the production runtime, which installs its startup resources. GTK exports the
/// application on the session bus under its one id, so the runtime registers once per process
/// and stays for the whole GTK thread. Its tests start on a bus of their own: the installed
/// Tessera may hold the id on the bus of the desktop.
fn registered_runtime() {
    thread_local! {
        static RUNTIME: GtkRuntimeAdapter = {
            let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook));
            runtime.register().expect("the application registers");
            runtime
        };
    }
    RUNTIME.with(|_| {});
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn application_registers_window_icon_without_installation() {
    tessera_ui_test_support::test_support::test_env::private_session_bus(
        "application_registers_window_icon_without_installation",
    );
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        registered_runtime();
        let display = gtk4::gdk::Display::default().expect("display");
        let theme = gtk4::IconTheme::for_display(&display);
        let original_search_path = theme.search_path();
        theme.set_search_path(&[]);
        let icon = theme.lookup_icon(
            "tessera-window",
            &[],
            32,
            1,
            gtk4::TextDirection::None,
            gtk4::IconLookupFlags::empty(),
        );
        let uri = icon.file().expect("window icon file").uri();
        let refs: Vec<&std::path::Path> =
            original_search_path.iter().map(|p| p.as_path()).collect();
        theme.set_search_path(&refs);
        assert_eq!(uri.as_str(), bundled_icon_uri("tessera-window"));
    });
}

/// Every sidebar icon must resolve in the icon theme of the display; the ones
/// the application owns must come from its bundled resources, with no system
/// icon theme to lean on.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_section_icon_resolves_in_the_gtk_icon_theme() {
    tessera_ui_test_support::test_support::test_env::private_session_bus(
        "every_section_icon_resolves_in_the_gtk_icon_theme",
    );
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        registered_runtime();
        let display = gtk4::gdk::Display::default().expect("display");
        let theme = gtk4::IconTheme::for_display(&display);
        let lookup = |name: &str| {
            theme.lookup_icon(
                name,
                &[],
                16,
                1,
                gtk4::TextDirection::None,
                gtk4::IconLookupFlags::FORCE_SYMBOLIC,
            )
        };

        for section in tessera_ui::SectionId::all().iter().copied() {
            let name = section.icon_name();
            if name.starts_with(tessera_ui::APPLICATION_ID) {
                let original_search_path = theme.search_path();
                theme.set_search_path(&[]);
                let uri = lookup(name).file().map(|file| file.uri());
                let refs: Vec<&std::path::Path> =
                    original_search_path.iter().map(|p| p.as_path()).collect();
                theme.set_search_path(&refs);
                let expected = bundled_icon_uri(name);
                assert_eq!(
                    uri.as_deref(),
                    Some(expected.as_str()),
                    "{name} must ship in the bundled resources"
                );
            } else {
                assert!(
                    theme.has_icon(name),
                    "{name} is missing from the icon theme"
                );
            }
        }
    });
}
