// SPDX-License-Identifier: GPL-3.0-or-later
//! The colour scheme of the Adwaita look under XFCE: the local fallback read before `adw_init`
//! (theme name, then background) and the two live reads of the theme.

use std::cell::Cell;

use gtk4::prelude::*;

use tessera_ui::ColorScheme;
use tessera_ui_adwaita::platform::color_scheme::{ColorSchemeSource, SystemSource, local_from};
use tessera_ui_linux_test_support::adwaita::{libadwaita_or_unrun, widget_suite_look};

use crate::support::{DISPLAY_PROFILES, test_env};

struct Fake {
    portal: Option<ColorScheme>,
    name: &'static str,
    background: Option<[f32; 3]>,
    background_read: Cell<bool>,
}

impl ColorSchemeSource for Fake {
    fn portal(&self) -> Option<ColorScheme> {
        self.portal
    }
    fn theme_name(&self) -> String {
        self.name.to_owned()
    }
    fn background(&self) -> Option<[f32; 3]> {
        self.background_read.set(true);
        self.background
    }
}

fn fake(portal: Option<ColorScheme>, name: &'static str, bg: Option<[f32; 3]>) -> Fake {
    Fake {
        portal,
        name,
        background: bg,
        background_read: Cell::new(false),
    }
}

const LIGHT_BG: [f32; 3] = [0.980, 0.980, 0.984]; // rgb(250,250,251)
const DARK_BG: [f32; 3] = [0.173, 0.173, 0.173]; // rgb(44,44,44)

#[test]
fn without_a_portal_preference_a_dark_theme_name_selects_dark() {
    for name in ["Greybird-dark", "Adwaita-Dark", "Colloid-Teal-Dark"] {
        assert_eq!(
            local_from(&fake(None, name, Some(DARK_BG))),
            ColorScheme::Dark,
            "{name}"
        );
    }
}

#[test]
fn adw_gtk3_dark_is_dark_by_name_although_its_background_reads_light() {
    let source = fake(None, "adw-gtk3-dark", Some(LIGHT_BG));
    assert_eq!(local_from(&source), ColorScheme::Dark);
    assert!(!source.background_read.get());
}

#[test]
fn without_a_portal_preference_a_dark_theme_background_selects_dark() {
    let source = fake(None, "Neutral", Some(DARK_BG));
    assert_eq!(local_from(&source), ColorScheme::Dark);
    assert!(source.background_read.get());

    let threshold_dark = fake(None, "Custom", Some([0.537, 0.537, 0.537]));
    assert_eq!(local_from(&threshold_dark), ColorScheme::Dark);
    assert!(threshold_dark.background_read.get());

    assert_eq!(
        local_from(&fake(None, "Neutral", Some([1.0, 0.0, 0.0]))),
        ColorScheme::Dark
    );
    assert_eq!(
        local_from(&fake(None, "Neutral", Some([0.0, 0.0, 1.0]))),
        ColorScheme::Dark
    );
}

#[test]
fn a_light_theme_selects_light() {
    for name in ["Greybird", "Adwaita", "adw-gtk3"] {
        assert_eq!(
            local_from(&fake(None, name, Some(LIGHT_BG))),
            ColorScheme::Light,
            "{name}"
        );
    }
    assert_eq!(
        local_from(&fake(None, "Neutral", Some(LIGHT_BG))),
        ColorScheme::Light
    );
    assert_eq!(
        local_from(&fake(None, "Neutral", Some([0.0, 1.0, 0.0]))),
        ColorScheme::Light
    );
    assert_eq!(
        local_from(&fake(None, "Neutral", Some([0.538, 0.538, 0.538]))),
        ColorScheme::Light
    );
    assert_eq!(local_from(&fake(None, "Neutral", None)), ColorScheme::Light);
    assert_eq!(local_from(&fake(None, "", None)), ColorScheme::Light);
}

#[test]
fn theme_background_uses_linear_srgb_luminance() {
    assert_eq!(
        local_from(&fake(None, "Neutral", Some([0.5, 0.5, 0.5]))),
        ColorScheme::Dark
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_theme_is_read_before_libadwaita_replaces_it() {
    if !test_env::require_profile(
        "the_theme_is_read_before_libadwaita_replaces_it",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        if !libadwaita_or_unrun("the_theme_is_read_before_libadwaita_replaces_it") {
            return;
        }
        let adw = widget_suite_look().expect("libadwaita look").adw();
        let settings = gtk4::Settings::default().expect("GTK settings are available");
        // The settings are the process's: the tests after this one read the theme it found.
        struct Restore(gtk4::Settings, Option<gtk4::glib::GString>);
        impl Drop for Restore {
            fn drop(&mut self) {
                self.0.set_gtk_theme_name(self.1.as_deref());
            }
        }
        let _restore = Restore(settings.clone(), settings.gtk_theme_name());
        settings.set_gtk_theme_name(Some("Greybird-dark"));

        struct LiveTheme;
        impl ColorSchemeSource for LiveTheme {
            fn portal(&self) -> Option<ColorScheme> {
                None
            }
            fn theme_name(&self) -> String {
                gtk4::Settings::default()
                    .and_then(|settings| settings.gtk_theme_name())
                    .map(|name| name.to_string())
                    .unwrap_or_default()
            }
            fn background(&self) -> Option<[f32; 3]> {
                None
            }
        }

        tessera_ui_adwaita::runtime::start(
            &adw,
            tessera_ui::color_scheme::SchemeChoice::System,
            &LiveTheme,
        )
        .expect("libadwaita starts");
        let scheme = adw
            .style_manager()
            .expect("a style manager")
            .property_value("color-scheme");
        let applied =
            gtk4::glib::EnumValue::from_value(&scheme).map(|(_, value)| value.nick().to_owned());
        assert_eq!(applied.as_deref(), Some("force-dark"));
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn reading_background_destroys_its_temporary_window() {
    if !test_env::require_profile(
        "reading_background_destroys_its_temporary_window",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let before = gtk4::Window::list_toplevels().len();
        let _ = SystemSource(tessera_i18n::FALLBACK_LOCALE).background();
        let after = gtk4::Window::list_toplevels().len();
        assert_eq!(
            after, before,
            "background() must not leave a temporary window in list_toplevels"
        );
    });
}
