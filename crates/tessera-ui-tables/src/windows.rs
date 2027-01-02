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
    /// The WinUI ContentDialog template's horizontal content inset, in logical pixels.
    pub const CONTENT_DIALOG_INSET: u32 = 24;

    /// A radio button's round glyph (WinUI `RadioButton`): the 20 epx `OuterEllipse`, a 1 px
    /// outline, and the 12 epx `CheckGlyph` of a chosen one (96 dpi).
    pub const RADIO_GLYPH: u32 = 20;
    pub const RADIO_LINE: u32 = 1;
    pub const RADIO_DOT: u32 = 12;
    /// The space between the glyph and the content (`RadioButtonPadding`, `8,6,0,0`).
    pub const RADIO_CONTENT_GAP: u32 = 8;

    /// The page's 14 px body font at 96 dpi, and the page title: its font at `2em`
    /// (`28 px`), with the height of one of its lines (`36 px`).
    pub const FONT_PIXELS: u32 = 14;
    pub const TITLE_PIXELS: u32 = 28;
    pub const TITLE_LINE: u32 = 36;

    pub const PAGE_TOP_COMPACT: u32 = DesignValues::PAGE_TOP_COMPACT;

    /// The slider control's logical height; its track is 4 px thick.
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

    /// [`DrawnValues::WINDOWS_CARD_STROKE`](tessera_ui::toolkit::drawn::DrawnValues) in the theme
    /// in force: its opacity and its ink, `0x00BBGGRR`.
    #[must_use]
    pub fn card_stroke(dark: bool, contrast: Option<ContrastTheme>) -> (u8, u32) {
        let (ink, alpha) =
            tessera_ui::toolkit::drawn::DrawnValues::WINDOWS_CARD_STROKE[usize::from(dark)];
        contrast.map_or((alpha, Self::colorref(ink)), |theme| {
            (u8::MAX, theme.ink(Color::Separator))
        })
    }

    /// A colour of `tessera-ui` as the `0x00BBGGRR` value GDI takes.
    #[must_use]
    pub const fn colorref(color: tessera_ui::preview::PreviewColor) -> u32 {
        (color.2 as u32) << 16 | (color.1 as u32) << 8 | color.0 as u32
    }

    /// The system inks of the window, `0x00BBGGRR`: primary and secondary text on light,
    /// the dark theme's field, text, secondary text, and the surface of a card on light and dark.
    pub const INK_LIGHT: u32 = 0x0000_0000;
    pub const TEXT_LIGHT: u32 = 0x001b_1b1b;
    pub const MUTED_LIGHT: u32 = 0x005a_5a5a;
    pub const FIELD_DARK: u32 = 0x0038_3838;
    pub const INK_DARK: u32 = 0x00ff_ffff;
    pub const MUTED_DARK: u32 = 0x00c8_c8c8;
    pub const CARD_LIGHT: u32 = 0x00fb_fbfb;
    /// The dark card. An icon tile lays a tenth of the accent over it.
    pub const CARD_DARK: u32 = 0x002b_2b2b;

    /// Live Fluent roles in COLORREF byte order.
    #[must_use]
    pub fn role(role: Color, dark: bool) -> u32 {
        match (role, dark) {
            // A dialog has the ground of the window.
            (Color::WindowBackground | Color::Surface, false) => 0x00f3_f3f3,
            (Color::WindowBackground | Color::Surface, true) => 0x0020_2020,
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
            (
                Color::Accent
                | Color::Selection
                | Color::Focus
                | Color::OnAccent
                | Color::OnSelection,
                _,
            ) => {
                let accent = tessera_ui::accent::windows_raw_accent(dark);
                let [r, g, b, _] = Self::role(Color::Card, dark).to_le_bytes();
                let [r, g, b] =
                    tessera_ui::accent::AccentPaint::new(accent, dark, [r, g, b]).solid_role(role);
                u32::from_le_bytes([r, g, b, 0])
            }
            (Color::OnDanger, false) => 0x00ff_ffff,
            (Color::OnDanger, true) => 0x0000_0000,
            (Color::Danger, false) => 0x001c_2bc4,
            (Color::Danger, true) => 0x00a4_99ff,
            (Color::Field, false) => 0x00ff_ffff,
            (Color::Field, true) => Self::FIELD_DARK,
            (Color::Card, false) => Self::CARD_LIGHT,
            (Color::Card, true) => Self::CARD_DARK,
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
            (Color::OverlayAccent, _) => {
                let raw = tessera_ui::accent::windows_raw_accent(dark);
                let [r, g, b] = tessera_ui::accent::layout_card_fill(raw);
                u32::from_le_bytes([r, g, b, 0])
            }
            (Color::ToastFill, _) => 0x002b_2626,
            (Color::ToastErrorFill, _) => 0x001b_1f5c,
            (Color::ToastOsdFill, _) => 0x0022_2222,
        }
    }

    /// A colour spec as the opaque `0x00BBGGRR` GDI takes: the role of the theme, moved toward
    /// the mix role by its share, then its alpha laid over `under` (GDI fills have no alpha).
    #[must_use]
    pub fn color_over(spec: ColorSpec, dark: bool, under: u32) -> u32 {
        let mut value = Self::role(tessera_ui::accent::solid_base(spec), dark);
        if let Some(mix) = spec.mix {
            value = Self::blend(value, Self::role(mix.with, dark), mix.percent);
        }
        Self::blend(under, value, spec.alpha)
    }

    /// A colour spec over the window of the theme: the common case of a fill on the page.
    #[must_use]
    pub fn color(spec: ColorSpec, dark: bool) -> u32 {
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
            Spacing::Section | Spacing::Head | Spacing::Banner | Spacing::Group => 24,
            Spacing::Related
            | Spacing::Heading
            | Spacing::RowPadH
            | Spacing::RowPadV
            | Spacing::RuleRowPadH
            | Spacing::Stacked
            | Spacing::Sheet
            | Spacing::SheetHead => 8,
            Spacing::Tight | Spacing::Help | Spacing::HeadingIndent | Spacing::ListRowGap => 4,
            Spacing::CompactIndent => 44,
            _ => DesignValues::spacing(name),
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
        DesignValues::control_size(name)
    }

    /// Line heights of the Windows 11 type ramp (Segoe UI Variable): Title 28/36 is the page
    /// title, Subtitle 20/28 the section heading, Body 14/20, Caption 12/16.
    fn text(&self, name: Text) -> u32 {
        match name {
            Text::Title | Text::Brand => Self::TITLE_LINE,
            Text::Heading | Text::Body | Text::Mono => 20,
            _ => DesignValues::text(name),
        }
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::HeaderGap => 0,
            Measure::MinRowHeight | Measure::DescribedRowHeight => 71,
            Measure::SingleRowHeight => 62,
            Measure::RuleRowMinHeight => {
                tessera_ui::toolkit::drawn::DrawnValues::for_design(
                    tessera_ui::provider::Design::Windows,
                )
                .rules
                .row_min_height
            }
            Measure::MinTextWidth
            | Measure::RowTextCompressionResistance
            | Measure::ButtonCompressionResistance
            | Measure::ValueWidth
            | Measure::CardMinWidth => 200,
            Measure::FooterHeight | Measure::SearchHeight | Measure::ControlHeight => 32,
            Measure::EntryMinWidth => 160,
            Measure::PopupMaxWidth => 320,
            Measure::GalleryDialogWidth => 548,
            Measure::CardRadius => 4,
            Measure::GroupTitleBand => self.text(Text::Heading),
            Measure::NavRowHeight => 38,
            Measure::NavIconSize => 16,
            Measure::TitlebarHeight => 34,
            Measure::SearchResultRows | Measure::SidebarInset => 8,
            Measure::BrandMarkSize => 48,
            Measure::RowHeight => 26,
            Measure::CharPx => 7,
            Measure::PageColumnMaxWidth => 928,
            Measure::ParagraphMaxWidth => 240,
            _ => DesignValues::metric(name).expect("remaining measures are core-owned"),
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
mod spacing_tests {
    use super::{Spacing, TranslationTable, Win32Translation};

    #[test]
    fn sheet_spacing_is_independent_of_the_native_dialog_inset() {
        assert_eq!(Win32Translation.spacing(Spacing::Sheet), 8);
        assert_eq!(Win32Translation::CONTENT_DIALOG_INSET, 24);
    }

    #[test]
    fn gallery_fits_native_dialog_without_changing_other_wide_sheets() {
        use tessera_ui::preferences::pages::dialogs::{add_to_cycle, window_id};
        use tessera_ui::toolkit::drawn::DrawnValues;
        use tessera_ui::toolkit::layout::dialog_size;
        use tessera_ui::toolkit::names::Measure;

        let gallery = add_to_cycle(&window_id(), &[], &DrawnValues::DEFAULT);
        assert_eq!(dialog_size(&gallery.layout, &Win32Translation).width, 548);
        assert_eq!(Win32Translation.metric(Measure::WideDialogWidth), 640);
    }
}

/// The colours of a contrast theme of Windows, `0x00BBGGRR` as the system answers them. The user
/// chose them, so a role takes one of them as it is: never a blend, a tint or a value of Tessera.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContrastTheme {
    pub window: u32,
    pub window_text: u32,
    pub highlight: u32,
    pub highlight_text: u32,
    pub gray_text: u32,
}

impl ContrastTheme {
    /// The colour of a text, a glyph or a line of `role`: all of them read on the window, but for
    /// what stands on the accent.
    #[must_use]
    pub const fn ink(self, role: Color) -> u32 {
        match role {
            Color::DisabledText => self.gray_text,
            Color::OnAccent | Color::OnSelection => self.highlight_text,
            _ => self.window_text,
        }
    }

    /// The colours of the theme for what stands on a row of the fill and the ink `pair`.
    #[must_use]
    pub const fn on_row(self, pair: (Color, Color)) -> Self {
        let ink = self.ink(pair.1);
        Self {
            window: self.fill(ColorSpec::role(pair.0)),
            window_text: ink,
            gray_text: ink,
            ..self
        }
    }

    /// Whether the window of the theme is darker than its text.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        const fn light(bgr: u32) -> u32 {
            (bgr & 0xff) * 3 + (bgr >> 8 & 0xff) * 6 + (bgr >> 16 & 0xff)
        }
        light(self.window) < light(self.window_text)
    }

    /// The colour of a surface of `spec`: the highlight for a whole accent, else the window. A
    /// tint is the window too, because the text on it is the text of the window.
    #[must_use]
    pub const fn fill(self, spec: ColorSpec) -> u32 {
        match spec.role {
            Color::Accent | Color::Selection | Color::Focus | Color::OverlayAccent
                if spec.alpha >= 100 && spec.mix.is_none() =>
            {
                self.highlight
            }
            _ => self.window,
        }
    }
}

#[cfg(test)]
mod color_tests {
    use super::Win32Translation as T;
    use tessera_ui::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::{Color, ColorSpec};
    use tessera_ui::wcag::contrast_ratio;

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

    /// The card of the core is translucent; over the window it is the card of the theme.
    #[test]
    fn the_card_fill_over_the_window_is_the_card_role() {
        let fill = DrawnValues::for_design(Design::Windows).card.fill;
        assert_eq!(T::color(fill.light, false), T::role(Color::Card, false));
        assert_eq!(T::color(fill.dark, true), T::role(Color::Card, true));
    }

    /// The prototype lays white at 6 percent over its dark card for a field and a key cap.
    #[test]
    fn the_dark_field_is_a_wash_over_the_dark_card() {
        let card = T::role(Color::Card, true);
        assert_eq!(T::role(Color::Field, true), T::blend(card, T::INK_DARK, 6));
    }

    #[test]
    fn a_free_permission_level_stands_out_from_its_card_and_from_the_chosen_one() {
        let bytes = |value: u32| {
            let [r, g, b, _] = value.to_le_bytes();
            [r, g, b].map(f64::from)
        };
        let (track, chosen, _) = DrawnValues::for_design(Design::Windows).levels();
        for dark in [false, true] {
            let free = T::role(track, dark);
            assert_ne!(free, T::role(Color::Card, dark), "dark={dark}");
            let chosen = T::role(chosen, dark);
            assert!(
                contrast_ratio(bytes(free), bytes(chosen)) >= 3.0,
                "dark={dark}"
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

#[cfg(test)]
mod contrast_tests {
    use super::{ContrastTheme, Win32Translation as T};
    use tessera_ui::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::{Color, Tint};

    /// The five colours of a contrast theme, each different.
    const CONTRAST: ContrastTheme = ContrastTheme {
        window: 0x0010_1010,
        window_text: 0x0020_f0e0,
        highlight: 0x0030_3030,
        highlight_text: 0x0040_4040,
        gray_text: 0x0050_5050,
    };

    /// `#0F000000` and `#19000000` of WinUI 2.7.2; a contrast theme keeps the colours of its text,
    /// also for a text in the accent colour.
    #[test]
    fn the_card_stroke_and_the_accent_text_are_those_of_fluent_or_of_the_contrast_theme() {
        let theme = CONTRAST;
        assert_eq!(T::card_stroke(false, None), (0x0F, 0));
        assert_eq!(T::card_stroke(true, None), (0x19, 0));
        for dark in [false, true] {
            assert_eq!(T::card_stroke(dark, Some(theme)), (0xFF, theme.window_text));
        }
        assert_eq!(theme.ink(Color::Accent), theme.window_text);
        // `SystemAccentColorDark2` and `SystemAccentColorLight3`.
        assert_eq!(DrawnValues::WINDOWS_ACCENT_TEXT_STEP, [-2, 3]);
    }

    /// A tint cannot show there, so the row takes the highlight, and every ink on it the text of the
    /// highlight. The row that records a shortcut is not picked and keeps the window.
    #[test]
    fn a_picked_row_takes_the_highlight_pair_of_a_contrast_theme() {
        let drawn = DrawnValues::for_design(Design::Windows);
        let pair = drawn
            .windows_contrast_row(drawn.selected_fill())
            .expect("a picked row has a pair");
        let row = CONTRAST.on_row(pair);
        assert_eq!(row.window, CONTRAST.highlight);
        for ink in [
            Color::Text,
            Color::SecondaryText,
            Color::DisabledText,
            Color::Accent,
        ] {
            assert_eq!(row.ink(ink), CONTRAST.highlight_text, "{ink:?}");
        }
        assert_eq!(drawn.windows_contrast_row(Tint::RECORDING_ROW_FILL), None);
    }
}
