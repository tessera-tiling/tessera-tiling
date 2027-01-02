// SPDX-License-Identifier: GPL-3.0-or-later
//! Every appearance a symbol is drawn in: light, dark and high contrast, in both reading
//! directions. Shared with the libadwaita raster cases.
use tessera_ui::toolkit::names::ColorScheme;

/// Runs `check` once for each appearance, with the session set to it, then restores the session.
/// The window of a dark appearance also needs `dress`.
pub fn in_every_appearance(mut check: impl FnMut(ColorScheme, bool, bool)) {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for high_contrast in [false, true] {
            for rtl in [false, true] {
                gtk4::Widget::set_default_direction(if rtl {
                    gtk4::TextDirection::Rtl
                } else {
                    gtk4::TextDirection::Ltr
                });
                tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(high_contrast);
                check(scheme, high_contrast, rtl);
            }
        }
    }
    gtk4::Widget::set_default_direction(gtk4::TextDirection::Ltr);
    tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(false);
}

pub fn dress(window: &gtk4::Window, scheme: ColorScheme) {
    tessera_ui_gtk_toolkit::preferences::style::set_provider_dark(window, scheme.is_dark());
}

/// Puts GTK in the dark or the light variant of Greybird, the theme of the Xfce look.
pub fn greybird_scheme(dark: bool) {
    let settings = gtk4::Settings::default().expect("GTK settings");
    settings.set_gtk_application_prefer_dark_theme(dark);
    // Only a new theme name reloads the theme in the variant of the scheme.
    settings.set_gtk_theme_name(Some("Default"));
    settings.set_gtk_theme_name(Some("Greybird"));
}
