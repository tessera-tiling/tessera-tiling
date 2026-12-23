// SPDX-License-Identifier: GPL-3.0-or-later
//! The name → native value table of Win32: the only file of this library with a native
//! design value (`toolkit::native_exceptions::TRANSLATION_TABLES`).
//!
//! `tessera-ui` gives chrome names (`Spacing`, `ControlSize`, `Text`, `Measure`); Win32 has
//! no container to place nodes, so [`Win32Translation`] feeds `toolkit::layout::solve`
//! with the value Fluent / Windows 11 gives each name, in logical pixels at 96 dpi
//! (`BASE_DPI`). The realizer converts to device pixels at one border.

use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::{ShellFrame, Size, TranslationTable};
use tessera_ui::toolkit::names::{Color, ColorSpec, ControlSize, Measure, Spacing, Text};

// Virtual-key codes (winuser.h), the one table of the crate; neutral files match keys on them.
pub const VK_BACK: u32 = 0x08;
pub const VK_TAB: u32 = 0x09;
pub const VK_RETURN: u32 = 0x0D;
pub const VK_SHIFT: u32 = 0x10;
pub const VK_CONTROL: u32 = 0x11;
pub const VK_MENU: u32 = 0x12;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_SPACE: u32 = 0x20;
pub const VK_UP: u32 = 0x26;
pub const VK_DOWN: u32 = 0x28;
pub const VK_LWIN: u32 = 0x5B;
pub const VK_RWIN: u32 = 0x5C;
pub const VK_PAGE_UP: u32 = 0x21;
pub const VK_PAGE_DOWN: u32 = 0x22;
pub const VK_END: u32 = 0x23;
pub const VK_HOME: u32 = 0x24;
pub const VK_LEFT: u32 = 0x25;
pub const VK_RIGHT: u32 = 0x27;
pub const VK_INSERT: u32 = 0x2D;
pub const VK_DELETE: u32 = 0x2E;
pub const VK_F1: u32 = 0x70;

/// Fluent / Win32 by name.
#[derive(Clone, Copy, Debug, Default)]
pub struct Win32Translation;

impl Win32Translation {
    /// The width of the ring that marks the card of the area the list shows (`RING_OUTLINE`
    /// of the other libraries): the 2 px focus-visual stroke of Fluent, at 96 dpi.
    pub const RING_OUTLINE: u32 = 2;

    /// A radio button's round glyph (WinUI `RadioButton`): the 20 epx `OuterEllipse`, a 1 px
    /// outline, and the 12 epx `CheckGlyph` of a chosen one (96 dpi).
    pub const RADIO_GLYPH: u32 = 20;
    pub const RADIO_LINE: u32 = 1;
    pub const RADIO_DOT: u32 = 12;

    /// The chevron of an expander header (Fluent `Expander`): a 12 px glyph at 96 dpi.
    pub const CHEVRON_GLYPH: u32 = 12;

    /// The page's 14 px body font at 96 dpi, and the page title: its font at `2em`
    /// (`28 px`), with the height of one of its lines (`36 px`).
    pub const FONT_PIXELS: u32 = 14;
    pub const TITLE_PIXELS: u32 = 28;
    pub const TITLE_LINE: u32 = 36;

    /// The space above a page's title (`.page` `padding-top`, 22 px, less the line box the 28 px title has over the prototype's): 18 px, 16 px in the narrow form.
    pub const PAGE_TOP: u32 = 18;
    pub const PAGE_TOP_COMPACT: u32 = 16;

    /// The slider control's logical height; its track is 4 px thick.
    pub const NUMBER_BOX_WIDTH: u32 = 76;
    pub const SLIDER_HEIGHT: u32 = 16;

    /// The switch: a 40x20 px
    /// track. The width is what `chrome` adds beside the label of a switch; the height is its own.
    pub const SWITCH_SIZE: Size = Size {
        width: 40,
        height: 20,
    };

    /// The layout columns (the shared `.cycle-box`): 312 px wide, and the 552.89 px of their
    /// height as the whole pixel (553) every height of this table is stated in.
    pub const LAYOUT_COLUMN_SIZE: Size = Size {
        width: 312,
        height: 553,
    };

    /// The horizontal padding of a search result, and the vertical one of the "nothing found"
    /// text, in logical px at 96 dpi.
    pub const ITEM_PAD: u32 = 9;
    pub const EMPTY_PAD: u32 = 8;

    /// How much of the row's ink a card's line takes, in percent: the 1 px `--line` of the
    /// Reads as the row's ink at 9 % over the card's fill.
    pub const CARD_LINE_PERCENT: u32 = 9;

    /// What a WinUI `NavigationViewItem` keeps around the row it paints
    /// (`NavigationViewItemButtonMargin`, `4,2`), and what the `NavigationView` template keeps
    /// under its pane footer.
    pub const NAV_ROW_MARGIN_INLINE: u32 = 4;
    pub const NAV_ROW_MARGIN_BLOCK: u32 = 2;
    pub const PANE_FOOTER_GAP: u32 = 4;

    /// The fallback face of the Fluent type ramp, present on every Windows.
    pub const FALLBACK_FACE: &str = "Segoe UI";
    /// The face of the Fluent type ramp on Windows 11, absent on Windows 10.
    pub const VARIABLE_FACE: &str = "Segoe UI Variable Text";

    /// The `--line` of the prototype for a brush that takes alpha: its opacity and its ink,
    /// `0x00BBGGRR`.
    #[must_use]
    pub const fn line(dark: bool) -> (u8, u32) {
        let ink = if dark {
            Self::INK_DARK
        } else {
            Self::INK_LIGHT
        };
        (((Self::CARD_LINE_PERCENT * 255 + 50) / 100) as u8, ink)
    }

    /// A colour of `tessera-ui` as the `0x00BBGGRR` value GDI takes.
    #[must_use]
    pub const fn colorref(color: tessera_ui::preview::PreviewColor) -> u32 {
        (color.2 as u32) << 16 | (color.1 as u32) << 8 | color.0 as u32
    }

    /// The system inks of the window, `0x00BBGGRR`: primary and secondary text on light,
    /// the dark theme's field, text, secondary text, the surface of a card on light, and the
    /// light and dark accents.
    pub const INK_LIGHT: u32 = 0x0000_0000;
    pub const TEXT_LIGHT: u32 = 0x001b_1b1b;
    pub const MUTED_LIGHT: u32 = 0x005a_5a5a;
    pub const FIELD_DARK: u32 = 0x003a_3a3a;
    pub const INK_DARK: u32 = 0x00ff_ffff;
    pub const MUTED_DARK: u32 = 0x00c8_c8c8;
    pub const CARD_LIGHT: u32 = 0x00fb_fbfb;
    pub const ACCENT_LIGHT: u32 = 0x00b8_5f00;
    pub const ACCENT_DARK: u32 = 0x00ff_cd60;

    /// The system colour a role names in the light or the dark theme, `0x00BBGGRR`: the one
    /// fixed table of this library (Fluent, Windows 11). The accent roles share one value; the
    /// spec's alpha and mix tell them apart.
    #[must_use]
    pub const fn role(role: Color, dark: bool) -> u32 {
        match (role, dark) {
            (Color::WindowBackground, false) => 0x00f3_f3f3,
            (Color::WindowBackground, true) => 0x0020_2020,
            (Color::Text, false) => Self::TEXT_LIGHT,
            (Color::Text, true) => Self::INK_DARK,
            (Color::SecondaryText, false) => Self::MUTED_LIGHT,
            (Color::SecondaryText, true) => Self::MUTED_DARK,
            (Color::DisabledText, false) => 0x00a0_a0a0,
            (Color::DisabledText, true) => 0x0078_7878,
            (Color::Separator, false) => 0x00e5_e5e5,
            (Color::Separator, true) => 0x003d_3d3d,
            (Color::Outline, dark) => {
                let percent = match Color::Outline.emphasis_percent() {
                    Some(percent) => percent,
                    None => panic!("Outline must have an emphasis percentage"),
                };
                Self::blend(
                    Self::role(Color::WindowBackground, dark),
                    Self::role(Color::Text, dark),
                    percent,
                )
            }
            (Color::Accent | Color::Selection | Color::Focus, false) => Self::ACCENT_LIGHT,
            (Color::Accent | Color::Selection | Color::Focus, true) => Self::ACCENT_DARK,
            (Color::OnAccent | Color::OnDanger, false) => 0x00ff_ffff,
            (Color::OnAccent | Color::OnDanger, true) => 0x0000_0000,
            (Color::OnSelection, false) => 0x00ff_ffff,
            (Color::OnSelection, true) => 0x0000_0000,
            (Color::Danger, false) => 0x001c_2bc4,
            (Color::Danger, true) => 0x00a4_99ff,
            (Color::Field, false) => 0x00ff_ffff,
            (Color::Field | Color::Card, true) => Self::FIELD_DARK,
            (Color::Surface, false) => 0x00ff_ffff,
            (Color::Surface, true) => Self::FIELD_DARK,
            (Color::Card, false) => Self::CARD_LIGHT,
            (Color::Sidebar, false) => 0x00ee_eeee,
            (Color::Sidebar, true) => 0x001f_1f1f,
            (Color::Inset | Color::Hover, false) => 0x00f0_f0f0,
            (Color::Inset | Color::Hover, true) => 0x0038_3838,
            (Color::Success, false) => 0x000f_7b0f,
            (Color::Success, true) => 0x005f_cb6c,
            (Color::Warning, false) => 0x0000_5d9d,
            (Color::Warning, true) => 0x0000_e1fc,
            // The HUD pair, the same in both themes (0x00BBGGRR).
            (Color::Overlay, _) => 0x001f_1c1c,
            (Color::OnOverlay, _) => 0x00ff_ffff,
            (Color::OverlayAccent, _) => 0x00c8_d65f,
            (Color::ToastFill, _) => 0x002b_2626,
            (Color::ToastErrorFill, _) => 0x001b_1f5c,
            (Color::ToastOsdFill, _) => 0x0022_2222,
        }
    }

    /// A colour spec as the opaque `0x00BBGGRR` GDI takes: the role of the theme, moved toward
    /// the mix role by its share, then its alpha laid over `under` (GDI fills have no alpha).
    #[must_use]
    pub const fn color_over(spec: ColorSpec, dark: bool, under: u32) -> u32 {
        let mut value = Self::role(spec.role, dark);
        if let Some(mix) = spec.mix {
            value = Self::blend(value, Self::role(mix.with, dark), mix.percent);
        }
        Self::blend(under, value, spec.alpha)
    }

    /// A colour spec over the window of the theme: the common case of a fill on the page.
    #[must_use]
    pub const fn color(spec: ColorSpec, dark: bool) -> u32 {
        Self::color_over(spec, dark, Self::role(Color::WindowBackground, dark))
    }

    /// `from` moved `percent` of the way to `to`, per channel, rounded.
    pub const fn blend(from: u32, to: u32, percent: u8) -> u32 {
        let percent = if percent > 100 { 100 } else { percent as u32 };
        let mut out = 0;
        let mut shift = 0;
        while shift < 24 {
            let a = (from >> shift) & 0xFF;
            let b = (to >> shift) & 0xFF;
            out |= ((a * (100 - percent) + b * percent + 50) / 100) << shift;
            shift += 8;
        }
        out
    }

    /// Text on the accent fill (`Color::OnAccent`): white on the light accent, the dark navy
    /// of Fluent's `TextOnAccentFillColorPrimary` on the light-blue dark accent (>= 4.5:1).
    pub const ON_ACCENT_LIGHT: u32 = 0x00ff_ffff;

    pub const ON_ACCENT_DARK: u32 = 0x004f_3400;

    /// The text of the light tray menu (`#1d1d1f`), opaque, `0xAABBGGRR`: the popup stays light
    /// whatever the apps theme says.
    pub const MENU_INK: u32 = 0xFF1D_1D1F;

    /// What a control adds around its text: the glyph of a switch or a radio button, the
    /// padding of a button or a field (Fluent control padding: 11 px across, 5 px along).
    pub const fn chrome(self, kind: NodeKind) -> Size {
        match kind {
            NodeKind::Switch => Size {
                width: Self::SWITCH_SIZE.width,
                height: 0,
            },
            NodeKind::Radio => Size {
                width: 20,
                height: 0,
            },
            NodeKind::ShortcutRecorder => Size {
                width: 24,
                height: 10,
            },
            NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::Link
            | NodeKind::Chip
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Search
            | NodeKind::Choice
            | NodeKind::MenuButton => Size {
                width: 22,
                height: 10,
            },
            _ => Size {
                width: 0,
                height: 0,
            },
        }
    }
}

impl TranslationTable for Win32Translation {
    /// A row of a page is a card of its own, set apart by the core's tight space.
    fn row_cards(&self) -> bool {
        true
    }

    /// Fluent spacing ramp; the page margin is 36 logical pixels.
    fn spacing(&self, name: Spacing) -> u32 {
        match name {
            Spacing::Page => 36,
            Spacing::Section => 24,
            Spacing::Related => 8,
            Spacing::Tight => 4,
            // The head of a page, a banner and the groups of a page stand apart like sections.
            Spacing::Head | Spacing::Banner | Spacing::Group => 24,
            Spacing::Row | Spacing::RowCompact => DesignValues::spacing(name),
            // A heading and the padding of a row read as one group.
            Spacing::Heading | Spacing::RowPadH | Spacing::RowPadV | Spacing::RuleRowPadH => 8,
            // The help line under a title, the inset of a heading and the second line of a row
            // in the compact form take the tightest space.
            Spacing::Help | Spacing::HeadingIndent | Spacing::CompactIndent => 4,
            Spacing::ControlPadV => 10,
            Spacing::ControlPadH => 12,
            Spacing::Symbol => 6,
            Spacing::PanelInset => 10,
            Spacing::TextInset => 9,
            Spacing::Float => 14,
            Spacing::BelowPagePicture => 14,
            Spacing::NavBand => 4,
            // The rows of a group are cards of their own, 4 px apart (`.list { gap: 4px }`).
            Spacing::ListRowGap => 4,
            Spacing::Stacked => 8,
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
            Spacing::Sheet | Spacing::SheetHead => 8,
        }
    }

    /// Top spacing of the page column on Windows.
    fn shell_frame(&self, role: ShellFrame) -> u32 {
        match role {
            ShellFrame::PageBlock => 22,
            ShellFrame::TreeGap => 10,
            ShellFrame::SelectorMargin => 18,
            ShellFrame::SelectorHeight => 33,
        }
    }

    /// The height of a standard Windows 11 control (32 px) and of its compact form (24 px).
    fn control_size(&self, name: ControlSize) -> u32 {
        match name {
            ControlSize::Regular => 32,
            ControlSize::Compact => 24,
        }
    }

    /// Line heights of the Windows 11 type ramp (Segoe UI Variable): Title 28/36 is the page
    /// title, Subtitle 20/28 the section heading, Body 14/20, Caption 12/16.
    fn text(&self, name: Text) -> u32 {
        match name {
            Text::Title | Text::Brand => Self::TITLE_LINE,
            Text::Heading => 20,
            Text::CardTitle => 23,
            Text::SheetTitle => 24,
            Text::Body | Text::Mono => 20,
            Text::Caption | Text::Hint | Text::Note | Text::Status | Text::Subhead => 16,
        }
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            // Sidebar and page start at the title bar's foot: its own padding
            // (`.sidebar`, `.page`) is the only space under it.
            Measure::HeaderGap => 0,
            // A Windows 11 settings card is 70.55 px tall at its least.
            Measure::MinRowHeight => 71,
            // A row that carries a description under its title is as tall as the settings card
            // of Windows 11: the description's line stands inside the card's own insets.
            Measure::DescribedRowHeight => 71,
            // `.list>.row` on Windows: a single-line row is 62 px.
            Measure::SingleRowHeight => 62,
            // `.app-ic`: a 32 px square.
            Measure::AppTileSize => 32,
            // A rule row is 88.8 px tall.
            Measure::RuleRowMinHeight => 58,
            // The text of a row keeps the width of a column of values.
            Measure::MinTextWidth => 200,
            // How hard a label resists being squeezed: the room it keeps.
            Measure::RowTextCompressionResistance => 200,
            Measure::ButtonCompressionResistance => 200,
            // The navigation pane of the Settings app.
            Measure::SidebarWidth => 250,
            Measure::FooterHeight => 32,
            Measure::ValueWidth => 200,
            Measure::SwatchWidth => 50,
            // A whole number beside its title keeps the value column's NumberBox.
            Measure::NumberBoxWidth => 200,
            Measure::EntryMinWidth => 160,
            Measure::FilterFieldMinWidth => 180,
            // The core owns this width; this library does not pick another.
            Measure::SelectorWidth => 158,
            Measure::AgentCommandMinWidth => 160,
            // `.page-head p`: 62ch.
            Measure::IntroChars => 62,
            // A Windows 11 slider is 150 px wide.
            Measure::SliderWidth => 150,
            // The slider already has this width, so its look does not change.
            Measure::SliderPreferredWidth => 150,
            // The slider has no narrow form in Windows; it keeps the width of the slider.
            Measure::SliderNarrowWidth => 150,
            Measure::PopupMaxWidth => 320,
            Measure::CompactInset => 12,
            // Fluent card/control corner radius and the 1 px card stroke.
            Measure::CardRadius => 4,
            Measure::CardBorder => 1,
            // The native group draws its title in the heading type at the top of its own frame:
            // the band above its children is the line height of that heading.
            Measure::GroupTitleBand => self.text(Text::Heading),
            // A card is as wide as a column of values.
            Measure::CardMinWidth => 200,
            Measure::GalleryCardMinWidth => 130,
            // A card of the areas board and the monitor name before a cell of the layouts table.
            Measure::AreaCardMinWidth => 170,
            // A `NavigationViewItem` is 38 px tall with a 16 px icon, an `AutoSuggestBox` 32 px,
            // a Windows 11 title bar 34 px.
            Measure::NavRowHeight => 38,
            Measure::NavIconSize => 16,
            Measure::SearchHeight => 32,
            Measure::SearchPopupExtra => 140,
            Measure::TitlebarHeight => 34,
            Measure::SearchResultRows => 8,
            Measure::NavLabelChars => 30,
            Measure::SearchLabelChars => 22,
            Measure::SearchPlaceChars => 16,
            Measure::SearchEntryChars => 12,
            // `.page-head p`: 62ch.
            Measure::DescriptionChars => 62,
            // `.copy>p`: 64ch.
            Measure::RowDescriptionChars => 64,
            Measure::StateTextChars => 24,
            // The sheets a dialog opens with: the form of the rule editor and the wide one.
            Measure::FormDialogWidth => 520,
            Measure::FormDialogMinHeight => 648,
            Measure::WideDialogWidth => 640,
            // The application's mark in the identity card: the large icon size of the shell.
            Measure::BrandMarkSize => 48,
            Measure::IdentityCardMinHeight => 130,
            Measure::LicenseSummaryMinHeight => 113,
            Measure::PageFadeMillis => 160,
            Measure::HudFadeStepMillis => 16,
            // The row of the Win32 page: a 12 px font line plus its padding.
            Measure::RowHeight => 26,
            // An average character of the page's 12 px font: 3/5 of it, rounded down.
            Measure::CharPx => 7,
            Measure::MonitorNameMinWidth => 64,
            // Windows touch targeting guidance sets 40 x 40 epx for touch only; a pointer target keeps
            // the WCAG 2.2 SC 2.5.8 floor of 24 x 24 px.
            // https://learn.microsoft.com/windows/apps/design/input/guidelines-for-targeting
            Measure::MinTarget => 24,
            // Wide page cap: 1000 px less 36 px side padding on each side: 928.
            Measure::PageColumnMaxWidth => 928,
            Measure::Hairline => 1,
            // The three cards of the Layouts gallery take one line of the 704 px column: a
            // paragraph of a card wraps at this width.
            Measure::ParagraphMaxWidth => 240,
            // The bar of the failure band (`inset 4px 0`) and the 16 px icon of the tree.
            Measure::HealthBar => 4,
            Measure::DropLine => 2,
            Measure::IconSide => 16,
            // The side of the tray icon: the small icon size of the shell (`SM_CXSMICON`,
            // `util::small_icon_side`), 16 px at the 96 dpi this table states values at.
            Measure::StatusItemSide => 16,
            // `.toast`: 560 px.
            Measure::ToastMaxWidth => 560,
            Measure::ControlHeight => 32,
            Measure::SidebarMaxPercent => 140,
            Measure::FormLabelPercent => 40,
            Measure::HeadingTitleMaxPercent => 50,
            Measure::MarkRadiusPercent => 25,
            Measure::RadioTitleInset => 20,
            Measure::SidebarRowInset => 16,
            Measure::SidebarInset => 8,
            Measure::SidebarIconGap => 10,
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(Measure::RuleRowMinHeight) + self.metric(Measure::Hairline)
    }

    fn one_control(&self, _look: Look) -> bool {
        false
    }

    fn page_head_in_list(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod color_tests {
    use super::Win32Translation as T;
    use tessera_ui::toolkit::names::{Color, ColorSpec};

    #[test]
    fn a_role_at_full_opacity_is_the_theme_value_in_both_themes() {
        for dark in [false, true] {
            for role in Color::ALL {
                assert_eq!(T::color(ColorSpec::role(*role), dark) & !0xFF_FFFF, 0);
                assert_eq!(
                    T::color_over(ColorSpec::role(*role), dark, 0x0012_3456),
                    T::role(*role, dark)
                );
            }
        }
    }

    #[test]
    fn outline_is_twelve_percent_text_over_window_background() {
        let percent = Color::Outline.emphasis_percent().unwrap();
        for dark in [false, true] {
            let expected = T::blend(
                T::role(Color::WindowBackground, dark),
                T::role(Color::Text, dark),
                percent,
            );
            assert_eq!(T::role(Color::Outline, dark), expected);
            assert_ne!(
                T::role(Color::Outline, dark),
                T::role(Color::Separator, dark)
            );
        }
    }

    #[test]
    fn every_color_role_has_a_native_entry_in_each_provider_table() {
        for dark in [false, true] {
            for &role in Color::ALL {
                let value = T::role(role, dark);
                assert_eq!(value & !0xFF_FFFF, 0, "{role:?} dark={dark}");
            }
        }
        for role in [
            Color::WindowBackground,
            Color::Text,
            Color::Outline,
            Color::Accent,
        ] {
            let spec = ColorSpec::role(role);
            assert_ne!(
                T::color(spec, false),
                T::color(spec, true),
                "{role:?} must update when theme changes"
            );
        }
    }

    #[test]
    fn alpha_lays_the_role_over_what_is_under_it() {
        let spec = ColorSpec::role(Color::Text);
        assert_eq!(
            T::color_over(spec.alpha(0), false, 0x0012_3456),
            0x0012_3456
        );
        assert_eq!(
            T::color_over(ColorSpec::role(Color::OnOverlay).alpha(50), false, 0),
            0x0080_8080
        );
    }

    #[test]
    fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
        use tessera_ui::wcag::contrast_ratio;
        // `0x00BBGGRR` to sRGB channels.
        let rgb = |colorref: u32| {
            [
                f64::from((colorref & 0xff) as u8),
                f64::from(((colorref >> 8) & 0xff) as u8),
                f64::from(((colorref >> 16) & 0xff) as u8),
            ]
        };
        let pairs = [
            (Color::Text, Color::WindowBackground),
            (Color::OnAccent, Color::Accent),
            (Color::OnSelection, Color::Selection),
            (Color::OnOverlay, Color::Overlay),
        ];
        for dark in [false, true] {
            for (foreground, background) in pairs {
                let ratio = contrast_ratio(
                    rgb(T::role(foreground, dark)),
                    rgb(T::role(background, dark)),
                );
                assert!(
                    ratio >= 4.5,
                    "{foreground:?} on {background:?} (dark={dark}): {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn a_full_mix_is_the_second_role() {
        let spec = ColorSpec::role(Color::Text).mixed(Color::Danger, 100);
        assert_eq!(T::color(spec, true), T::role(Color::Danger, true));
        let none = ColorSpec::role(Color::Text).mixed(Color::Danger, 0);
        assert_eq!(T::color(none, true), T::role(Color::Text, true));
    }
}
