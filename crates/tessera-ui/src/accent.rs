// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences accent: which colour is in force, and the roles painted from it.
//!
//! The core decides; a provider only hands in the system accent and paints the roles of an
//! [`AccentPalette`]. A user colour is user data, so it may be any colour: the palette keeps the
//! accent and the text on it legible in both schemes (WCAG 2: 3:1 for the accent against the
//! surfaces it is drawn on, 4.5:1 for text on a fill of it).

use tessera_settings::Preferences;
pub use tessera_settings::parse_hex_rgb;

use crate::hud::HudColor;
use crate::toolkit::component::{Look, NodeKind, TagTone};
use crate::toolkit::names::{Color, ColorScheme, ThemePalette};
use crate::toolkit::profile::Profile;
use crate::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

/// Minimum contrast of the accent against the surfaces it is drawn on (WCAG 2 non-text, 3:1).
const ACCENT_MIN_CONTRAST: f64 = 3.0;

fn f(rgb: [u8; 3]) -> [f64; 3] {
    rgb.map(f64::from)
}

/// `rgb` as the stored `#rrggbb` (lowercase).
#[must_use]
pub fn to_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

thread_local! {
    /// The user accent this thread paints with; `None` is the system accent. The application sets
    /// it ([`notify_accent`](crate::plugin::notify_accent)); a provider reads it where it paints.
    static USER_ACCENT: std::cell::Cell<Option<[u8; 3]>> = const { std::cell::Cell::new(None) };
}

/// The user accent in force on this thread: `None` means the system accent.
#[must_use]
pub fn user_accent() -> Option<[u8; 3]> {
    USER_ACCENT.with(std::cell::Cell::get)
}

pub(crate) fn set_user_accent(accent: Option<[u8; 3]>) {
    USER_ACCENT.with(|cell| cell.set(accent));
}

/// The user accent in force as a provider paints it in `dark` or light: legible against the core's
/// surfaces of that scheme (see [`legible_accent`]); `None` means paint the system accent.
#[must_use]
pub fn legible_user_accent(dark: bool) -> Option<[u8; 3]> {
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let painted = AccentPalette::new(&crate::toolkit::names::DefaultThemePalette, user_accent()?)
        .color(Color::Accent, scheme);
    Some([painted.red, painted.green, painted.blue])
}

/// `accent`, a platform accent, as painted in `dark` or light: legible against the core's surfaces
/// of that scheme ([`legible_accent`]); the user accent replaces it while one is in force.
#[must_use]
pub fn painted_accent(system: [u8; 3], dark: bool) -> [u8; 3] {
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let base = user_accent().unwrap_or(system);
    let painted = AccentPalette::new(&crate::toolkit::names::DefaultThemePalette, base)
        .color(Color::Accent, scheme);
    [painted.red, painted.green, painted.blue]
}

thread_local! {
    /// The platform accent the provider reports on this thread; `None` until it does.
    static SYSTEM_ACCENT: std::cell::Cell<Option<[u8; 3]>> = const { std::cell::Cell::new(None) };
    /// The shades of the platform accent the platform fills a control with, light then dark;
    /// `None` where it fills with the accent itself.
    static SYSTEM_SHADES: std::cell::Cell<Option<[[u8; 3]; 2]>> =
        const { std::cell::Cell::new(None) };
}

/// A provider reports the platform accent it reads, as an input of the core: the page shows the
/// swatch of the accent in force from it ([`swatch_hex`]).
pub fn report_system_accent(accent: [u8; 3]) {
    report_system_shades(accent, None);
}

/// [`report_system_accent`] with the shade the platform fills a control with in each scheme.
pub(crate) fn report_system_shades(accent: [u8; 3], shades: Option<[[u8; 3]; 2]>) {
    SYSTEM_ACCENT.with(|cell| cell.set(Some(accent)));
    SYSTEM_SHADES.with(|cell| cell.set(shades));
}

/// Forgets the platform accent: no provider on this thread reports one any more.
pub(crate) fn forget_system_accent() {
    SYSTEM_ACCENT.with(|cell| cell.set(None));
    SYSTEM_SHADES.with(|cell| cell.set(None));
}

/// The accent in force as painted in `dark` or light ([`painted_accent`]): the user accent while
/// one is set, else the platform accent the provider reported, in the shade the platform fills a
/// control with in that scheme; `None` before either is known.
#[must_use]
pub fn accent_in_force(dark: bool) -> Option<[u8; 3]> {
    let system = || {
        SYSTEM_SHADES
            .with(std::cell::Cell::get)
            .map(|shades| shades[usize::from(dark)])
            .or_else(|| SYSTEM_ACCENT.with(std::cell::Cell::get))
    };
    let base = user_accent().or_else(system)?;
    Some(painted_accent(base, dark))
}

/// The colour the accent swatch shows, as `#rrggbb`: the accent in force. While the system accent
/// is followed, or no valid colour is stored, that is the platform accent the provider reported
/// (empty before it reports); otherwise the stored colour.
#[must_use]
pub fn swatch_hex(follow: bool, stored: &str) -> String {
    if !follow && parse_hex_rgb(stored).is_some() {
        return stored.to_ascii_lowercase();
    }
    SYSTEM_ACCENT
        .with(std::cell::Cell::get)
        .map_or_else(String::new, to_hex)
}

/// The accent as one `u32` for the plugin boundary: `0` for the system accent, `0x01rrggbb` for a
/// user colour.
#[must_use]
pub fn accent_code(accent: Option<[u8; 3]>) -> u32 {
    accent.map_or(0, |[r, g, b]| {
        0x0100_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
    })
}

/// The accent a [`accent_code`] names; `None` for any other value.
#[must_use]
pub fn accent_from_code(code: u32) -> Option<Option<[u8; 3]>> {
    match code >> 24 {
        0 if code == 0 => Some(None),
        1 => Some(Some([(code >> 16) as u8, (code >> 8) as u8, code as u8])),
        _ => None,
    }
}

/// The share of text colour the selected sidebar row lays over the sidebar, in percent (the
/// strongest wash a provider draws).
const SELECTED_WASH_PERCENT: u32 = 15;

/// The accent in force: the user colour while one is set and follow is off, else `system`.
#[must_use]
pub fn resolve_accent(preferences: &Preferences, system: [u8; 3]) -> [u8; 3] {
    preferences.accent_override().unwrap_or(system)
}

/// Black or white text for a fill of `accent`, whichever contrasts more (always at least 4.5:1).
#[must_use]
pub fn on_accent(accent: [u8; 3]) -> [u8; 3] {
    let white = contrast_ratio(f(accent), [255.0; 3]);
    let black = contrast_ratio(f(accent), [0.0; 3]);
    if white >= black { [255; 3] } else { [0; 3] }
}

/// Fill and light label for a prominent action or chosen segment. Preserve bright
/// accents with black text when shading would cost more than a quarter of the colour.
#[must_use]
pub fn accent_fill(accent: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    const LIGHT: [u8; 3] = [250, 250, 254];
    for step in 0..=5 {
        let fill = shade(accent, 0, step);
        if contrast_ratio(f(fill), f(LIGHT)) >= AA_NORMAL_TEXT_RATIO {
            return (fill, LIGHT);
        }
    }
    (accent, [0; 3])
}

fn shade(color: [u8; 3], target: u32, step: u32) -> [u8; 3] {
    let share = step * 5;
    color.map(|c| ((u32::from(c) * (100 - share) + target * share + 50) / 100) as u8)
}

/// `accent` moved toward the text extreme of `scheme` until it holds [`ACCENT_MIN_CONTRAST`]
/// against every surface; unchanged when it already does ([`legible`]).
#[must_use]
pub fn legible_accent(accent: [u8; 3], surfaces: &[[u8; 3]], scheme: ColorScheme) -> [u8; 3] {
    legible(accent, surfaces, scheme, ACCENT_MIN_CONTRAST)
}

/// `ink`, the colour of small text, moved toward the text extreme of `scheme` until it holds
/// [`AA_NORMAL_TEXT_RATIO`] against every fill it is read on; unchanged when it already does.
#[must_use]
pub fn legible_text(ink: [u8; 3], fills: &[[u8; 3]], scheme: ColorScheme) -> [u8; 3] {
    legible(ink, fills, scheme, AA_NORMAL_TEXT_RATIO)
}

/// `accent` as the ink of small text in `dark` or light: it reads on every surface that text in the
/// accent stands on, a chosen row included ([`legible_text`]).
#[must_use]
pub fn accent_text(accent: [u8; 3], dark: bool) -> [u8; 3] {
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let palette = AccentPalette::new(&crate::toolkit::names::DefaultThemePalette, accent);
    legible_text(accent, &palette.grounds(scheme), scheme)
}

/// `color` moved toward the text extreme of `scheme` (black on light, white on dark), in the
/// fewest 5% steps that give it `ratio` against every surface; unchanged when it already has it.
fn legible(color: [u8; 3], surfaces: &[[u8; 3]], scheme: ColorScheme, ratio: f64) -> [u8; 3] {
    let target: u32 = if scheme.is_dark() { 255 } else { 0 };
    (0..=20u32)
        .map(|step| shade(color, target, step))
        .find(|candidate| {
            surfaces
                .iter()
                .all(|surface| contrast_ratio(f(*candidate), f(*surface)) >= ratio)
        })
        // At 100% the colour is the text extreme, which contrasts with any surface the scheme
        // draws; a surface that does not is the palette's own fault, so the extreme still stands.
        .unwrap_or([target as u8; 3])
}

/// A part of a surface that shows the accent. A provider profile answers for each one
/// ([`Profile::accent_uptake`](crate::toolkit::profile::Profile::accent_uptake)).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, strum::EnumIter)]
pub enum AccentPart {
    Switch,
    Choice,
    Radio,
    Number,
    /// A button the tree draws as the prominent action of its surface.
    PrimaryButton,
    /// A navigation item, in the accent while it is selected.
    SelectedNavItem,
    Link,
    /// The focus of a field the reader types in.
    TextFocus,
    ShortcutRecorder,
    /// A pill in the brand tone (`.tag.brand`).
    AccentChip,
}

impl AccentPart {
    /// The accent-bearing part a node of `kind`, drawn as `look`, shows; `prominent` is whether
    /// the tree draws it as the prominent action of its surface.
    #[must_use]
    pub const fn of(kind: NodeKind, look: Look, prominent: bool) -> Option<Self> {
        Some(match (kind, look) {
            (_, Look::Tag(TagTone::Brand)) => Self::AccentChip,
            (NodeKind::Switch, _) => Self::Switch,
            (NodeKind::Choice, _) => Self::Choice,
            (NodeKind::Radio, _) => Self::Radio,
            (NodeKind::Number, _) => Self::Number,
            (NodeKind::Button, _) if prominent => Self::PrimaryButton,
            (NodeKind::NavItem, _) => Self::SelectedNavItem,
            (NodeKind::Link, _) => Self::Link,
            (NodeKind::Entry | NodeKind::TextField, _) => Self::TextFocus,
            (NodeKind::ShortcutRecorder, _) => Self::ShortcutRecorder,
            _ => return None,
        })
    }
}

/// How a provider realizes the accent on one [`AccentPart`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccentUptake {
    /// The part shows the accent in force.
    Tinted,
    /// The platform colours the part and offers no supported tint: it keeps the system accent.
    SystemAccent,
}

/// How many parts `P` leaves to the system accent; it must not pass the provider's
/// [`ACCENT_SYSTEM_CEILING`](crate::toolkit::native_exceptions::ACCENT_SYSTEM_CEILING).
#[must_use]
pub fn system_accent_answers<P: Profile>() -> u32 {
    use strum::IntoEnumIterator;
    AccentPart::iter()
        .filter(|part| P::accent_uptake(*part) == AccentUptake::SystemAccent)
        .count() as u32
}

/// A palette that paints the accent roles from `accent` and every other role from `inner`.
pub struct AccentPalette<'a> {
    inner: &'a dyn ThemePalette,
    accent: [u8; 3],
}

impl<'a> AccentPalette<'a> {
    /// Wraps `inner`, painting the accent roles from `accent`.
    #[must_use]
    pub fn new(inner: &'a dyn ThemePalette, accent: [u8; 3]) -> Self {
        Self { inner, accent }
    }

    fn surface(&self, role: Color, scheme: ColorScheme) -> [u8; 3] {
        let c = self.inner.color(role, scheme);
        [c.red, c.green, c.blue]
    }

    /// The sidebar under the wash of text a selected section row lays over it: the ground of
    /// the focus ring of that row.
    fn selected_row(&self, scheme: ColorScheme) -> [u8; 3] {
        let (sidebar, text) = (
            self.surface(Color::Sidebar, scheme),
            self.surface(Color::Text, scheme),
        );
        std::array::from_fn(|channel| {
            let (base, ink) = (u32::from(sidebar[channel]), u32::from(text[channel]));
            ((base * (100 - SELECTED_WASH_PERCENT) + ink * SELECTED_WASH_PERCENT + 50) / 100) as u8
        })
    }

    /// The surfaces of `scheme` that the accent is drawn on.
    fn grounds(&self, scheme: ColorScheme) -> [[u8; 3]; 4] {
        let [window, card, field] = [Color::WindowBackground, Color::Card, Color::Field]
            .map(|role| self.surface(role, scheme));
        [window, card, field, self.selected_row(scheme)]
    }

    fn accent_for(&self, scheme: ColorScheme) -> [u8; 3] {
        legible_accent(self.accent, &self.grounds(scheme), scheme)
    }
}

/// Where [`AccentPalette`] takes a colour role from.
enum RoleClass {
    /// The accent, made legible on the surfaces of the scheme.
    Accent,
    /// Text and symbols laid over a fill of the accent.
    OnAccent,
    /// The theme the palette wraps.
    Theme,
}

/// The class of `role`. No fallback arm: a new role must be classified here.
const fn role_class(role: Color) -> RoleClass {
    match role {
        Color::Accent | Color::Focus | Color::Selection | Color::OverlayAccent => RoleClass::Accent,
        Color::OnAccent | Color::OnSelection => RoleClass::OnAccent,
        Color::WindowBackground
        | Color::Text
        | Color::SecondaryText
        | Color::Outline
        | Color::Separator
        | Color::Danger
        | Color::Field
        | Color::Card
        | Color::Sidebar
        | Color::Inset
        | Color::Surface
        | Color::Hover
        | Color::DisabledText
        | Color::Success
        | Color::Warning
        | Color::OnDanger
        | Color::Overlay
        | Color::OnOverlay
        | Color::ToastFill
        | Color::ToastErrorFill
        | Color::ToastOsdFill => RoleClass::Theme,
    }
}

impl ThemePalette for AccentPalette<'_> {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        let rgb = match role_class(role) {
            RoleClass::Accent => self.accent_for(scheme),
            RoleClass::OnAccent => on_accent(self.accent_for(scheme)),
            RoleClass::Theme => return self.inner.color(role, scheme),
        };
        HudColor {
            red: rgb[0],
            green: rgb[1],
            blue: rgb[2],
            alpha_percent: 100,
        }
    }
}

#[cfg(test)]
mod tests;
