// SPDX-License-Identifier: GPL-3.0-or-later
//! The GNOME HIG / libadwaita value of every semantic name `tessera-ui` gives chrome: the one
//! place of this crate that holds a native design value.
//!
//! Spaces and sizes are logical pixels of the HIG layout (12 px margins, 24 px between
//! groups, 6 px between controls that read as one; the 34 px control of the Adwaita theme; the
//! 50 px row of a boxed list). Colours are the named colours of the theme: the table
//! names the role, the toolkit resolves it for the light, the dark and the high-contrast look.
//! The value of drawn content (cards, chips, toast, failure strip) is read from
//! [`DrawnValues`]; this table only turns it into CSS.

use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{ShellFrame, TranslationTable};
use tessera_ui::toolkit::names::{Color, ColorSpec, ControlSize, Measure, Spacing, Text};

/// The class of a card: a bordered, rounded group drawn with the card values.
pub const CARD_CLASS: &str = "tessera-drawn-card";
/// The class of the failure strip, drawn with the failure colours of the scheme.
pub const FAILURE_CLASS: &str = "tessera-drawn-failure";
/// The class of a chip.
pub const CHIP_CLASS: &str = "tessera-drawn-chip";
/// The class that supplies the system accent colour to Cairo-drawn pictures.
pub const PREVIEW_ACCENT_CLASS: &str = "tessera-preview-accent";
/// The class of the toast; `error` marks a failure toast.
pub const TOAST_CLASS: &str = "tessera-drawn-toast";
/// The class of a line of secondary text.
pub const SECONDARY_CLASS: &str = "tessera-secondary";
/// The class of the title of a detail card (`.detail h3`): it reads at 1.15 em of the body
/// text, not at the body size of every other heading.
pub const CARD_TITLE_CLASS: &str = "tessera-card-title";
/// The GTK value that clears a default window size, so the window takes its natural one.
pub const UNSET_SIZE: i32 = -1;
/// The height of a viewport that only its width matters for.
pub const UNMEASURED_HEIGHT: u32 = 0;
/// Cairo uses this generic family to resolve the user's system sans font.
pub const SYSTEM_FONT_FAMILY: &str = "sans-serif";

/// The class the window carries while the dark scheme is on; the dark rules of every stylesheet
/// of this crate follow it. The one place that spells it.
pub const DARK_CLASS: &str = "tessera-dark";
pub mod accent_rules;
/// Accent paint for plain GTK focus and the selected area edge. Native windows keep their focus.
#[must_use]
pub fn accent_focus_selection_rules(
    window: &str,
    system_class: &str,
    focus: [u8; 3],
    accent: [u8; 3],
) -> String {
    let window = format!("{window}:not(.{system_class})");
    let focus = tessera_ui::accent::to_hex(focus);
    let accent = tessera_ui::accent::to_hex(accent);
    let outline = format!(
        "outline: {}px solid {focus}",
        tessera_ui::toolkit::focus_ring::WIDTH
    );
    format!(
        "{window} *:focus-visible:focus {{ {outline}; }}\n{window} .tessera-area-card.tessera-area-current {{ border-color: {accent}; }}\n"
    )
}
/// The inset focus ring of the Preferences sidebar.
#[must_use]
pub fn accent_sidebar_focus_rules(window: &str, focus: [u8; 3]) -> String {
    let focus = tessera_ui::accent::to_hex(focus);
    let width = chrome::OUTLINE_WIDTH;
    format!(
        "{window} .tessera-sidebar .navigation-sidebar row:focus-visible, {window} .tessera-sidebar .navigation-results button:focus-visible {{ outline: {width} solid {focus}; outline-offset: -{width}; }}\n"
    )
}

/// How much of the text colour a secondary text keeps (`.dim-label` of the Adwaita theme).
const SECONDARY_OPACITY: &str = "0.66";

/// The same share while the system asks for more contrast (`--dim-opacity` of libadwaita).
const SECONDARY_OPACITY_HIGH: &str = "0.9";

/// The ink of a small muted text of the light scheme: a tag and the key cap of the Xfce search
/// (`--muted`). At [`SECONDARY_OPACITY`] a text this small reads too faint on a light card.
pub const SMALL_MUTED_LIGHT: &str = "@tessera_small_muted";

/// How much of the text colour a small muted text of the light scheme keeps.
const SMALL_MUTED_OPACITY: &str = "0.8";

/// How much of the text colour a divider keeps.
const SEPARATOR_OPACITY: &str = "0.15";

/// How much of the text colour a line keeps while the system asks for more contrast
/// (`--border-opacity` of libadwaita).
const LINE_OPACITY_HIGH: &str = "0.5";

/// The GNOME HIG translation of the semantic names.
#[derive(Clone, Copy, Debug, Default)]
pub struct GnomeHig;

impl TranslationTable for GnomeHig {
    fn spacing(&self, name: Spacing) -> u32 {
        match name {
            Spacing::Section | Spacing::Head | Spacing::Group => 24,
            Spacing::Banner => 16,
            Spacing::Heading => 12,
            Spacing::RowPadV => DesignValues::LIST_ROW_PAD_BLOCK,
            Spacing::ListRowGap => 6,
            _ => DesignValues::spacing(name),
        }
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        match name {
            ControlSize::Regular => 34,
            _ => DesignValues::control_size(name),
        }
    }

    fn text(&self, name: Text) -> u32 {
        match name {
            Text::Heading | Text::Body | Text::Mono => 20,
            _ => DesignValues::text(name),
        }
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::HeaderGap => 0,
            Measure::MinRowHeight | Measure::DescribedRowHeight | Measure::RuleRowMinHeight => 50,
            Measure::FooterHeight | Measure::NavRowHeight => 36,
            Measure::NumberBoxWidth => 112,
            Measure::EntryMinWidth => 160,
            Measure::SliderWidth | Measure::SliderPreferredWidth => 200,
            Measure::SliderNarrowWidth => 96,
            Measure::CompactInset => 12,
            Measure::GroupTitleBand => 27,
            Measure::NavIconSize => 16,
            Measure::SearchHeight | Measure::RowHeight => 34,
            Measure::TitlebarHeight => 47,
            Measure::SearchResultRows => 8,
            Measure::PageColumnMaxWidth => 980,
            Measure::ControlHeight => 30,
            _ => DesignValues::metric(name).expect("remaining measures are core-owned"),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(Measure::RuleRowMinHeight) + self.metric(Measure::Hairline)
    }

    fn one_control(&self, _look: Look) -> bool {
        false
    }

    fn row_cards(&self) -> bool {
        false
    }

    fn page_head_in_list(&self) -> bool {
        true
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        match role {
            // The `.page` block padding of the prototype: the page space names the wider
            // side padding, so the block padding says its own value.
            ShellFrame::PageBlock => 22,
            ShellFrame::TreeGap => self.spacing(Spacing::Tight),
            ShellFrame::SelectorMargin | ShellFrame::SelectorHeight => 0,
        }
    }
}

/// The XFCE Greybird translation table.
#[derive(Clone, Copy, Debug, Default)]
pub struct XfceGreybird;

impl XfceGreybird {
    /// The sRGB value of a role: the prototype's Xfce card in the dark scheme
    /// (`--card` of the core's Xfce block), the GNOME table for every other role.
    pub const fn rgb(name: Color, dark: bool) -> [u8; 3] {
        match (name, dark) {
            (Color::Card, true) => Color::GREYBIRD_DARK_CARD,
            _ => name.srgb(dark),
        }
    }

    /// The CSS colour of a role in the dark scheme.
    pub fn dark_css(name: Color) -> String {
        let [r, g, b] = Self::rgb(name, true);
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// The `shade(@theme_bg_color, …)` factors (top, bottom) of the segmented filter's
    /// gradient at rest, on a checked tab, and on a checked tab in the dark scheme.
    pub const SEGMENT_REST_SHADES: (f32, f32) = (1.07, 0.99);
    pub const SEGMENT_CHECKED_SHADES: (f32, f32) = (0.9, 0.83);
    pub const SEGMENT_CHECKED_DARK_SHADES: (f32, f32) = (0.85, 0.95);
    /// The tint and alpha of the filter's highlight and of a checked tab's pressed inset.
    pub const SEGMENT_HIGHLIGHT_TINT: &str = "white";
    pub const SEGMENT_HIGHLIGHT_ALPHA: f32 = 0.6;
    pub const SEGMENT_PRESSED_TINT: &str = "black";
    pub const SEGMENT_PRESSED_ALPHA: f32 = 0.4;
}

impl TranslationTable for XfceGreybird {
    fn spacing(&self, name: Spacing) -> u32 {
        GnomeHig.spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        match name {
            ControlSize::Regular => 24,
            _ => DesignValues::control_size(name),
        }
    }

    fn text(&self, name: Text) -> u32 {
        match name {
            Text::Body | Text::Mono => 13,
            Text::Heading => 19,
            _ => DesignValues::text(name),
        }
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::SidebarMaxPercent => 100,
            Measure::SidebarInset => 0,
            Measure::HeaderGap
            | Measure::SliderNarrowWidth
            | Measure::NavRowHeight
            | Measure::NavIconSize
            | Measure::SearchHeight
            | Measure::TitlebarHeight
            | Measure::SearchResultRows => GnomeHig.metric(name),
            Measure::MinRowHeight | Measure::DescribedRowHeight => 55,
            Measure::RowHeight => 24,
            Measure::ControlHeight => 28,
            Measure::GroupTitleBand => 19,
            Measure::EntryMinWidth => 96,
            // `--r-list: 0`: the cards of the prototype have square corners.
            Measure::CardRadius => 0,
            Measure::RadioTitleInset => 27,
            _ => DesignValues::metric(name).expect("remaining measures are core-owned"),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(Measure::RuleRowMinHeight) + self.metric(Measure::Hairline)
    }

    fn one_control(&self, _look: Look) -> bool {
        false
    }

    fn row_cards(&self) -> bool {
        false
    }

    fn page_head_in_list(&self) -> bool {
        true
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        match role {
            // The `.page` block padding of the prototype: the page space names the wider
            // side padding, so the block padding says its own value.
            ShellFrame::PageBlock => 22,
            ShellFrame::TreeGap => self.spacing(Spacing::Tight),
            ShellFrame::SelectorMargin | ShellFrame::SelectorHeight => 0,
        }
    }
}

impl GnomeHig {
    /// The CSS value of a colour role: a named colour of the theme.
    pub fn color(self, name: Color) -> String {
        match name {
            Color::WindowBackground => "@window_bg_color".to_owned(),
            Color::Text => "@window_fg_color".to_owned(),
            Color::SecondaryText => "@tessera_secondary_text".to_owned(),
            Color::Outline => "@unfocused_borders".to_owned(),
            Color::Separator => "@tessera_separator".to_owned(),
            Color::Accent => "@accent_bg_color".to_owned(),
            Color::Danger => "@error_color".to_owned(),
            Color::OnAccent => "@accent_fg_color".to_owned(),
            Color::Field => "@view_bg_color".to_owned(),
            Color::Card => "@card_bg_color".to_owned(),
            Color::Sidebar => "@sidebar_bg_color".to_owned(),
            Color::Inset => format!("alpha(@window_fg_color, {})", chrome::TINT_INSET),
            Color::Selection => "alpha(@accent_bg_color, 0.15)".to_owned(),
            Color::OnSelection => "@theme_selected_fg_color".to_owned(),
            Color::Surface => "@theme_base_color".to_owned(),
            Color::Hover => "alpha(@window_fg_color, 0.07)".to_owned(),
            Color::Focus => "@accent_color".to_owned(),
            Color::DisabledText => "alpha(@window_fg_color, 0.5)".to_owned(),
            Color::Success => "@success_color".to_owned(),
            Color::Warning => "@warning_color".to_owned(),
            Color::OnDanger => "@destructive_fg_color".to_owned(),
            Color::Overlay => "@tessera_overlay".to_owned(),
            Color::OnOverlay => "@tessera_on_overlay".to_owned(),
            Color::OverlayAccent => "@tessera_overlay_accent".to_owned(),
            Color::ToastFill => "@tessera_toast_fill".to_owned(),
            Color::ToastErrorFill => "@tessera_toast_error_fill".to_owned(),
            Color::ToastOsdFill => "@tessera_toast_osd_fill".to_owned(),
        }
    }

    /// A role spec resolved to sRGB and an alpha in percent: the mix and the alpha applied.
    pub fn resolve(spec: ColorSpec, dark: bool) -> tessera_ui::hud::HudColor {
        spec.resolve(dark)
    }

    /// The CSS colour of a role spec: `#rrggbb` when opaque, `rgba()` when it blends.
    pub fn spec_css(spec: ColorSpec, dark: bool) -> String {
        let color = Self::resolve(spec, dark);
        if color.alpha_percent == 100 {
            return format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue);
        }
        format!(
            "rgba({}, {}, {}, {})",
            color.red,
            color.green,
            color.blue,
            f32::from(color.alpha_percent) / 100.0
        )
    }

    /// The CSS colour of a role spec as the theme's own named colours: the role's name, the
    /// mix as `mix()` and the alpha as `alpha()`, so a spec that names the danger, warning,
    /// success or overlay role follows the theme in force instead of a fixed `#rrggbb`.
    pub fn spec_theme_css(spec: ColorSpec) -> String {
        let role = Self.color(spec.role);
        let mixed = match spec.mix {
            Some(mix) => format!(
                "mix({role}, {}, {})",
                Self.color(mix.with),
                f32::from(mix.percent.min(100)) / 100.0
            ),
            None => role,
        };
        if spec.alpha == 100 {
            return mixed;
        }
        format!("alpha({mixed}, {})", f32::from(spec.alpha) / 100.0)
    }

    /// The style class of the theme for a role in the text scale.
    pub const fn text_class(self, name: Text) -> &'static str {
        match name {
            Text::Title | Text::Brand => "title-2",
            Text::Heading => "heading",
            Text::CardTitle => "title-4",
            Text::SheetTitle => "title-4",
            Text::Body => "body",
            Text::Caption | Text::Hint | Text::Note | Text::Status | Text::Subhead => "caption",
            Text::Mono => "monospace",
        }
    }

    /// The class that carries the size of a role: the share of the body size the core declares
    /// (`Text::em_permille`), which no class of the theme matches.
    pub const fn text_size_class(self, name: Text) -> &'static str {
        match name {
            Text::Title => "tessera-text-title",
            Text::Brand => "tessera-text-brand",
            Text::Heading => "tessera-text-heading",
            Text::Body => "tessera-text-body",
            Text::Caption => "tessera-text-caption",
            Text::Hint => "tessera-text-hint",
            Text::Note => "tessera-text-note",
            Text::Status => "tessera-text-status",
            Text::Subhead => "tessera-text-subhead",
            Text::Mono => "tessera-text-mono",
            Text::CardTitle => "tessera-text-card-title",
            Text::SheetTitle => "tessera-text-sheet-title",
        }
    }

    /// One size rule per role, each from the core's share of the body size, so the provider holds
    /// no size of its own.
    fn text_size_rules(self) -> String {
        Text::ALL
            .iter()
            .map(|&role| {
                format!(
                    ".{} {{ font-size: {}%; }}\n",
                    self.text_size_class(role),
                    f64::from(role.em_permille()) / 10.0
                )
            })
            .collect()
    }

    /// The stylesheet of the drawn content: cards, the failure strip, chips and the toast, each
    /// from the drawn values of the realization and the colour roles of this table.
    pub fn stylesheet(self, drawn: &DrawnValues) -> String {
        let border = self.color(Color::Separator);
        let card_fill = self.color(Color::Field);
        let banner_fill = self.color(Color::Card);
        let mut css = emphasis_colors();
        css += &framed(CARD_CLASS, &drawn.card, &card_fill, &border);
        css += &framed(FAILURE_CLASS, &drawn.banner, &banner_fill, &border);
        css += &chip(&drawn.chip, &border);
        css += &toast(drawn);
        css += &format!(
            ".{SECONDARY_CLASS} {{ color: {}; }}\nlabel.error {{ color: {}; }}\n.{PREVIEW_ACCENT_CLASS} {{ color: @accent_bg_color; }}\n",
            self.color(Color::SecondaryText),
            self.color(Color::Danger)
        );
        css += &about_mark();
        css += &self.text_size_rules();
        css
    }

    /// The stylesheet of the chrome the plain look draws itself, after the rules of the
    /// preferences window: the layout card outline, the key cap and the segmented strip of the
    /// shortcuts page, the About mark, the reach box, the status strip and the in-window sheet.
    /// Every rule follows the text colour of the theme, so it reads in the light and the dark look.
    pub fn chrome_stylesheet(self) -> String {
        [
            overlay_colors(),
            emphasis_colors(),
            layout_card(),
            shortcut_controls(),
            about_mark(),
            reach_box(),
            status_strip(),
        ]
        .concat()
    }
}

pub mod chrome;

#[cfg(test)]
mod tests {
    use super::*;

    /// The About mark has no brand fill behind the real icon.
    #[test]
    fn about_mark_has_no_fill_behind_the_icon() {
        let css = GnomeHig.stylesheet(&DrawnValues::DEFAULT);

        assert!(css.contains(".tessera-about-mark { background: none;"));
    }

    /// The Xfce dark card is the prototype's `#2d2e30`; the GNOME one stays.
    #[test]
    fn outline_uses_low_emphasis_theme_ink() {
        assert_eq!(GnomeHig.color(Color::Outline), "@unfocused_borders");
    }
    #[test]
    fn xfce_dark_card_is_the_prototype_row_and_gnome_is_unchanged() {
        assert_eq!(XfceGreybird::dark_css(Color::Card), "#2d2e30");
        assert_eq!(
            GnomeHig::spec_css(ColorSpec::role(Color::Card), true),
            "#303030"
        );
    }

    #[test]
    fn xfce_cards_have_the_corner_of_the_core() {
        let drawn = DrawnValues::for_design(tessera_ui::Design::Xfce);
        assert_eq!(XfceGreybird.metric(Measure::CardRadius), drawn.card.radius);
        assert_eq!(drawn.button_radius, drawn.control_radius);
    }

    #[test]
    fn every_color_role_has_a_native_entry_in_each_provider_table() {
        for &role in Color::ALL {
            let css = GnomeHig.color(role);
            assert!(
                css.starts_with('@') || css.starts_with("alpha(@"),
                "{role:?} must map to a named GTK theme colour, got {css}"
            );
            let themed = GnomeHig::spec_theme_css(ColorSpec::role(role));
            assert!(
                !themed.contains('#'),
                "{role:?} theme CSS must stay dynamic without hex literals: {themed}"
            );
            let _ = XfceGreybird::rgb(role, false);
            let _ = XfceGreybird::rgb(role, true);
        }
        assert_ne!(
            GnomeHig.color(Color::Outline),
            GnomeHig.color(Color::Separator)
        );
        assert_ne!(
            GnomeHig::spec_css(ColorSpec::role(Color::WindowBackground), false),
            GnomeHig::spec_css(ColorSpec::role(Color::WindowBackground), true),
        );
    }
    #[test]
    fn failure_frame_has_only_the_neutral_separator() {
        let css = GnomeHig.stylesheet(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT);
        let rules: Vec<_> = css
            .lines()
            .filter(|line| line.contains(super::FAILURE_CLASS))
            .collect();
        assert_eq!(rules.len(), 1);
        assert!(rules[0].contains(&format!("solid {}", GnomeHig.color(Color::Separator))));
        assert!(!rules[0].contains("@error_color"));
    }

    /// The shares of libadwaita: secondary text goes from its share to 90%, a line to 50%. The
    /// request names every colour the normal state names, so none stays weak.
    #[test]
    fn more_contrast_strengthens_each_emphasis_colour() {
        let shares = |css: &str| -> Vec<(String, String)> {
            css.lines()
                .filter_map(|line| line.strip_prefix("@define-color ")?.split_once(' '))
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect()
        };
        let share = |name: &str, opacity: &str| {
            (
                name.to_owned(),
                format!("alpha(@window_fg_color, {opacity});"),
            )
        };
        assert_eq!(
            shares(&emphasis_colors()),
            [
                share("tessera_secondary_text", "0.66"),
                share("tessera_small_muted", "0.8"),
                share("tessera_separator", "0.15"),
                share("tessera_outline", "0.12"),
            ]
        );
        assert_eq!(
            shares(&high_contrast_rules()),
            [
                share("tessera_secondary_text", "0.9"),
                share("tessera_small_muted", "0.9"),
                share("tessera_separator", "0.5"),
                share("tessera_outline", "0.5"),
            ]
        );
    }

    /// A failure note reads in the error ink, never the dim secondary one.
    #[test]
    fn failure_notes_take_the_error_ink() {
        let css = GnomeHig.stylesheet(&DrawnValues::DEFAULT);
        assert!(
            css.contains("label.error { color: @error_color; }"),
            "failure notes must take the error ink"
        );
    }
}

mod css;
pub use css::{emphasis_colors, high_contrast_rules};
pub mod xfce;
use css::{
    about_mark, chip, framed, layout_card, overlay_colors, reach_box, shortcut_controls,
    status_strip, toast,
};
