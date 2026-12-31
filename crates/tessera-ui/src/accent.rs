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

pub use ink::layout_card_fill;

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

/// A native toolkit paints its own action while following the system. A free colour uses the
/// shared labelled pair, instead of replacing the native roles with the reported system accent.
#[must_use]
pub fn free_action(dark: bool, ground: [u8; 3]) -> Option<([u8; 3], [u8; 3])> {
    user_accent().map(|accent| AccentPaint::new(accent, dark, ground).action(true))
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
    Some(painted_accent(raw_accent_in_force(dark)?, dark))
}

/// The chosen colour before Tessera adjusts it for marks and outlines.
#[must_use]
pub fn raw_accent_in_force(dark: bool) -> Option<[u8; 3]> {
    user_accent().or_else(|| {
        SYSTEM_SHADES
            .with(std::cell::Cell::get)
            .map(|shades| shades[usize::from(dark)])
            .or_else(|| SYSTEM_ACCENT.with(std::cell::Cell::get))
    })
}

/// Fluent defaults before Windows reports either shade.
#[must_use]
pub fn windows_accent(dark: bool) -> [u8; 3] {
    accent_in_force(dark).unwrap_or(if dark { [96, 205, 255] } else { [0, 95, 184] })
}

/// The native Fluent shade used by labelled Windows controls, including the stock fallback.
#[must_use]
pub fn windows_raw_accent(dark: bool) -> [u8; 3] {
    raw_accent_in_force(dark).unwrap_or(if dark { [96, 205, 255] } else { [0, 95, 184] })
}

/// A wash starts with the mark colour, before shading a labelled fill.
#[must_use]
pub fn solid_base(spec: crate::toolkit::names::ColorSpec) -> Color {
    if spec.role == Color::Accent && (spec.mix.is_some() || spec.alpha < 100) {
        Color::Focus
    } else {
        spec.role
    }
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

/// Accent share of a tinted Preferences ground.
pub const PREFERENCES_ACCENT_TINT_PERCENT: u32 = 16;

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

/// Fill for a main tile in a layout preview. Keeps 3:1 contrast on every ground it is drawn on.
#[must_use]
pub fn main_tile_fill(accent: [u8; 3], grounds: &[[u8; 3]]) -> [u8; 3] {
    crate::wcag::adjust(accent, grounds, 3.0, on_accent(accent) == [255; 3])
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
    // Keep the approved system accent shades for controls and previews.
    let target: u32 = if scheme.is_dark() { 255 } else { 0 };
    (0..=20u32)
        .map(|step| shade(accent, target, step))
        .find(|candidate| {
            surfaces
                .iter()
                .all(|surface| contrast_ratio(f(*candidate), f(*surface)) >= ACCENT_MIN_CONTRAST)
        })
        // At 100% the colour is the text extreme, which contrasts with any surface the scheme
        // draws; a surface that does not is the palette's own fault, so the extreme still stands.
        .unwrap_or([target as u8; 3])
}

/// `ink`, the colour of small text, moved toward the text extreme of `scheme` until it holds
/// [`AA_NORMAL_TEXT_RATIO`] against every fill it is read on; unchanged when it already does.
#[must_use]
pub fn legible_text(ink: [u8; 3], fills: &[[u8; 3]], scheme: ColorScheme) -> [u8; 3] {
    legible(ink, fills, scheme, AA_NORMAL_TEXT_RATIO)
}

fn legible(color: [u8; 3], surfaces: &[[u8; 3]], scheme: ColorScheme, ratio: f64) -> [u8; 3] {
    crate::wcag::adjust(color, surfaces, ratio, scheme.is_dark())
}

/// The accent in force on one reported surface. Only labelled fills take a shade.
#[derive(Clone, Copy, Debug)]
pub struct AccentPaint {
    accent: [u8; 3],
    scheme: ColorScheme,
    ground: [u8; 3],
    preference_grounds: Option<[[u8; 3]; 3]>,
}

impl AccentPaint {
    #[must_use]
    pub const fn new(accent: [u8; 3], dark: bool, ground: [u8; 3]) -> Self {
        Self {
            accent,
            scheme: if dark {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            },
            ground,
            preference_grounds: None,
        }
    }

    /// The three actual Preferences grounds, with the card as the action's ground.
    #[must_use]
    pub const fn in_preferences(
        accent: [u8; 3],
        dark: bool,
        window: [u8; 3],
        card: [u8; 3],
        sidebar: [u8; 3],
    ) -> Self {
        Self {
            preference_grounds: Some([window, card, sidebar]),
            ..Self::new(accent, dark, card)
        }
    }

    /// Use a reported control ground without discarding the Preferences grounds for text.
    #[must_use]
    pub const fn with_ground(self, ground: [u8; 3]) -> Self {
        Self { ground, ..self }
    }

    /// Hover and press retain the enabled pair. Composite the whole disabled
    /// control over its ground once, including its lettering.
    #[must_use]
    pub fn action(self, enabled: bool) -> ([u8; 3], [u8; 3]) {
        let (fill, ink) = accent_fill(self.accent);
        if enabled {
            (fill, ink)
        } else {
            (self.over(fill, 50), self.over(ink, 50))
        }
    }

    /// A native contrast theme owns the action face and ink when it supplies a pair.
    #[must_use]
    pub fn action_with_system(
        self,
        enabled: bool,
        system: Option<([u8; 3], [u8; 3])>,
    ) -> ([u8; 3], [u8; 3]) {
        system.unwrap_or_else(|| self.action(enabled))
    }

    /// Chosen permissions share the primary button. The track keeps its own text.
    #[must_use]
    pub fn permission(self, chosen: bool, text: [u8; 3]) -> ([u8; 3], [u8; 3]) {
        if chosen {
            self.action(true)
        } else {
            (
                self.ground,
                crate::wcag::readable(Color::Text, text, &[self.ground], false),
            )
        }
    }

    /// Secondary ink on every ground the rule paints it on.
    #[must_use]
    pub fn secondary(self, muted: [u8; 3], high: bool, grounds: &[[u8; 3]]) -> [u8; 3] {
        crate::wcag::readable(Color::SecondaryText, muted, grounds, high)
    }

    fn over(self, color: [u8; 3], share: u32) -> [u8; 3] {
        mix(self.ground, color, share)
    }

    // A custom theme may put a dark panel in a light window or vice versa.
    fn on(self, grounds: &[[u8; 3]], ratio: f64) -> [u8; 3] {
        let ink = legible(self.accent, grounds, self.scheme, ratio);
        if grounds
            .iter()
            .all(|ground| contrast_ratio(f(ink), f(*ground)) >= ratio)
        {
            ink
        } else {
            on_accent(self.ground)
        }
    }

    /// The accent ink for every plain and tinted surface in the paint's scope.
    #[must_use]
    pub fn text(self) -> [u8; 3] {
        let picked = self.over(
            Color::Text.srgb(self.scheme.is_dark()),
            crate::toolkit::drawn::DrawnValues::DEFAULT
                .layouts
                .selected_fill_percent,
        );
        ink::resolve(
            self.accent,
            self.scheme.is_dark(),
            self.preference_grounds.unwrap_or([self.ground; 3]),
            picked,
        )
    }

    /// A mark without a label, including the edge of a selection.
    #[must_use]
    pub fn mark(self) -> [u8; 3] {
        self.on(&[self.ground], ACCENT_MIN_CONTRAST)
    }

    /// The Accent role used by native marks and tracks, independent of action faces.
    #[must_use]
    pub fn control_mark(self) -> [u8; 3] {
        AccentPalette::new(&crate::toolkit::names::DefaultThemePalette, self.accent)
            .accent_for(self.scheme)
    }

    /// Soft tag fill and its label on the resulting tint.
    #[must_use]
    pub fn tag(self) -> ([u8; 3], [u8; 3]) {
        (
            self.over(self.accent, PREFERENCES_ACCENT_TINT_PERCENT),
            self.text(),
        )
    }

    /// A native selection supplies its own tint. Keep the action pair independent.
    #[must_use]
    pub fn tinted_role(self, role: Color) -> [u8; 3] {
        match role {
            Color::Selection => self.ground,
            Color::OnSelection => self.text(),
            Color::OnAccent => self.action(true).1,
            _ => role.srgb(self.scheme.is_dark()),
        }
    }

    /// Ink for a symbol on the unshaded accent, such as a switch thumb.
    #[must_use]
    pub fn symbol(self) -> [u8; 3] {
        on_accent(self.control_mark())
    }

    /// Semantic roles of a palette whose selection is a solid action.
    #[must_use]
    pub fn solid_role(self, role: Color) -> [u8; 3] {
        match role {
            Color::Accent | Color::Selection => self.action(true).0,
            Color::OnAccent | Color::OnSelection => self.action(true).1,
            Color::Focus => self.mark(),
            _ => role.srgb(self.scheme.is_dark()),
        }
    }
}

fn mix(ground: [u8; 3], ink: [u8; 3], share: u32) -> [u8; 3] {
    std::array::from_fn(|i| {
        ((u32::from(ground[i]) * (100 - share) + u32::from(ink[i]) * share + 50) / 100) as u8
    })
}

pub(crate) mod ink;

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

    /// Solid labelled action or selection. Marks keep the unshaded focus colour.
    #[must_use]
    pub fn labelled(&self) -> ([u8; 3], [u8; 3]) {
        accent_fill(self.accent)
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
