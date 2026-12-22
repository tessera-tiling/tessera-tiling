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

/// `color` moved toward the text extreme of `scheme` (black on light, white on dark), in the
/// fewest 5% steps that give it `ratio` against every surface; unchanged when it already has it.
fn legible(color: [u8; 3], surfaces: &[[u8; 3]], scheme: ColorScheme, ratio: f64) -> [u8; 3] {
    let target: u32 = if scheme.is_dark() { 255 } else { 0 };
    (0..=20u32)
        .map(|step| {
            color.map(|c| {
                let (c, share) = (u32::from(c), step * 5);
                ((c * (100 - share) + target * share + 50) / 100) as u8
            })
        })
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

    fn accent_for(&self, scheme: ColorScheme) -> [u8; 3] {
        let mut surfaces = [Color::WindowBackground, Color::Card, Color::Field]
            .map(|role| self.surface(role, scheme))
            .to_vec();
        surfaces.push(self.selected_row(scheme));
        legible_accent(self.accent, &surfaces, scheme)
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
mod tests {
    use super::*;
    use crate::toolkit::names::DefaultThemePalette;

    #[rstest::rstest]
    #[case::switch(NodeKind::Switch, Look::Plain, false, Some(AccentPart::Switch))]
    #[case::choice(NodeKind::Choice, Look::Plain, false, Some(AccentPart::Choice))]
    #[case::radio(NodeKind::Radio, Look::Plain, false, Some(AccentPart::Radio))]
    #[case::number(NodeKind::Number, Look::Plain, false, Some(AccentPart::Number))]
    #[case::primary_button(NodeKind::Button, Look::Plain, true, Some(AccentPart::PrimaryButton))]
    #[case::plain_button(NodeKind::Button, Look::Plain, false, None)]
    #[case::nav_item(
        NodeKind::NavItem,
        Look::Plain,
        false,
        Some(AccentPart::SelectedNavItem)
    )]
    #[case::link(NodeKind::Link, Look::Plain, false, Some(AccentPart::Link))]
    #[case::entry(NodeKind::Entry, Look::Plain, false, Some(AccentPart::TextFocus))]
    #[case::text_field(NodeKind::TextField, Look::Plain, false, Some(AccentPart::TextFocus))]
    #[case::recorder(
        NodeKind::ShortcutRecorder,
        Look::Plain,
        false,
        Some(AccentPart::ShortcutRecorder)
    )]
    #[case::brand_chip(
        NodeKind::Chip,
        Look::Tag(TagTone::Brand),
        false,
        Some(AccentPart::AccentChip)
    )]
    #[case::muted_chip(NodeKind::Chip, Look::Tag(TagTone::Muted), false, None)]
    #[case::card(NodeKind::Card, Look::Plain, false, None)]
    fn a_node_shows_the_accent_part_of_its_kind_and_look(
        #[case] kind: NodeKind,
        #[case] look: Look,
        #[case] prominent: bool,
        #[case] part: Option<AccentPart>,
    ) {
        assert_eq!(AccentPart::of(kind, look, prominent), part);
    }

    struct EveryPartLeftToTheSystem;

    impl Profile for EveryPartLeftToTheSystem {
        type Role = NodeKind;

        fn role(kind: NodeKind) -> NodeKind {
            kind
        }

        fn sidebar_role() -> NodeKind {
            NodeKind::Sidebar
        }

        fn accent_uptake(part: AccentPart) -> AccentUptake {
            if part == AccentPart::Link {
                AccentUptake::Tinted
            } else {
                AccentUptake::SystemAccent
            }
        }
    }

    #[test]
    fn the_system_accent_answers_count_every_part_left_to_the_system() {
        assert_eq!(system_accent_answers::<EveryPartLeftToTheSystem>(), 9);
    }

    #[test]
    fn the_accent_in_force_is_the_user_accent_else_the_reported_one() {
        assert_eq!(accent_in_force(false), None, "nothing known yet");
        report_system_accent([0xff, 0x95, 0x00]);
        assert_eq!(
            accent_in_force(true),
            Some(painted_accent([0xff, 0x95, 0x00], true))
        );
        set_user_accent(Some([0x33, 0x66, 0x99]));
        assert_eq!(
            accent_in_force(false),
            Some(painted_accent([0x33, 0x66, 0x99], false))
        );
        set_user_accent(None);
    }

    /// Every colour role is painted from the accent, laid over the accent, or left to the
    /// theme, as its class says.
    #[test]
    fn every_colour_role_is_painted_as_its_class_says() {
        let palette = AccentPalette::new(&DefaultThemePalette, [0x33, 0x66, 0x99]);
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for &role in Color::ALL {
                let expected = match role_class(role) {
                    RoleClass::Accent => palette.accent_for(scheme),
                    RoleClass::OnAccent => on_accent(palette.accent_for(scheme)),
                    RoleClass::Theme => palette.surface(role, scheme),
                };
                let painted = palette.color(role, scheme);
                assert_eq!(
                    [painted.red, painted.green, painted.blue],
                    expected,
                    "{role:?} in {scheme:?}"
                );
            }
        }
    }

    /// The stock GNOME blue as the system accent: its ring on the selected sidebar row holds 3:1
    /// (it measured 2.42:1 light and 2.23:1 dark before the row was a surface of the check).
    #[test]
    fn the_focus_ring_holds_three_to_one_on_the_selected_row() {
        let palette = AccentPalette::new(&DefaultThemePalette, [0x35, 0x84, 0xe4]);
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let ring = palette.color(Color::Focus, scheme);
            let ratio = contrast_ratio(
                f([ring.red, ring.green, ring.blue]),
                f(palette.selected_row(scheme)),
            );
            assert!(
                ratio >= 3.0,
                "{scheme:?} ring on the selected row {ratio:.2}:1"
            );
        }
    }

    /// The Greybird warning orange on the badge fills GTK paints with that theme, the 18% tint
    /// included: on a row that is not selected, then on the selected one.
    #[rstest::rstest]
    #[case::light(ColorScheme::Light, [[225, 202, 181], [202, 187, 175]])]
    #[case::dark(ColorScheme::Dark, [[96, 75, 55], [89, 75, 62]])]
    fn small_text_is_moved_until_it_reads_on_every_fill(
        #[case] scheme: ColorScheme,
        #[case] fills: [[u8; 3]; 2],
    ) {
        let orange = [245, 121, 0];
        let text = legible_text(orange, &fills, scheme);
        assert_ne!(text, orange);
        for fill in fills {
            let ratio = contrast_ratio(f(text), f(fill));
            assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{ratio:.2}:1 on {fill:?}");
        }
        assert_eq!(
            legible_text(text, &fills, scheme),
            text,
            "legible: unchanged"
        );
    }

    /// The stock GNOME blue as the system accent paints the legible values the Adwaita
    /// capture measures for the Rules button, in each scheme: the provider keeps the system
    /// accent made legible (never a hard-coded fill), so a change of this derivation
    /// re-opens the native-keeps-own record instead of silently repainting the button.
    #[test]
    fn the_stock_accent_paints_the_observed_rules_values_in_each_scheme() {
        assert_eq!(
            painted_accent([0x35, 0x84, 0xe4], false),
            [0x2d, 0x70, 0xc2]
        );
        assert_eq!(painted_accent([0x35, 0x84, 0xe4], true), [0x68, 0xa3, 0xeb]);
    }
}
