// SPDX-License-Identifier: GPL-3.0-or-later
//! The colour scheme of the Adwaita look under XFCE.
//!
//! XFCE 4.20 publishes the portal `color-scheme` only while its Appearance
//! dialog is open, so the usual answer comes from the GTK theme,
//! which must be read before `adw_init` replaces it with `Adwaita-empty`.
//! The provider calls [`local_from`] with [`SystemSource`] in
//! `startup` before `adw_init` when the portal supplies no preference.

use gtk4::gio;
use gtk4::prelude::*;
pub use tessera_ui::ColorScheme;
use tessera_ui::{EnvironmentAppearance, classify_color_scheme, color_scheme::PORTAL_TIMEOUT_MS};

pub trait ColorSchemeSource {
    /// The portal preference, `None` when absent, invalid, or unavailable.
    fn portal(&self) -> Option<ColorScheme>;
    /// The GTK theme name, read before `adw_init`.
    fn theme_name(&self) -> String;
    /// The theme background composited over the window background.
    fn background(&self) -> Option<[f32; 3]>;
}

fn portal_color_scheme(value: Option<u32>) -> Option<ColorScheme> {
    match value {
        Some(1) => Some(ColorScheme::Dark),
        Some(2) => Some(ColorScheme::Light),
        _ => None,
    }
}

/// `Err` only when the portal could not be asked; an answer of 0 (no
/// preference) or an unknown value is `Ok(None)`.
fn read_portal() -> Result<Option<ColorScheme>, gio::glib::Error> {
    let reply = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?.call_sync(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
        "ReadOne",
        Some(&("org.freedesktop.appearance", "color-scheme").to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        PORTAL_TIMEOUT_MS,
        gio::Cancellable::NONE,
    )?;
    Ok(portal_color_scheme(
        reply
            .child_value(0)
            .as_variant()
            .and_then(|v| v.get::<u32>()),
    ))
}

/// The portal's preference; `warn` runs only when the call failed.
fn portal_answer(
    read: Result<Option<ColorScheme>, gio::glib::Error>,
    warn: impl FnOnce(),
) -> Option<ColorScheme> {
    read.unwrap_or_else(|_| {
        warn();
        None
    })
}

fn composite([r, g, b, alpha]: [f32; 4], [br, bg, bb]: [f32; 3]) -> [f32; 3] {
    [
        r * alpha + br * (1.0 - alpha),
        g * alpha + bg * (1.0 - alpha),
        b * alpha + bb * (1.0 - alpha),
    ]
}

/// The local fallback, read before `adw_init` replaces GTK's theme: delegates
/// theme-name and background-luminance classification to [`classify_color_scheme`].
///
/// The name is checked first without opening a temporary window: `adw-gtk3-dark`
/// keeps its dark colours under `@media (prefers-color-scheme: dark)` and reads
/// as light before `adw_init`, and the background is read only when the name
/// does not decide.
pub fn local_from(source: &dyn ColorSchemeSource) -> ColorScheme {
    let name = source.theme_name();
    if classify_color_scheme(Some(&name), None) == ColorScheme::Dark {
        return ColorScheme::Dark;
    }
    classify_color_scheme(Some(&name), source.background())
}

/// The real portal and GTK settings. Pattern: Strategy (concrete source).
pub struct SystemSource(pub &'static str);

impl EnvironmentAppearance for SystemSource {
    fn color_scheme(&self) -> ColorScheme {
        self.portal().unwrap_or_else(|| local_from(self))
    }
}

impl ColorSchemeSource for SystemSource {
    fn portal(&self) -> Option<ColorScheme> {
        portal_answer(read_portal(), || {
            eprintln!(
                "{}",
                tessera_i18n::Localizer::with_locale(self.0)
                    .text("log-ui-provider-portal-unavailable")
            );
        })
    }

    fn theme_name(&self) -> String {
        gtk4::Settings::default()
            .and_then(|settings| settings.gtk_theme_name())
            .map(|name| name.to_string())
            .unwrap_or_default()
    }

    // The theme background composited over the window background, read through a
    // probe widget's computed foreground: GTK keeps no named-colour value lookup
    // since it deprecated the style-context reads, so the read stays on the
    // widget's computed style instead (one probe class per name, installed once
    // per display). A name the theme does not define keeps the inherited
    // foreground and reads as absent.
    fn background(&self) -> Option<[f32; 3]> {
        let colour = probe_named_color("theme_bg_color")?;
        let window_bg = probe_named_color("window_bg_color").unwrap_or([1.0, 1.0, 1.0, 1.0]);
        Some(composite(
            colour,
            [window_bg[0], window_bg[1], window_bg[2]],
        ))
    }
}

thread_local! {
    /// The widget whose computed foreground answers a theme-colour read: kept for
    /// the life of the thread so resolving a colour never allocates a probe.
    static PROBE: std::cell::RefCell<Option<gtk4::Box>> = const { std::cell::RefCell::new(None) };
    /// The probe stylesheet install: display, provider and the names its rules
    /// cover. A newly seen name rebuilds the sheet once; reads never rebuild.
    static PROBE_STYLE: std::cell::RefCell<
        Option<(gtk4::gdk::Display, gtk4::CssProvider, Vec<String>)>,
    > = const { std::cell::RefCell::new(None) };
}

/// The theme's named colour as linear sRGB plus alpha, `None` when GTK is down
/// or the theme does not define the name. Shares one probe widget and one
/// display provider across callers (scheme classification, palette).
pub fn probe_named_color(name: &str) -> Option<[f32; 4]> {
    use gtk4::prelude::*;

    let display = gtk4::gdk::Display::default()?;
    let covered = PROBE_STYLE.with(|slot| {
        slot.borrow().as_ref().is_some_and(|known| {
            let (installed, _, names) = known;
            installed == &display && names.iter().any(|known| known == name)
        })
    });
    if !covered {
        PROBE_STYLE.with(|slot| {
            let mut names = match slot.borrow_mut().take() {
                Some((installed, old, names)) if installed == display => {
                    gtk4::style_context_remove_provider_for_display(&display, &old);
                    names
                }
                _ => Vec::new(),
            };
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
            let css = names
                .iter()
                .map(|known| format!(".tessera-probe-{known} {{ color: @{known}; }}\n"))
                .collect::<String>();
            let provider = gtk4::CssProvider::new();
            provider.load_from_string(&css);
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            *slot.borrow_mut() = Some((display.clone(), provider, names));
        });
    }
    let probe = PROBE.with(|slot| {
        slot.borrow_mut()
            .get_or_insert_with(|| gtk4::Box::new(gtk4::Orientation::Horizontal, 0))
            .clone()
    });
    let class = format!("tessera-probe-{name}");
    let base = probe.color();
    probe.add_css_class(&class);
    let rgba = probe.color();
    probe.remove_css_class(&class);
    if rgba.red() == base.red()
        && rgba.green() == base.green()
        && rgba.blue() == base.blue()
        && rgba.alpha() == base.alpha()
    {
        return None;
    }
    Some([rgba.red(), rgba.green(), rgba.blue(), rgba.alpha()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn only_a_failed_portal_call_warns() {
        let warned = Cell::new(0);
        let warn = || warned.set(warned.get() + 1);
        // The portal answered: 0 (no preference) and unknown values are answers.
        assert_eq!(portal_answer(Ok(None), warn), None);
        assert_eq!(
            portal_answer(Ok(Some(ColorScheme::Dark)), warn),
            Some(ColorScheme::Dark)
        );
        assert_eq!(warned.get(), 0, "an answered portal is not unavailable");
        // The portal could not be asked.
        let failure = gtk4::glib::Error::new(gio::IOErrorEnum::Failed, "no portal");
        assert_eq!(portal_answer(Err(failure), warn), None);
        assert_eq!(warned.get(), 1);
    }

    #[test]
    fn portal_values_only_accept_explicit_light_and_dark() {
        assert_eq!(portal_color_scheme(Some(1)), Some(ColorScheme::Dark));
        assert_eq!(portal_color_scheme(Some(2)), Some(ColorScheme::Light));
        assert_eq!(portal_color_scheme(Some(0)), None);
        assert_eq!(portal_color_scheme(Some(99)), None);
        assert_eq!(portal_color_scheme(None), None);
    }

    #[test]
    fn theme_background_alpha_is_composited_over_window_background() {
        assert_eq!(
            composite([0.0, 0.0, 0.0, 0.5], [1.0, 1.0, 1.0]),
            [0.5, 0.5, 0.5]
        );
    }
}
