// SPDX-License-Identifier: GPL-3.0-or-later
//! The palette of one scheme: the theme's named colours, the tints of its text and
//! the core's drawn colours. `rules` puts these values into the CSS of that scheme.
//! No hex of design is spelled here.

use super::{SYSTEM_ACCENT_CLASS, WINDOW_CLASS, XFCE_CLASS};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::SchemeValues;
use tessera_ui::toolkit::names::{
    Color, ColorScheme, ColorSpec, DefaultThemePalette, ThemePalette,
};
use tessera_ui_tables::gtk::GnomeHig;
use tessera_ui_tables::gtk::chrome::{TINT, TINT_LINE, TINT_SIDEBAR};

/// The colours one scheme puts into its CSS. The neutral ones are named colours of the
/// theme and tints of its text colour; the accent of the controls is the theme's (the
/// platform's blue); the teal, the tint behind a seal and the failure border are the
/// core's, per scheme.
/// Verdicts take the core's verdict fill of their level and the text ink over it, both of one
/// scheme: a plain theme's fallback window colour stays light in the dark scheme.
pub struct Palette {
    pub surface: String,
    pub ink: String,
    pub muted: String,
    pub line: String,
    pub sidebar: String,
    pub raised: String,
    pub active: String,
    /// The theme's accent: the interactive controls (the switch that is on, the focus
    /// ring, the chosen card). The brand teal is not this.
    pub control: String,
    pub accent: String,
    pub selected: String,
    /// The ink on [`selected`](Self::selected): the core declares it, to read 4.5:1 on it.
    pub selected_ink: String,
    pub verdict_success: String,
    pub verdict_danger: String,
    /// The ink of a verdict's words, of the scheme of its fill.
    pub verdict_ink: String,
    pub danger: String,
    pub failure_fill: String,
    pub toast: String,
    pub toast_ink: String,
    pub toast_error: String,
}

impl Palette {
    pub fn new(scheme: &SchemeValues, dark: bool) -> Self {
        let ink = GnomeHig.color(Color::Text);
        let sidebar = format!("alpha({ink}, {TINT_SIDEBAR})");
        let raised = format!("alpha({ink}, {TINT})");
        let active = format!("alpha({ink}, {TINT_LINE})");
        let line = GnomeHig.color(Color::Separator);
        // The border of the banner of an edit that was not saved: the core's failure colour.
        let danger = GnomeHig::spec_theme_css(scheme.danger);
        let failure_fill = GnomeHig::spec_theme_css(scheme.failure.background);
        // The floating notice takes its pill and its ink from the scheme of the core's drawn
        // values: the core declares the two pills and the ink, the look draws them.
        Self {
            surface: GnomeHig.color(Color::WindowBackground),
            ink,
            muted: GnomeHig.color(Color::SecondaryText),
            line,
            sidebar,
            raised,
            active,
            control: GnomeHig.color(Color::Accent),
            // Keeps scheme.brand.brand so custom_drawn tests and WCAG >= 4.5 seal contrast hold.
            accent: GnomeHig::spec_css(ColorSpec::role(Color::Accent), dark),
            selected: GnomeHig::spec_css(scheme.accent_soft, dark),
            selected_ink: GnomeHig::spec_css(scheme.accent_soft_ink, dark),
            verdict_success: GnomeHig::spec_css(scheme.verdict_fill(Level::Success), dark),
            verdict_danger: GnomeHig::spec_css(scheme.verdict_fill(Level::Failure), dark),
            verdict_ink: GnomeHig::spec_css(ColorSpec::role(Color::Text), dark),
            danger,
            failure_fill,
            toast: GnomeHig::spec_theme_css(scheme.toast_fill(Level::Info)),
            toast_ink: GnomeHig::spec_theme_css(scheme.toast.text),
            toast_error: GnomeHig::spec_theme_css(scheme.toast_fill(Level::Failure)),
        }
    }

    /// The interactive controls of the XFCE design take the platform accent, not the brand
    /// teal: the switch that is on, the focus ring and the outline of a chosen card. The brand
    /// keeps the marks (the seal, the about mark), which `rules` and the chrome stylesheet paint.
    pub fn control_rules(&self) -> String {
        let control = &self.control;
        // `@accent_bg_color` is the switch fill. The focus ring uses `@accent_color`: the fill
        // accent is about 2.8:1 on the selected row.
        let focus = GnomeHig.color(tessera_ui::toolkit::names::Color::Focus);
        let plain = format!("window.{WINDOW_CLASS}.{XFCE_CLASS}:not(.{SYSTEM_ACCENT_CLASS})");
        format!(
            "\
{plain} switch:checked, {plain} scale > trough > highlight, {plain} scale > trough > slider \
 {{ background-color: {control}; border-color: {control}; }}
{plain} *:focus-visible {{ outline-color: {focus}; }}
{plain} .tessera-sidebar .navigation-sidebar row:focus-visible, \
{plain} .tessera-sidebar .navigation-results button:focus-visible \
{{ outline-color: {focus}; }}
window.{WINDOW_CLASS}.{XFCE_CLASS} flowboxchild.layout-card:selected {{ outline-color: {control}; }}
{plain} button.tessera-add-row, {plain} button.tessera-add-row label, \
{plain} button.tessera-add-row image {{ color: {control}; }}
"
        )
    }
}

/// Semantic color palette backed by GTK's named theme colors when a display is
/// initialized, falling back to [`tessera_ui::toolkit::names::DefaultThemePalette`]
/// in headless contexts.
#[derive(Clone, Copy, Debug, Default)]
pub struct GtkThemePalette;

impl GtkThemePalette {
    /// The CSS colour of `spec` when the theme names its role and it mixes nothing: the name
    /// itself, or `alpha(@name, share)` at its opacity. A named colour is live: GTK re-resolves
    /// it when the theme changes, so a surface that writes it follows the theme without a
    /// listener. `None` when there is no name to write (a mix needs two roles; a role the theme
    /// does not name has none) and the caller resolves a value instead.
    pub fn native_css(spec: ColorSpec) -> Option<String> {
        if spec.mix.is_some() {
            return None;
        }
        let name = gtk_color_name(spec.role)?;
        Some(if spec.alpha >= 100 {
            format!("@{name}")
        } else {
            format!("alpha(@{name}, {:.2})", f32::from(spec.alpha) / 100.0)
        })
    }

    /// Resolves `spec` against the live theme: the seam a surface without its own
    /// widget uses to read the theme it is drawn on. The lookup happens when the
    /// value is needed, so a theme change is seen at the next paint without a
    /// listener of the caller's own.
    pub fn resolve_live(spec: ColorSpec, scheme: ColorScheme) -> tessera_ui::hud::HudColor {
        spec.resolve_with(&ProbePalette, scheme)
    }
}

impl ThemePalette for GtkThemePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> tessera_ui::hud::HudColor {
        ProbePalette.color(role, scheme)
    }
}

/// The accent the pictures the window draws take: the live theme's selected colour, the one
/// `model.drawn` is accented with so diagrams stop rendering the design's fixed blue.
pub fn live_accent() -> tessera_ui::preview::PreviewColor {
    let resolved = GtkThemePalette.color(Color::Accent, ColorScheme::Light);
    tessera_ui::preview::PreviewColor(resolved.red, resolved.green, resolved.blue)
}

/// The roles the GTK theme names. A role left out has no native colour: the core's table is
/// the only source, so a provider must not pretend the theme can change it.
pub fn gtk_color_name(role: Color) -> Option<&'static str> {
    match role {
        Color::WindowBackground => Some("theme_bg_color"),
        Color::Text => Some("theme_fg_color"),
        Color::Field | Color::Card => Some("theme_base_color"),
        Color::Accent | Color::Selection | Color::Focus => Some("theme_selected_bg_color"),
        Color::OnAccent => Some("theme_selected_fg_color"),
        Color::OnSelection => Some("theme_selected_fg_color"),
        Color::Surface => Some("theme_base_color"),
        Color::Danger => Some("error_color"),
        Color::Success => Some("success_color"),
        Color::Warning => Some("warning_color"),
        Color::Outline => Some("unfocused_borders"),
        Color::Separator => Some("borders"),
        Color::DisabledText => Some("insensitive_fg_color"),
        // `Overlay`/`OnOverlay` stay out: the HUD card is one logical value in both schemes
        // (`D-TOKENS`), so a theme must not recolour it.
        _ => None,
    }
}

/// The palette that reads the live theme without a surface of its own: one probe
/// widget whose foreground a per-role CSS class paints with the theme's named
/// colour, read back through the non-deprecated `Widget::color()`. GTK kept no
/// named-colour value lookup when it deprecated the style-context reads, so the
/// read stays on the widget's computed style instead.
pub struct ProbePalette;

impl ThemePalette for ProbePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> tessera_ui::hud::HudColor {
        probe_theme_color(role).unwrap_or_else(|| DefaultThemePalette.color(role, scheme))
    }
}

thread_local! {
    /// The widget whose computed foreground answers a theme-colour read: kept for
    /// the life of the thread so resolving a role never allocates a probe in a paint path.
    static PROBE: std::cell::RefCell<Option<gtk4::Box>> = const { std::cell::RefCell::new(None) };
    /// The display the probe stylesheet is installed on, with its provider: one install
    /// per display. Probe classes match no real widget, so the sheet stays up.
    static PROBE_STYLE: std::cell::RefCell<Option<(gtk4::gdk::Display, gtk4::CssProvider)>> =
        const { std::cell::RefCell::new(None) };
}

/// The probe stylesheet: every theme-named role paints the probe's foreground with
/// its colour. A name the theme does not define drops its rule, so the probe keeps
/// its inherited foreground and the caller falls back to the core table.
pub fn probe_stylesheet() -> String {
    let mut css = String::from("/* tessera theme probe: no real widget carries these classes */\n");
    for role in Color::ALL {
        if let Some(name) = gtk_color_name(*role) {
            css.push_str(&format!(".tessera-probe-{role:?} {{ color: @{name}; }}\n"));
        }
    }
    css
}

pub fn probe_theme_color(role: Color) -> Option<tessera_ui::hud::HudColor> {
    use gtk4::prelude::*;

    let _name = gtk_color_name(role)?;
    // A thread GTK was not initialized on cannot build a probe: the display exists, but its
    // widgets belong to the thread that called `gtk_init`. That thread falls back to the core.
    if !gtk4::is_initialized_main_thread() {
        return None;
    }
    let display = gtk4::gdk::Display::default()?;
    PROBE_STYLE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let reinstall = slot
            .as_ref()
            .is_none_or(|(installed, _)| installed != &display);
        if reinstall {
            let provider = gtk4::CssProvider::new();
            provider.load_from_string(&probe_stylesheet());
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            *slot = Some((display.clone(), provider));
        }
    });
    let probe = PROBE.with(|slot| {
        slot.borrow_mut()
            .get_or_insert_with(|| gtk4::Box::new(gtk4::Orientation::Horizontal, 0))
            .clone()
    });
    let class = format!("tessera-probe-{role:?}");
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
    Some(tessera_ui::hud::HudColor::from_unit(
        f64::from(rgba.red()),
        f64::from(rgba.green()),
        f64::from(rgba.blue()),
        f64::from(rgba.alpha()),
    ))
}
