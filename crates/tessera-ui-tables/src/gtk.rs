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

/// How much of the text colour a secondary text keeps (`.dim-label` of the Adwaita theme).
const SECONDARY_OPACITY: &str = "0.66";

/// The ink of a small muted text of the light scheme: a tag and the key cap of the Xfce search
/// (`--muted`). At [`SECONDARY_OPACITY`] a text this small reads too faint on a light card.
pub const SMALL_MUTED_LIGHT: &str = "alpha(@window_fg_color, 0.8)";

/// How much of the text colour a divider keeps.
const SEPARATOR_OPACITY: &str = "0.15";

/// The GNOME HIG translation of the semantic names.
#[derive(Clone, Copy, Debug, Default)]
pub struct GnomeHig;

impl TranslationTable for GnomeHig {
    fn spacing(&self, name: Spacing) -> u32 {
        match name {
            Spacing::Page => 28,
            Spacing::Section => 24,
            Spacing::Related => 12,
            Spacing::Tight => 6,
            // The head of a page and the groups of a page stand apart like sections.
            Spacing::Head | Spacing::Group => 24,
            // What follows a banner (`.banner { margin-bottom: 16px }`).
            Spacing::Banner => 16,
            Spacing::Row | Spacing::RowCompact => DesignValues::spacing(name),
            // A heading and the side padding of a row read as one group.
            Spacing::Heading | Spacing::RowPadH | Spacing::RuleRowPadH => 12,
            // The padding above and below a row's parts (`padding: 10px 12px`), which the core
            // adds to every list row.
            Spacing::RowPadV => 10,
            // The help line under a title, the inset of a heading and the second line of a row
            // in the compact form take the tightest space.
            Spacing::Help | Spacing::HeadingIndent | Spacing::CompactIndent => 6,
            Spacing::ControlPadV => 10,
            Spacing::ControlPadH => 12,
            Spacing::Symbol => 6,
            Spacing::PanelInset => 10,
            Spacing::TextInset => 9,
            Spacing::Float => 14,
            Spacing::BelowPagePicture => 14,
            Spacing::NavBand => 4,
            // The gap between the rows of a boxed list: the same as the `List` node's own gap
            // rule (`layout.rs`, `NodeKind::List` → `Spacing::Tight`), which the table reads
            // here (`GnomeHig.spacing`, `peer_factory.rs` `rows_list`).
            Spacing::ListRowGap => 6,
            Spacing::Stacked => 12,
            Spacing::InlineOption => 18,
            Spacing::InlineOptionLine => 6,
            // The filter line of Atalhos over the list: `.sc-filter { margin-bottom: 14px }`.
            Spacing::FilterRow => 14,
            // A caption follows its label flush and the options of a column stand 8 px apart
            // (`.check small`, `.radios { gap: 8px }`), on every design.
            Spacing::Caption => 0,
            Spacing::OptionColumn => 8,
            Spacing::RowDescription => 2,
            // The keys of a combination stand the drawn key cap gap apart (`.keys`).
            Spacing::Keycap => tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.keycap.gap,
            // A sheet is padded and heads its body as a dialog does until this library measures it.
            Spacing::Sheet | Spacing::SheetHead => 12,
        }
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        match name {
            ControlSize::Regular => 34,
            ControlSize::Compact => 24,
        }
    }

    fn text(&self, name: Text) -> u32 {
        match name {
            Text::Title | Text::Brand => 28,
            Text::Heading => 20,
            Text::CardTitle => 23,
            Text::SheetTitle => 24,
            Text::Body | Text::Mono => 20,
            // The new roles of the scale sit with the caption they replaced.
            Text::Caption | Text::Hint | Text::Note | Text::Status | Text::Subhead => 16,
        }
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::HeaderGap => 0,
            Measure::MinRowHeight => 50,
            // A row that carries a description under its title: the description's line makes
            // the row taller than the one line of a row without it.
            Measure::DescribedRowHeight => 50,
            Measure::SingleRowHeight => 50,
            Measure::AppTileSize => 32,
            // A rule row is as tall as a row.
            Measure::RuleRowMinHeight => 50,
            // The text of a row keeps the width of a column of values.
            Measure::MinTextWidth => 180,
            // How hard a label resists being squeezed: the room it keeps.
            Measure::RowTextCompressionResistance => 180,
            Measure::ButtonCompressionResistance => 180,
            Measure::SidebarWidth => Measure::SIDEBAR_WIDTH,
            Measure::FooterHeight => 36,
            Measure::ValueWidth => 180,
            Measure::SwatchWidth => 50,
            // The least a GtkSpinButton draws: its text and its two buttons. The title keeps its line.
            Measure::NumberBoxWidth => 112,
            Measure::EntryMinWidth => 160,
            Measure::FilterFieldMinWidth => 180,
            // The core owns this width; this library does not pick another.
            Measure::SelectorWidth => 158,
            Measure::AgentCommandMinWidth => 160,
            Measure::IntroChars => 62,
            Measure::SliderWidth => 200,
            // The slider already has this width, so its look does not change.
            Measure::SliderPreferredWidth => 200,
            // The slider of a narrow column.
            Measure::SliderNarrowWidth => 96,
            Measure::PopupMaxWidth => 400,
            Measure::CompactInset => 12,
            Measure::CardRadius => 12,
            Measure::CardBorder => 1,
            // The `.heading` GtkLabel over the framed list of a group plus the box spacing
            // between them, measured at the default text scale (27 px).
            Measure::GroupTitleBand => 27,
            // A card is as wide as a column of values.
            Measure::CardMinWidth => 180,
            Measure::GalleryCardMinWidth => 130,
            // A card of the areas board and the monitor name before a cell of the layouts table.
            Measure::AreaCardMinWidth => 170,
            // The rows of `.navigation-sidebar`, the search entry of the header, the header bar.
            Measure::NavRowHeight => 36,
            Measure::NavIconSize => 16,
            Measure::SearchHeight => 34,
            Measure::SearchPopupExtra => 140,
            Measure::TitlebarHeight => 47,
            // The search list shows eight rows; the wrap caps are counts of characters, as GTK
            // measures a label; the page fade is the stack's crossfade.
            Measure::SearchResultRows => 8,
            Measure::NavLabelChars => 30,
            Measure::SearchLabelChars => 22,
            Measure::SearchPlaceChars => 16,
            Measure::DescriptionChars => 72,
            Measure::RowDescriptionChars => 72,
            Measure::StateTextChars => 24,
            // The form dialog and the wide one, as the core's dialog nodes declare them.
            Measure::FormDialogWidth => 520,
            Measure::FormDialogMinHeight => 648,
            Measure::WideDialogWidth => 640,
            // The square mark of the application in the identity card.
            Measure::BrandMarkSize => 56,
            Measure::IdentityCardMinHeight => 130,
            Measure::LicenseSummaryMinHeight => 113,
            Measure::PageFadeMillis => 160,
            Measure::HudFadeStepMillis => 16,
            // The row of a control: the height of the Adwaita control.
            Measure::RowHeight => 34,
            // An average character of the body font: 3/5 of its 11 pt em, rounded down.
            Measure::CharPx => 8,
            Measure::MonitorNameMinWidth => 64,
            // The GNOME HIG gives no pointer target size, so the floor is WCAG 2.2 SC 2.5.8 Target
            // Size (Minimum), 24 x 24 px: https://www.w3.org/TR/WCAG22/#target-size-minimum
            Measure::MinTarget => 24,
            Measure::PageColumnMaxWidth => 980,
            Measure::Hairline => 1,
            // No cap: a paragraph of a card wraps at the width of its card; the GNOME HIG gives
            // no figure for it.
            Measure::ParagraphMaxWidth => u32::MAX,
            // Fixed pixels; the tab title holds 60 characters.
            Measure::HealthBar => 4,
            Measure::DropLine => 2,
            Measure::IconSide => 16,
            // The side of the tray icon: the smallest StatusNotifierItem pixmap
            // (`tessera_ui::tray::ICON_SIZES`, published by `tessera-ui-platform-freedesktop`), what a
            // panel draws at its standard icon size.
            Measure::StatusItemSide => 16,
            Measure::ToastMaxWidth => 560,
            Measure::ControlHeight => 30,
            Measure::SidebarMaxPercent => 140,
            Measure::FormLabelPercent => 40,
            Measure::HeadingTitleMaxPercent => 50,
            Measure::MarkRadiusPercent => 25,
            Measure::RadioTitleInset => 20,
            Measure::SidebarRowInset => 16,
            Measure::SidebarInset => 12,
            Measure::SidebarIconGap => 10,
            Measure::SearchEntryChars => 12,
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
            ControlSize::Compact => 24,
        }
    }

    fn text(&self, name: Text) -> u32 {
        match name {
            Text::Body | Text::Mono => 13,
            Text::Title | Text::Brand => 28,
            Text::Heading => 19,
            _ => GnomeHig.text(name),
        }
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::SidebarWidth => 200,
            Measure::SidebarMaxPercent => 100,
            // The sidebar pads only its foot; its rows and search keep their own margins.
            Measure::SidebarInset => 0,
            Measure::NavRowHeight => 36,
            Measure::MinRowHeight => 55,
            // A row is `min-height: 50px`; only a row with a description reaches 55.
            Measure::DescribedRowHeight => 55,
            Measure::SingleRowHeight => 50,
            Measure::AppTileSize => 32,
            Measure::RuleRowMinHeight => 58,
            Measure::RowHeight => 24,
            Measure::ControlHeight => 28,
            Measure::GroupTitleBand => 19,
            Measure::SliderWidth | Measure::SliderPreferredWidth => 150,
            Measure::EntryMinWidth => 96,
            Measure::FilterFieldMinWidth => 180,
            Measure::CardRadius => 3,
            // The page (760 px) less its 28 px side padding on each side.
            Measure::PageColumnMaxWidth => 704,
            // The narrow page pads 14 px at the sides (GNOME: 12).
            Measure::CompactInset => 14,
            _ => GnomeHig.metric(name),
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
    /// The width in pixels of the accent bar a banner or strip carries at its start.
    pub fn accent_bar_px() -> f64 {
        chrome::ACCENT_BAR
            .trim_end_matches("px")
            .parse()
            .expect("the accent bar is a pixel length")
    }

    /// The CSS value of a colour role: a named colour of the theme.
    pub fn color(self, name: Color) -> String {
        match name {
            Color::WindowBackground => "@window_bg_color".to_owned(),
            Color::Text => "@window_fg_color".to_owned(),
            Color::SecondaryText => format!("alpha(@window_fg_color, {SECONDARY_OPACITY})"),
            Color::Outline => "@unfocused_borders".to_owned(),
            Color::Separator => {
                format!("alpha(@window_fg_color, {SEPARATOR_OPACITY})")
            }
            Color::Accent => "@accent_bg_color".to_owned(),
            Color::Danger => "@error_color".to_owned(),
            Color::OnAccent => "@accent_fg_color".to_owned(),
            Color::Field => "@view_bg_color".to_owned(),
            Color::Card => "@card_bg_color".to_owned(),
            Color::Sidebar => "@sidebar_bg_color".to_owned(),
            Color::Inset => "alpha(@window_fg_color, 0.05)".to_owned(),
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
        let mut css = framed(CARD_CLASS, &drawn.card, &card_fill, &border);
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
pub mod xfce;
use css::{
    about_mark, chip, framed, layout_card, overlay_colors, reach_box, shortcut_controls,
    status_strip, toast,
};
