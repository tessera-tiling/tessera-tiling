// SPDX-License-Identifier: GPL-3.0-or-later
//! The dark scheme of the window: the GTK settings it follows, the provider override and the
//! install of the stylesheet.

use std::cell::{Cell, OnceCell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use gtk4::prelude::*;
use tessera_ui::color_scheme::{EffectiveScheme, SchemeChoice};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::{Color, ColorScheme};
use tessera_ui::{EnvironmentAppearance, classify_color_scheme};

use super::palette::Palette;
use super::{WINDOW_CLASS, stylesheet};
use tessera_ui_tables::gtk::DARK_CLASS;

pub static INSTALLED: AtomicBool = AtomicBool::new(false);
pub static FORCED_DARK: AtomicBool = AtomicBool::new(false);

/// The scheme the user chose, as [`SchemeChoice::code`]; `System` until a window installs one.
pub static CHOICE: AtomicU8 = AtomicU8::new(0);

thread_local! {
    // The factory and the window share the default display and its application-wide choice.
    static FALLBACK: OnceCell<gtk4::CssProvider> = const { OnceCell::new() };
    static FALLBACK_DARK: Cell<bool> = const { Cell::new(false) };
}

/// A new peer factory must not shadow a window's dark colours with another light provider.
pub(crate) fn install_fallback(display: &gtk4::gdk::Display) {
    FALLBACK.with(|slot| {
        slot.get_or_init(|| {
            let provider = gtk4::CssProvider::new();
            provider.load_from_string(&fallback_theme_colors());
            gtk4::style_context_add_provider_for_display(
                display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_FALLBACK,
            );
            provider
        });
    });
}

/// GTK resolves named colours through the provider, outside the window's class selectors.
/// Keep the aliases below the theme so that native names always win.
fn sync_fallback(dark: bool) {
    if FALLBACK_DARK.replace(dark) != dark {
        reload_fallback();
    }
}

fn reload_fallback() {
    FALLBACK.with(|slot| {
        if let Some(provider) = slot.get() {
            provider.load_from_string(&fallback_theme_colors());
        }
    });
}

fn fallback_action(dark: bool) -> ([u8; 3], [u8; 3]) {
    tessera_ui::accent::AccentPaint::new(Color::Accent.srgb(dark), dark, Color::Card.srgb(dark))
        .action(true)
}

/// What the fallback defines for an accent name: a lookup that answers this found no theme colour.
pub(crate) fn fallback_accent(name: &str) -> Option<[u8; 3]> {
    let dark = FALLBACK_DARK.get();
    match name {
        "accent_bg_color" => Some(fallback_action(dark).0),
        "accent_color" => Some(Color::Focus.srgb(dark)),
        _ => None,
    }
}

/// The missing names of plain GTK themes, in the resolved scheme of the preferences window. A theme
/// against that scheme keeps its own surfaces.
pub fn fallback_theme_colors() -> String {
    let dark = FALLBACK_DARK.get();
    let (fill, ink) = fallback_action(dark);
    let hex = |role: Color| tessera_ui::accent::to_hex(role.srgb(dark));
    let window = super::legible_accent::theme(Color::WindowBackground, dark);
    let [window_bg, view_bg, card_bg] =
        tessera_ui_tables::gtk::accent_rules::fallback_surfaces(window, dark);
    format!(
        "\
@define-color window_fg_color @theme_fg_color;
@define-color window_bg_color {window_bg};
@define-color view_bg_color {view_bg};
@define-color sidebar_bg_color {sidebar_bg};
@define-color card_bg_color {card_bg};
@define-color accent_bg_color {accent_bg};
@define-color accent_fg_color {accent_fg};
@define-color accent_color {accent};
@define-color error_color {error};
@define-color warning_color {warning};
@define-color success_color {success};
@define-color destructive_fg_color {destructive_fg};
@define-color theme_selected_fg_color {on_selection};
",
        sidebar_bg = hex(Color::Sidebar),
        accent_bg = tessera_ui::accent::to_hex(fill),
        accent_fg = tessera_ui::accent::to_hex(ink),
        accent = hex(Color::Focus),
        error = hex(Color::Danger),
        warning = hex(Color::Warning),
        success = hex(Color::Success),
        destructive_fg = hex(Color::OnDanger),
        on_selection = tessera_ui::accent::to_hex(ink),
    )
}

/// The class a provider puts on the window while its own dark scheme is on (libadwaita's style
/// manager, which sets neither `gtk-application-prefer-dark-theme` nor a dark theme name).
pub const PROVIDER_DARK_CLASS: &str = "tessera-provider-dark";

/// `gtk-interface-color-scheme` (GTK 4.20+); values 2 and 3 request dark and light.
pub const COLOR_SCHEME: &str = "gtk-interface-color-scheme";

pub fn color_scheme(settings: &gtk4::Settings) -> Option<EffectiveScheme> {
    settings.find_property(COLOR_SCHEME)?;
    let value = settings.property_value(COLOR_SCHEME);
    // shortcut: reads the enum by number, no gtk4-rs v4_20 binding yet; upgrade with the feature.
    gtk4::glib::EnumValue::from_value(&value)
        .and_then(|(_, value)| scheme_from_gtk_value(value.value()))
}

/// `GtkInterfaceColorScheme` values: no preference, and dark.
const SCHEME_DEFAULT: i32 = 1;
const SCHEME_DARK: i32 = 2;

fn set_color_scheme(settings: &gtk4::Settings, value: i32) {
    let Some(property) = settings.find_property(COLOR_SCHEME) else {
        return;
    };
    if let Some(value) = gtk4::glib::EnumClass::with_type(property.value_type())
        .and_then(|class| class.to_value(value))
    {
        settings.set_property_from_value(COLOR_SCHEME, &value);
    }
}

pub fn scheme_from_gtk_value(value: i32) -> Option<EffectiveScheme> {
    match value {
        2 => Some(EffectiveScheme::Dark),
        3 => Some(EffectiveScheme::Light),
        _ => None,
    }
}

/// The scheme of the theme GTK draws: `GTK_THEME` (`name[:variant]`) replaces the theme name
/// the settings carry, as it does for GTK itself, whose `gtk-theme-name` property keeps the
/// desktop's value while the environment overrides the theme.
pub fn theme_scheme(environment: Option<&str>, property: Option<&str>) -> ColorScheme {
    let name = environment.filter(|name| !name.is_empty()).or(property);
    // GTK draws its dark high-contrast variant for this name, which does not say "dark".
    if name == Some("HighContrastInverse") {
        return ColorScheme::Dark;
    }
    classify_color_scheme(name, None)
}

pub fn settings_theme_scheme(settings: &gtk4::Settings) -> ColorScheme {
    theme_scheme(
        std::env::var("GTK_THEME").ok().as_deref(),
        settings.gtk_theme_name().as_deref(),
    )
}

/// Whether GTK's fallback settings request dark: the preference or a theme named dark.
pub fn settings_are_dark(settings: &gtk4::Settings) -> bool {
    settings.is_gtk_application_prefer_dark_theme()
        || settings_theme_scheme(settings) == ColorScheme::Dark
}

/// Host desktop [`EnvironmentAppearance`] backed by GTK 4 [`gtk4::Settings`].
#[derive(Clone, Copy, Debug, Default)]
pub struct GtkEnvironmentAppearance;

impl EnvironmentAppearance for GtkEnvironmentAppearance {
    fn color_scheme(&self) -> ColorScheme {
        if !gtk4::is_initialized_main_thread() {
            return ColorScheme::Light;
        }
        let Some(settings) = gtk4::Settings::default() else {
            return ColorScheme::Light;
        };
        if let Some(scheme) = color_scheme(&settings) {
            return match scheme {
                EffectiveScheme::Dark => ColorScheme::Dark,
                EffectiveScheme::Light => ColorScheme::Light,
            };
        }
        if settings.is_gtk_application_prefer_dark_theme() {
            return ColorScheme::Dark;
        }
        settings_theme_scheme(&settings)
    }

    fn prefers_reduced_motion(&self) -> bool {
        if !gtk4::is_initialized_main_thread() {
            return false;
        }
        let Some(settings) = gtk4::Settings::default() else {
            return false;
        };
        if !settings.is_gtk_enable_animations() {
            return true;
        }
        settings
            .find_property("gtk-interface-reduced-motion")
            .and_then(|_| {
                gtk4::glib::EnumValue::from_value(
                    &settings.property_value("gtk-interface-reduced-motion"),
                )
                .map(|(_, value)| value.nick() == "reduce")
            })
            .unwrap_or(false)
    }

    fn prefers_high_contrast(&self) -> bool {
        if super::contrast::PROVIDER.get() {
            return true;
        }
        if !gtk4::is_initialized_main_thread() {
            return false;
        }
        let Some(settings) = gtk4::Settings::default() else {
            return false;
        };
        settings
            .gtk_theme_name()
            .is_some_and(|name| name.to_ascii_lowercase().contains("highcontrast"))
            || settings
                .find_property(super::contrast::CONTRAST)
                .and_then(|_| {
                    gtk4::glib::EnumValue::from_value(
                        &settings.property_value(super::contrast::CONTRAST),
                    )
                    .map(|(_, value)| value.nick() == "more")
                })
                .unwrap_or(false)
    }
}

/// Whether the theme draws light text; fallback only when no scheme signal is available.
pub fn theme_foreground_is_light() -> bool {
    let probe = gtk4::Window::new();
    let color = probe.color();
    probe.destroy();
    EffectiveScheme::from_foreground_rgb([color.red(), color.green(), color.blue()])
        == EffectiveScheme::Dark
}

pub fn system_scheme(
    settings: &gtk4::Settings,
    window: &gtk4::Widget,
    probe: bool,
) -> EffectiveScheme {
    if window.has_css_class(PROVIDER_DARK_CLASS) {
        return EffectiveScheme::Dark;
    }
    color_scheme(settings).unwrap_or_else(|| {
        if settings_are_dark(settings) || (probe && theme_foreground_is_light()) {
            EffectiveScheme::Dark
        } else {
            EffectiveScheme::Light
        }
    })
}

// The theme still exposes its old colours during a settings notification.
fn refresh_accent_after_theme_change() {
    gtk4::glib::idle_add_local_once(|| {
        crate::peers::factory::reload_styles();
        reload_fallback();
        super::legible_accent::sync();
        super::user_accent::sync();
    });
}

/// Applies the system scheme to the window, falling back to GTK settings and theme appearance.
pub fn sync_dark(window: &gtk4::Widget, settings: &gtk4::Settings, probe: bool) {
    let theme_named_dark = settings_theme_scheme(settings) == ColorScheme::Dark;
    // A dark-named theme with no GTK 4 stylesheet (Greybird-dark ships only GTK 3) leaves GTK
    // on its light built-in theme while the window takes the dark class: light-theme ink on
    // dark surfaces. GTK is asked for the dark variant so its colours match the class. From
    // GTK 4.20 that is `gtk-interface-color-scheme`, written only while it carries no answer of
    // the desktop's; `gtk-application-prefer-dark-theme` logs a deprecation warning there.
    if settings.find_property(COLOR_SCHEME).is_none() {
        if theme_named_dark && !settings.is_gtk_application_prefer_dark_theme() {
            FORCED_DARK.store(true, Ordering::Relaxed);
            settings.set_gtk_application_prefer_dark_theme(true);
        } else if !theme_named_dark && FORCED_DARK.swap(false, Ordering::Relaxed) {
            settings.set_gtk_application_prefer_dark_theme(false);
        }
    } else if theme_named_dark && color_scheme(settings).is_none() {
        FORCED_DARK.store(true, Ordering::Relaxed);
        set_color_scheme(settings, SCHEME_DARK);
    } else if !theme_named_dark && FORCED_DARK.swap(false, Ordering::Relaxed) {
        set_color_scheme(settings, SCHEME_DEFAULT);
        // GTK chose the variant of the new theme while the scheme was still dark, and a change of
        // the scheme alone does not choose it again.
        settings.notify("gtk-theme-name");
    }
    let choice = SchemeChoice::from_code(CHOICE.load(Ordering::Relaxed)).unwrap_or_default();
    let effective = choice.resolve(system_scheme(settings, window, probe));
    if !window.has_css_class(super::SYSTEM_ACCENT_CLASS) {
        sync_fallback(effective == EffectiveScheme::Dark);
    }
    if effective == EffectiveScheme::Dark {
        window.add_css_class(DARK_CLASS);
    } else {
        window.remove_css_class(DARK_CLASS);
    }
    refresh_accent_after_theme_change();
}

/// Tells the window that its provider's scheme is dark or light, for a provider whose scheme
/// the GTK settings do not carry; the window follows it with the dark palette. The answer is
/// taken as given: the text colour a fresh window probes is still the previous scheme's while
/// the provider notifies.
pub fn set_provider_dark(window: &impl IsA<gtk4::Widget>, dark: bool) {
    let window = window.upcast_ref::<gtk4::Widget>();
    for class in [PROVIDER_DARK_CLASS, DARK_CLASS] {
        if dark {
            window.add_css_class(class);
        } else {
            window.remove_css_class(class);
        }
    }
    refresh_accent_after_theme_change();
}
/// Whether `widget` belongs to a window whose resolved GTK scheme is dark.
pub fn is_dark(widget: &impl IsA<gtk4::Widget>) -> bool {
    widget
        .upcast_ref::<gtk4::Widget>()
        .root()
        .is_some_and(|root| root.has_css_class(DARK_CLASS))
}

/// Applies the stylesheet of `drawn` to the display, once, and keeps the dark class of
/// `window` in step with the theme.
pub fn install(window: &impl IsA<gtk4::Widget>, drawn: &DrawnValues, choice: SchemeChoice) {
    CHOICE.store(choice.code(), Ordering::Relaxed);
    let (Some(display), Some(settings)) =
        (gtk4::gdk::Display::default(), gtk4::Settings::default())
    else {
        return;
    };
    if !INSTALLED.swap(true, Ordering::Relaxed) {
        install_fallback(&display);
        let provider = gtk4::CssProvider::new();
        // The interactive controls take the platform accent after the rules that would paint
        // them in the brand teal: a later rule of the same specificity wins.
        let css = stylesheet(drawn) + &Palette::new(&drawn.light, false).control_rules();
        provider.load_from_string(&css);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    window.add_css_class(WINDOW_CLASS);
    super::install_legible_accent(window);
    super::install_user_accent();
    super::contrast::install(&settings);
    let sync = {
        let weak = window.upcast_ref::<gtk4::Widget>().downgrade();
        move |settings: &gtk4::Settings| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            sync_dark(&window, settings, false);
        }
    };
    // The probe runs once, for a theme that is dark without saying so; a later notify cannot
    // tell a stale probe from a fresh one.
    sync_dark(window.upcast_ref(), &settings, true);
    // The settings outlive every window, so the listeners go with the window.
    let listeners = RefCell::new(vec![
        settings.connect_gtk_application_prefer_dark_theme_notify(sync.clone()),
        settings.connect_gtk_theme_name_notify(sync.clone()),
    ]);
    if settings.find_property(COLOR_SCHEME).is_some() {
        listeners
            .borrow_mut()
            .push(settings.connect_notify_local(Some(COLOR_SCHEME), move |s, _| sync(s)));
    }
    let scheme_settings = settings.clone();
    // The plugin hub keeps its listeners for the thread's life; this one holds the window weakly.
    let weak = window.upcast_ref::<gtk4::Widget>().downgrade();
    tessera_ui::plugin::connect_scheme_changed(move |choice| {
        CHOICE.store(choice.code(), Ordering::Relaxed);
        if let Some(window) = weak.upgrade() {
            sync_dark(&window, &scheme_settings, false);
        }
    });
    window.connect_destroy(move |_| {
        for listener in listeners.take() {
            settings.disconnect(listener);
        }
    });
}

#[cfg(test)]
mod scheme_contract_tests {
    use super::*;

    #[test]
    fn gtk_signal_values_map_only_explicit_system_schemes() {
        assert_eq!(scheme_from_gtk_value(2), Some(EffectiveScheme::Dark));
        assert_eq!(scheme_from_gtk_value(3), Some(EffectiveScheme::Light));
        assert_eq!(scheme_from_gtk_value(0), None);
        assert_eq!(scheme_from_gtk_value(1), None);
    }

    #[test]
    fn the_gtk_theme_variable_replaces_the_theme_name_of_the_settings() {
        // The desktop names a dark theme, the run asks for the light one: GTK draws light.
        assert_eq!(
            theme_scheme(Some("Greybird"), Some("Greybird-dark")),
            ColorScheme::Light
        );
        assert_eq!(
            theme_scheme(Some("Greybird:dark"), Some("Greybird")),
            ColorScheme::Dark
        );
        assert_eq!(theme_scheme(None, Some("Greybird-dark")), ColorScheme::Dark);
        assert_eq!(
            theme_scheme(Some(""), Some("Greybird-dark")),
            ColorScheme::Dark
        );
        assert_eq!(theme_scheme(None, None), ColorScheme::Light);
    }

    #[test]
    fn the_inverse_high_contrast_theme_is_dark() {
        assert_eq!(
            theme_scheme(None, Some("HighContrastInverse")),
            ColorScheme::Dark
        );
        assert_eq!(theme_scheme(None, Some("HighContrast")), ColorScheme::Light);
    }

    #[test]
    fn gtk_environment_appearance_defaults_safely_without_display() {
        let appearance = GtkEnvironmentAppearance;
        let _ = appearance.color_scheme();
        let _ = appearance.prefers_reduced_motion();
        let _ = appearance.prefers_high_contrast();
    }
}
