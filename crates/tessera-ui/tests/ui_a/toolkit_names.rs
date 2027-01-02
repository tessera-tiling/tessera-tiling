// SPDX-License-Identifier: GPL-3.0-or-later
//! The closed set of semantic names a provider translates: every role has a name, and the
//! names are the whole of what `tessera-ui` says about chrome.

use std::collections::HashSet;
use tessera_ui::toolkit::names::{Color, ControlSize, Measure, Spacing, Text};

/// Exhaustive on purpose: a new name fails to compile here until `ALL` and the test know it.
fn spacing_index(name: Spacing) -> usize {
    match name {
        Spacing::Page => 0,
        Spacing::Section => 1,
        Spacing::Related => 2,
        Spacing::Tight => 3,
        Spacing::Head => 4,
        Spacing::Banner => 5,
        Spacing::Group => 6,
        Spacing::Heading => 7,
        Spacing::Row => 8,
        Spacing::Help => 9,
        Spacing::HeadingIndent => 10,
        Spacing::RowPadH => 11,
        Spacing::RowPadV => 12,
        Spacing::RuleRowPadH => 13,
        Spacing::CompactIndent => 14,
        Spacing::ControlPadV => 15,
        Spacing::ControlPadH => 16,
        Spacing::Symbol => 17,
        Spacing::PanelInset => 18,
        Spacing::TextInset => 19,
        Spacing::Float => 20,
        Spacing::BelowPagePicture => 21,
        Spacing::NavBand => 22,
        Spacing::ListRowGap => 23,
        Spacing::Stacked => 24,
        Spacing::InlineOption => 25,
        Spacing::InlineOptionLine => 26,
        Spacing::Sheet => 27,
        Spacing::SheetHead => 28,
        Spacing::FilterRow => 29,
        Spacing::Caption => 30,
        Spacing::OptionColumn => 31,
        Spacing::RowDescription => 32,
        Spacing::Keycap => 33,
        Spacing::IconTileGap => 35,
        Spacing::RowCompact => 34,
        Spacing::PageFoot => 36,
    }
}

fn control_size_index(name: ControlSize) -> usize {
    match name {
        ControlSize::Regular => 0,
        ControlSize::Compact => 1,
    }
}

fn text_index(name: Text) -> usize {
    match name {
        Text::Title => 0,
        Text::Brand => 1,
        Text::Heading => 2,
        Text::Body => 3,
        Text::Caption => 4,
        Text::Hint => 5,
        Text::Note => 6,
        Text::Status => 7,
        Text::Subhead => 8,
        Text::Mono => 9,
        Text::CardTitle => 10,
        Text::SheetTitle => 11,
    }
}

fn color_index(name: Color) -> usize {
    match name {
        Color::WindowBackground => 0,
        Color::Text => 1,
        Color::SecondaryText => 2,
        Color::Outline => 3,
        Color::Separator => 4,
        Color::Accent => 5,
        Color::Danger => 6,
        Color::OnAccent => 7,
        Color::Field => 8,
        Color::Card => 9,
        Color::Sidebar => 10,
        Color::Inset => 11,
        Color::Selection => 12,
        Color::OnSelection => 13,
        Color::Surface => 14,
        Color::Hover => 15,
        Color::Focus => 16,
        Color::DisabledText => 17,
        Color::Success => 18,
        Color::Warning => 19,
        Color::OnDanger => 20,
        Color::Overlay => 21,
        Color::OnOverlay => 22,
        Color::OverlayAccent => 23,
        Color::ToastFill => 24,
        Color::ToastErrorFill => 25,
        Color::ToastOsdFill => 26,
    }
}

fn measure_index(name: Measure) -> usize {
    match name {
        Measure::HeaderGap => 0,
        Measure::MinRowHeight => 1,
        Measure::RuleRowMinHeight => 2,
        Measure::MinTextWidth => 3,
        Measure::RowTextCompressionResistance => 4,
        Measure::ButtonCompressionResistance => 5,
        Measure::SidebarWidth => 6,
        Measure::FooterHeight => 7,
        Measure::ValueWidth => 8,
        Measure::SwatchWidth => 68,
        Measure::EntryMinWidth => 57,
        Measure::FilterFieldMinWidth => 64,
        Measure::SelectorWidth => 65,
        Measure::AgentCommandMinWidth => 59,
        Measure::IntroChars => 60,
        Measure::SliderWidth => 9,
        Measure::SliderPreferredWidth => 10,
        Measure::SliderNarrowWidth => 11,
        Measure::PopupMaxWidth => 12,
        Measure::FormDialogWidth => 13,
        Measure::FormDialogMinHeight => 14,
        Measure::WideDialogWidth => 15,
        Measure::CompactInset => 16,
        Measure::CardRadius => 17,
        Measure::CardBorder => 18,
        Measure::CardMinWidth => 19,
        Measure::AreaCardMinWidth => 37,
        Measure::NavRowHeight => 20,
        Measure::NavIconSize => 21,
        Measure::BrandMarkSize => 22,
        Measure::SearchHeight => 23,
        Measure::SearchPopupExtra => 24,
        Measure::TitlebarHeight => 25,
        Measure::SearchResultRows => 26,
        Measure::NavLabelChars => 27,
        Measure::SearchLabelChars => 28,
        Measure::SearchPlaceChars => 29,
        Measure::SearchEntryChars => 30,
        Measure::DescriptionChars => 31,
        Measure::RowDescriptionChars => 61,
        Measure::StateTextChars => 32,
        Measure::PageFadeMillis => 33,
        Measure::HudFadeStepMillis => 34,
        Measure::RowHeight => 35,
        Measure::CharPx => 36,
        Measure::MonitorNameMinWidth => 38,
        Measure::MinTarget => 39,
        Measure::PageColumnMaxWidth => 40,
        Measure::Hairline => 41,
        Measure::ParagraphMaxWidth => 42,
        Measure::HealthBar => 43,
        Measure::DropLine => 69,
        Measure::NumberBoxWidth => 70,
        Measure::IconSide => 44,
        Measure::StatusItemSide => 45,
        Measure::ToastMaxWidth => 46,
        Measure::ControlHeight => 47,
        Measure::SidebarMaxPercent => 48,
        Measure::FormLabelPercent => 49,
        Measure::HeadingTitleMaxPercent => 50,
        Measure::MarkRadiusPercent => 51,
        Measure::RadioTitleInset => 52,
        Measure::SidebarRowInset => 53,
        Measure::SidebarInset => 54,
        Measure::SidebarIconGap => 55,
        Measure::GroupTitleBand => 56,
        Measure::GalleryCardMinWidth => 58,
        Measure::SingleRowHeight => 62,
        Measure::AppTileSize => 63,
        Measure::IdentityCardMinHeight => 66,
        Measure::LicenseSummaryMinHeight => 67,
        Measure::DescribedRowHeight => 71,
        Measure::LicenseFeatureMinHeight => 72,
        Measure::GalleryDialogWidth => 73,
        Measure::FootHelpMinWidth => 74,
        Measure::LevelMinWidth => 75,
    }
}

/// `ALL` lists each name once, in declaration order.
fn assert_complete<T: Copy + std::fmt::Debug>(all: &[T], index: fn(T) -> usize) {
    let indexes: Vec<usize> = all.iter().map(|name| index(*name)).collect();
    assert_eq!(indexes, (0..all.len()).collect::<Vec<_>>(), "{all:?}");
    let distinct: HashSet<String> = all.iter().map(|name| format!("{name:?}")).collect();
    assert_eq!(distinct.len(), all.len());
}

#[test]
fn every_enum_lists_all_of_its_names() {
    assert_complete(Spacing::ALL, spacing_index);
    assert_complete(ControlSize::ALL, control_size_index);
    assert_complete(Text::ALL, text_index);
    assert_complete(Color::ALL, color_index);
    assert_complete(Measure::ALL, measure_index);
}

/// The status-bar mark and its adjacent icon use distinct semantic measures.
#[test]
fn the_macos_table_gives_the_status_bar_mark_a_side_of_its_own() {
    assert_ne!(
        measure_index(Measure::StatusItemSide),
        measure_index(Measure::IconSide)
    );
}

/// Every role reports the named scale it stands for: both tables read the constants of
/// `Text`, so a role that shares a scale with another reads one name only.
#[test]
fn every_role_reads_its_named_scale() {
    assert_eq!(Text::Title.em_permille(), Text::TITLE_EM);
    assert_eq!(Text::Brand.em_permille(), Text::BRAND_EM);
    assert_eq!(Text::Heading.em_permille(), Text::BODY_EM);
    assert_eq!(Text::Body.em_permille(), Text::BODY_EM);
    assert_eq!(Text::CardTitle.em_permille(), Text::CARD_TITLE_EM);
    assert_eq!(Text::SheetTitle.em_permille(), Text::SHEET_TITLE_EM);
    assert_eq!(Text::Caption.em_permille(), Text::CAPTION_EM);
    assert_eq!(Text::Mono.em_permille(), Text::CAPTION_EM);
    assert_eq!(Text::Hint.em_permille(), Text::HINT_EM);
    assert_eq!(Text::Note.em_permille(), Text::NOTE_EM);
    assert_eq!(Text::Status.em_permille(), Text::STATUS_EM);
    assert_eq!(Text::Subhead.em_permille(), Text::SUBHEAD_EM);
    assert_eq!(Text::Title.line_height_permille(), Text::TITLE_LINE);
    for role in Text::ALL {
        if *role != Text::Title {
            assert_eq!(role.line_height_permille(), Text::BODY_LINE, "{role:?}");
        }
    }
}

#[test]
fn every_color_role_has_a_native_entry_in_each_provider_table() {
    use tessera_ui::hud::HudColor;
    use tessera_ui::toolkit::names::{ColorScheme, ColorSpec, DefaultThemePalette, ThemePalette};

    struct HighContrastPalette;
    impl ThemePalette for HighContrastPalette {
        fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
            match (role, scheme) {
                (Color::Accent, ColorScheme::Light) => HudColor {
                    red: 0,
                    green: 90,
                    blue: 200,
                    alpha_percent: 100,
                },
                (Color::Accent, ColorScheme::Dark) => HudColor {
                    red: 130,
                    green: 210,
                    blue: 255,
                    alpha_percent: 100,
                },
                _ => DefaultThemePalette.color(role, scheme),
            }
        }
    }

    assert_eq!(Color::Outline.emphasis_percent(), Some(12));
    assert_eq!(Color::Separator.emphasis_percent(), Some(15));
    assert_eq!(Color::SecondaryText.emphasis_percent(), Some(66));
    assert_ne!(
        Color::Outline.emphasis_percent(),
        Color::Separator.emphasis_percent()
    );

    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for &role in Color::ALL {
            let resolved = ColorSpec::role(role).resolve_with(&DefaultThemePalette, scheme);
            assert_eq!(resolved.alpha_percent, 100, "{role:?} in {scheme:?}");
        }
    }

    // Switching scheme or palette updates resolved colours for the same ColorSpec without rebuild.
    let accent = ColorSpec::role(Color::Accent);
    let light_default = accent.resolve_with(&DefaultThemePalette, ColorScheme::Light);
    let dark_default = accent.resolve_with(&DefaultThemePalette, ColorScheme::Dark);
    let dark_custom = accent.resolve_with(&HighContrastPalette, ColorScheme::Dark);
    assert_ne!(light_default, dark_default);
    assert_ne!(dark_default, dark_custom);

    let outline = ColorSpec::role(Color::Outline);
    assert_ne!(
        outline.resolve_with(&DefaultThemePalette, ColorScheme::Light),
        outline.resolve_with(&DefaultThemePalette, ColorScheme::Dark),
    );
}

/// Secondary text is the text colour at its emphasis percent over a surface: that mix reads at
/// WCAG AA over the surfaces it sits on, in the light and the dark scheme (the Qt pinned scheme,
/// the Plasma window and card colours, and the libadwaita window colours).
#[test]
fn secondary_text_reads_at_aa_over_every_surface() {
    use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

    let share = f64::from(Color::SecondaryText.emphasis_percent().unwrap()) / 100.0;
    let surfaces: [([f64; 3], [f64; 3]); 7] = [
        ([30.0; 3], [252.0; 3]),
        ([252.0; 3], [30.0; 3]),
        ([35.0, 38.0, 41.0], [252.0; 3]),
        ([35.0, 38.0, 41.0], [239.0, 240.0, 241.0]),
        ([252.0; 3], [32.0, 35.0, 38.0]),
        ([0.0; 3], [255.0; 3]),
        ([255.0; 3], [36.0; 3]),
    ];
    for (text, surface) in surfaces {
        let mixed = [0, 1, 2].map(|c| text[c] * share + surface[c] * (1.0 - share));
        let ratio = contrast_ratio(mixed, surface);
        assert!(
            ratio >= AA_NORMAL_TEXT_RATIO,
            "{text:?} at {share} over {surface:?} reads at {ratio:.2}:1"
        );
    }
}

#[test]
fn the_area_segment_style_has_its_declared_name() {
    assert_eq!(
        tessera_ui::toolkit::names::AREA_SEGMENT_STYLE,
        ".tessera-area-segc"
    );
}

#[test]
fn the_application_icon_token_keeps_eighteen_pixels() {
    assert_eq!(tessera_ui::toolkit::names::APPLICATION_ICON_PIXEL, 18);
}
