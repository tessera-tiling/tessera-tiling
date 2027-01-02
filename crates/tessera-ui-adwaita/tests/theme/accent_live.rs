// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout previews of an open window take the accent chosen in the GNOME settings. The change
//! travels through GSettings, the portal and the libadwaita style manager, without a fake source.

use std::mem::DropGuard;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_ui::accent::{accent_fill, raw_accent_in_force};
use tessera_ui_linux_test_support::gtk::behavior::AccentWindow;
use tessera_ui_test_support::conformance::RealizedAccent;

/// The desktop gets its own accent back, also when the test fails.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_window_follows_the_accent_of_gnome() {
    const TEST: &str = "an_open_window_follows_the_accent_of_gnome";
    const KEY: &str = "accent-color";
    if !(crate::support::test_env::require_profile(TEST, &["gnome-wayland"])
        && crate::support::libadwaita_or_unrun(TEST))
    {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let desktop = gio::Settings::new("org.gnome.desktop.interface");
        let original = desktop.user_value(KEY);
        let desktop = DropGuard::new(desktop, move |desktop| {
            if let Some(value) = original {
                desktop
                    .set_value(KEY, &value)
                    .expect("restore the accent of the desktop");
            } else {
                desktop.reset(KEY);
            }
            gio::Settings::sync();
        });
        let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("libadwaita look is available");
        tessera_ui_adwaita::runtime::start(
            &look.adw(),
            tessera_ui::color_scheme::SchemeChoice::System,
            &crate::support::NoPortal("Adwaita"),
        )
        .expect("libadwaita starts");
        // The colours libadwaita gives the names of the setting.
        let choose = |name: &str, accent: [u8; 3]| {
            desktop.set_string(KEY, name).expect("choose the accent");
            gio::Settings::sync();
            crate::support::settle_until(&format!("the {name} accent of GNOME"), || {
                raw_accent_in_force(false) == Some(accent)
            });
            accent_fill(accent).0
        };
        let mut before = choose("blue", [0x35, 0x84, 0xe4]);
        let mut window = AccentWindow::new(crate::support::adwaita_look());
        window.open();
        window.settle();
        assert!(window.preview_paints(before), "the previews open in blue");
        for (name, accent) in [
            ("orange", [0xed, 0x5b, 0x00]),
            ("green", [0x3a, 0x94, 0x4a]),
        ] {
            let after = choose(name, accent);
            window.settle();
            assert!(window.preview_paints(after), "the previews turn {name}");
            assert!(
                !window.preview_paints(before),
                "a preview keeps the accent before {name}"
            );
            before = after;
        }
        window.close();
    });
}
