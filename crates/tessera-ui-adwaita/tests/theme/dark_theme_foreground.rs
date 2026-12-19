// SPDX-License-Identifier: GPL-3.0-or-later
//! A GTK theme that draws light text (`GTK_THEME=Adwaita:dark` names the theme `Adwaita` and leaves
//! the dark preference off) puts the dark palette on the window, so the footer and the search strip
//! do not stay light under a dark page.
//!
//! Run under the virtual display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test preferences_dark_theme_foreground`.

use crate::support::{
    collect_labels, descendants, looks, new_pages, section_stack, settle, wait_until,
};
use gtk4::prelude::*;

/// The provider leaves the display whatever the assertions do: the other tests read it.
struct Leaves(gtk4::gdk::Display, gtk4::CssProvider);

impl Drop for Leaves {
    fn drop(&mut self) {
        gtk4::style_context_remove_provider_for_display(&self.0, &self.1);
    }
}

/// From GTK 4.20 libadwaita's style manager writes the scheme it draws into
/// `gtk-interface-color-scheme`, an explicit answer that wins over the theme's text colour; a
/// process that draws only the plain look never carries it. The guard puts the default (no
/// scheme asked) back while the test runs and restores the previous value after it.
struct NoSchemeSignal(Option<gtk4::glib::Value>);

/// What the plain look reads its scheme from, for a failure message.
fn scheme_inputs() -> String {
    use tessera_ui_gtk_toolkit::preferences::style::scheme;
    let settings = gtk4::Settings::default().expect("settings");
    format!(
        "theme {:?}, GTK_THEME {:?}, prefer-dark {}, signal {:?}, light text {}",
        settings.gtk_theme_name(),
        std::env::var("GTK_THEME").ok(),
        settings.is_gtk_application_prefer_dark_theme(),
        scheme::color_scheme(&settings),
        scheme::theme_foreground_is_light(),
    )
}

impl NoSchemeSignal {
    const PROPERTY: &str = "gtk-interface-color-scheme";

    fn set() -> Self {
        let settings = gtk4::Settings::default().expect("settings");
        let Some(property) = settings.find_property(Self::PROPERTY) else {
            return Self(None);
        };
        let previous = settings.property_value(Self::PROPERTY);
        // `GTK_INTERFACE_COLOR_SCHEME_DEFAULT`
        let default = gtk4::glib::EnumClass::with_type(property.value_type())
            .expect("enum type")
            .to_value(1)
            .expect("default value");
        settings.set_property_from_value(Self::PROPERTY, &default);
        Self(Some(previous))
    }
}

/// Once loaded, libadwaita follows the session theme through its own stylesheet: under a theme
/// named dark (`Greybird-dark` on the XFCE VM) its style manager turns dark and every window,
/// the plain look's too, draws light text. The guard pins it light while the test runs and
/// restores the previous scheme after it.
struct LightAdwaita(Option<(gtk4::glib::Object, gtk4::glib::Value)>);

impl LightAdwaita {
    fn set() -> Self {
        let Some(manager) = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .and_then(|look| look.adw().style_manager().ok())
        else {
            return Self(None);
        };
        let previous = manager.property_value("color-scheme");
        let light = gtk4::glib::EnumClass::with_type(previous.type_())
            .and_then(|class| class.to_value_by_nick("force-light"))
            .expect("libadwaita names a force-light scheme");
        manager.set_property_from_value("color-scheme", &light);
        Self(Some((manager, previous)))
    }
}

impl Drop for LightAdwaita {
    fn drop(&mut self) {
        if let Some((manager, previous)) = self.0.take() {
            manager.set_property_from_value("color-scheme", &previous);
        }
    }
}

/// The tests read the scheme from the theme's text colour, so they need a theme that draws dark
/// text and does not name itself dark; the session's may not (`Greybird-dark` on the XFCE VM).
/// The guard pins GTK's built-in `Adwaita` and restores the session theme after the test.
struct LightTheme(gtk4::Settings, Option<gtk4::glib::GString>);

impl LightTheme {
    fn set() -> Self {
        let settings = gtk4::Settings::default().expect("settings");
        let previous = settings.gtk_theme_name();
        settings.set_gtk_theme_name(Some("Adwaita"));
        Self(settings, previous)
    }
}

impl Drop for LightTheme {
    fn drop(&mut self) {
        self.0.set_gtk_theme_name(self.1.as_deref());
    }
}

impl Drop for NoSchemeSignal {
    fn drop(&mut self) {
        if let (Some(previous), Some(settings)) = (self.0.take(), gtk4::Settings::default()) {
            settings.set_property_from_value(Self::PROPERTY, &previous);
        }
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_theme_with_light_text_gets_the_dark_palette_without_naming_itself_dark() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        // Loading libadwaita replaces the theme name, so the looks come before the theme is read.
        let looks = looks();
        let _theme = LightTheme::set();
        let settings = gtk4::Settings::default().expect("settings");
        assert!(!settings.is_gtk_application_prefer_dark_theme());
        assert!(
            !settings
                .gtk_theme_name()
                .is_some_and(|name| name.to_lowercase().contains("dark")),
            "the test needs a theme that does not name itself dark"
        );
        // Only the plain GTK look reads the scheme from the text colour of the theme; libadwaita
        // takes it from its style manager, which `light_dark.rs` drives.
        for (style, look) in looks.into_iter().filter(|(style, _)| *style == "gtk") {
            let _light = LightAdwaita::set();
            let _no_signal = NoSchemeSignal::set();
            let light = new_pages(look.clone()).id("fg-light").open();
            assert!(
                !light.window.has_css_class("tessera-dark"),
                "{style}: a dark-text theme is light ({})",
                scheme_inputs()
            );
            drop(light);

            let provider = gtk4::CssProvider::new();
            provider.load_from_string("window { color: #ffffff; }");
            let display = gtk4::gdk::Display::default().expect("display");
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_USER,
            );
            let _leaves = Leaves(display, provider);
            let dark = new_pages(look).id("fg-dark").open();
            assert!(
                dark.window.has_css_class("tessera-dark"),
                "{style}: a light-text theme gets the dark palette"
            );
        }
    });
}

/// The title of a card of the Layouts gallery stays readable on the fill the core declares for
/// the card, in the light and the dark scheme: the theme's text colour must not leave it faint.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_card_title_meets_wcag_in_both_schemes() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let display = gtk4::gdk::Display::default().expect("display");
        let dark_text = gtk4::CssProvider::new();
        dark_text.load_from_string("window { color: #ffffff; }");
        let fill = DrawnValues::DEFAULT.card.fill;
        for scheme in ["light", "dark"] {
            let _leaves = (scheme == "dark").then(|| {
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &dark_text,
                    gtk4::STYLE_PROVIDER_PRIORITY_USER,
                );
                Leaves(display.clone(), dark_text.clone())
            });
            // The plain GTK look takes its scheme from the text colour of the theme; libadwaita
            // takes it from its style manager, which `light_dark.rs` drives.
            for (style, look) in looks().into_iter().filter(|(style, _)| *style == "gtk") {
                let _theme = LightTheme::set();
                let _light = LightAdwaita::set();
                let _no_signal = NoSchemeSignal::set();
                let page = new_pages(look).id(&format!("card-{style}-{scheme}")).open();
                let stack = section_stack(page.window.upcast_ref());
                stack.set_visible_child_name("layouts");
                assert!(
                    wait_until(|| stack.is_mapped()),
                    "{style} {scheme}: layouts on screen"
                );
                settle();
                // The fill the window draws is the one of the scheme it shows.
                let drawn_dark = page.window.has_css_class("tessera-dark");
                assert_eq!(
                    drawn_dark,
                    scheme == "dark",
                    "{style} {scheme}: the window draws the scheme ({})",
                    scheme_inputs()
                );
                let fill = tessera_ui_tables::gtk::GnomeHig::resolve(
                    if drawn_dark { fill.dark } else { fill.light },
                    drawn_dark,
                );
                let background = [fill.red, fill.green, fill.blue];
                let layouts = stack.child_by_name("layouts").expect("the layouts page");
                let card = descendants(&layouts)
                    .into_iter()
                    .find(|widget| widget.has_css_class("tessera-drawn-card"))
                    .unwrap_or_else(|| panic!("{style} {scheme}: a card in the gallery"));
                let mut labels = Vec::new();
                collect_labels(&card, &mut labels);
                let title = labels
                    .iter()
                    .find(|label| label.is_mapped() && !label.text().is_empty())
                    .unwrap_or_else(|| panic!("{style} {scheme}: the card title"));
                let color = title.color();
                let measured = tessera_ui::wcag::contrast_ratio(
                    [color.red(), color.green(), color.blue()].map(|c| f64::from(c) * 255.0),
                    background.map(f64::from),
                );
                assert!(
                    measured >= tessera_ui::wcag::AA_NORMAL_TEXT_RATIO,
                    "{style} {scheme}: the card title is {measured:.2}:1 on {background:?}, needs {}:1",
                    tessera_ui::wcag::AA_NORMAL_TEXT_RATIO
                );
                drop(page);
            }
        }
    });
}
