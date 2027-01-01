// SPDX-License-Identifier: GPL-3.0-or-later
//! Product design values shared by UI providers.

use super::component::Look;
use super::layout::Weight;
use super::names::{ControlSize, Measure, Spacing, Text};
use crate::Platform;

/// Product-owned dimensions; provider tables translate native-only metrics locally.
pub struct DesignValues;

impl DesignValues {
    /// How much of the text colour the ground of a libadwaita field takes.
    #[must_use]
    pub const fn adwaita_field_tint(dark: bool) -> f64 {
        if dark { 0.08 } else { 0.06 }
    }

    /// The outline inside the edge of a chosen permission level.
    pub const LEVEL_OUTLINE_PX: f64 = 1.5;
    pub const ADWAITA_TRACK_TINT: f64 = 0.12;
    pub const ADWAITA_ACTIVE_TINT: f64 = 0.08;
    pub const ADWAITA_ACTION_WEIGHT: Weight = Weight::Semibold;
    pub const ADWAITA_LABEL_WEIGHT: Weight = Weight::Medium;
    pub const ADWAITA_VALUE_WEIGHT: Weight = Weight::Regular;
    pub const ADWAITA_AREA_NAME_WEIGHT: Weight = Weight::Heading;
    pub const NAV_SELECTED_WEIGHT: Weight = Weight::Semibold;
    pub const NAV_CAPTION_WEIGHT: Weight = Weight::Heading;
    pub const NAV_CAPTION_TRACKING_EM: f64 = 0.08;
    pub const ADWAITA_NAV_CAPTION_EM: f64 = 0.78;
    pub const XFCE_NAV_CAPTION_PX: u8 = 10;
    pub const XFCE_DESCRIPTION_FONT_PERCENT: u32 = Text::CAPTION_EM / 10;
    pub const ICED_MIN_LINE_PX: f32 = 18.0;
    pub const ICED_BODY_PX: f32 = 16.0;
    pub const ICED_TITLE_PX: f32 = 28.0;
    pub const ICED_KEYCAP_WEIGHT: Weight = Weight::Medium;
    pub const FOLD_NAME_ROLE: Text = Text::Body;
    pub const FOLD_SUMMARY_ROLE: Text = Text::Hint;
    pub const QT_BODY_POINTS: f64 = 10.125;
    pub const QT_NAV_CAPTION_POINTS: f64 = 8.25;
    pub const QT_TITLE_EM: f64 = 1.35;
    pub const QT_HEALTH_STATUS_EM: f64 = 0.82;
    pub const QT_TAG_EM: f64 = 0.78;
    pub const WINDOWS_PAGE_TITLE_PX: u32 = 18;
    pub const WINDOWS_ROW_TITLE_WEIGHT: Weight = Weight::Medium;
    pub const WINDOWS_RADIO_ROW_HEIGHT_PX: u32 = 38;
    pub const WINDOWS_SIDEBAR_CAPTION_WEIGHT: Weight = Weight::Semibold;

    pub const fn iced_sans_face(platform: Platform) -> &'static str {
        match platform {
            Platform::MacOs => "Helvetica",
            Platform::Windows => "Segoe UI",
            Platform::Linux => "DejaVu Sans",
        }
    }

    pub fn qt_line_px(points: f64) -> f64 {
        (points * 4.0 / 3.0 * (f64::from(Text::BODY_LINE) / 1000.0)).round()
    }

    /// The height in whole pixels of one line of the page title on Qt.
    pub fn qt_title_line_px(body_points: f64) -> f64 {
        let line = f64::from(Text::TITLE_LINE) / 1000.0;
        (body_points * Self::QT_TITLE_EM * 4.0 / 3.0 * line).ceil()
    }

    pub fn qt_toast_type(body_points: f64) -> (f64, f64) {
        let points = body_points * (f64::from(Text::NOTE_EM) / 1000.0);
        (points, Self::qt_line_px(points))
    }

    pub const fn windows_banner_font(look: Look) -> Option<&'static str> {
        match look {
            Look::Command => Some("Consolas"),
            _ => None,
        }
    }

    pub const GRIP_SIZE: (i32, i32) = (12, 16);
    pub const STEPPER_MINUS: &str = "−";
    pub const STEPPER_PLUS: &str = "+";
    pub const KNOB_UNIT_GAP: i32 = 3;
    pub const SIDEBAR_SEPARATOR_INSET: u32 = 10;
    /// The line over a sidebar caption on KDE (`.nav-caption { margin-top: 6px; border-top: 1px;
    /// padding: 10px 12px 4px }`): the space over the line and the caption's padding under it. The
    /// outer two include the 2 px gap of the sidebar column.
    pub const QT_CAPTION_RULE_ABOVE: u32 = 8;
    pub const QT_CAPTION_PAD_TOP: u32 = 10;
    pub const QT_CAPTION_PAD_BOTTOM: u32 = 6;
    pub const ICED_FIELD_MIN_WIDTH: u32 = 180;
    pub const ICED_SWITCH_WIDTH: u32 = 48;
    pub const ICED_CHECK_WIDTH: u32 = 20;
    pub const ICED_CONTROL_MIN_HEIGHT: u32 = 30;
    pub const ICED_MENU_GAP: u32 = 6;
    pub const ICED_MENU_PAD: u16 = 12;
    pub const ICED_DIVIDER_WIDTH: u32 = 1;
    pub const ICED_SLIDER_VALUE_GAP: u32 = 8;
    pub const ICED_CHECK_SIDE: u32 = 16;
    pub const ICED_CHECK_CAPTION_GAP: u32 = 9;
    pub const ICED_RADIO_SIDE: u32 = 16;
    pub const ICED_RADIO_CAPTION_GAP: u32 = 8;
    pub const QT_RECORDER_DASH: [u8; 2] = [3, 2];
    pub const QT_RULE_REORDER_MODIFIER: &str = "Alt";
    pub const WINDOWS_LAYOUT_MARK_INSET: f64 = 8.0;
    pub const WINDOWS_MONITOR_TITLE_PX: f64 = 14.0 * 0.88;
    pub const WINDOWS_MONITOR_SUMMARY_PX: f64 = 14.0 * 0.78;
    pub const WINDOWS_MONITOR_TITLE_WEIGHT: Weight = Weight::Semibold;
    pub const WINDOWS_MONITOR_RADIUS: f64 = 8.0;
    pub const WINDOWS_MONITOR_LINE_GAP: f64 = 2.0;
    pub const WINDOWS_MONITOR_BORDER: f64 = 1.5;
    pub const WINDOWS_APPLICATION_TILE_OUTLINE: f64 = 1.0;
    pub const GTK_MODAL_OWNER_BRIGHTNESS: f64 = 0.7;
    pub const GTK_PLAIN_DISABLED_INK: f64 = 0.6;
    pub const GTK_LIGHT_FOCUS_ACCENT_PERCENT: u8 = 70;
    pub const XFCE_SIDEBAR_SHADE: f64 = 1.07;
    pub const XFCE_SELECTED_TINT: f64 = 0.25;
    pub const XFCE_RAISED_SHADE: f64 = 1.04;
    pub const XFCE_SUNKEN_SHADE: f64 = 0.96;
    pub const XFCE_SECONDARY_INK: f64 = 0.85;
    pub const XFCE_INSET_HIGHLIGHT: (f64, f64) = (1.9, 0.6);
    pub const XFCE_SHADOW: (f64, f64) = (0.3, 0.4);
    pub const XFCE_BUTTON_GRADIENT: (f64, f64) = (1.08, 0.98);
    pub const XFCE_HOVER_GRADIENT: (f64, f64) = (1.16, 1.06);
    pub const XFCE_PRESSED_GRADIENT: (f64, f64) = (0.9, 0.82);
    pub const XFCE_PRIMARY_GRADIENT: (f64, f64) = (1.07, 0.99);
    pub const XFCE_PRIMARY_HOVER_GRADIENT: (f64, f64) = (1.13, 1.05);
    pub const XFCE_NAV_FOCUS_ALPHA: f64 = 0.9;
    pub const XFCE_NAV_SHINE: f64 = 0.5;
    pub const XFCE_NAV_BORDER_TOP: f64 = 0.85;
    pub const XFCE_NAV_BORDER_BOTTOM: f64 = 1.12;
    pub const XFCE_KEY_HINT_DARK_INK: f64 = 0.6;
    pub const RULE_TILE_TINT: super::names::Color = super::names::Color::Success;
    pub const QT_VERDICT_ACCENT_ALPHA: f64 = 0.2;

    pub fn drag_grip(width: f64, height: f64) -> ([(f64, f64); 6], f64) {
        let columns = [width * 0.3, width * 0.7];
        let rows = [height * 0.2, height * 0.5, height * 0.8];
        let dots =
            std::array::from_fn(|index| (columns[index / rows.len()], rows[index % rows.len()]));
        (dots, (width / 8.0).max(1.0))
    }

    pub fn iced_menu_entries(
        options: &[String],
        marked: usize,
    ) -> impl Iterator<Item = (usize, &str, bool)> {
        options
            .iter()
            .enumerate()
            .map(move |(index, label)| (index, label.as_str(), index == marked))
    }

    pub const fn qt_stepper_width(compact_control_width: u32) -> u32 {
        3 * compact_control_width
    }

    pub fn ratio_readout(value: u32, unit: &str) -> String {
        format!("{value} {unit}")
    }

    /// Side of a leading icon tile in logical pixels.
    pub const ICON_TILE_SIDE: u32 = 32;

    pub const GLYPH_SIDE: u32 = 16;
    pub const GLYPH_GRID: f64 = 24.0;
    pub const GLYPH_STROKE_ON_GRID: f64 = 1.6;
    pub const GLYPH_CIRCLE_RADIUS_ON_GRID: f64 = 9.5;
    pub const GTK_ICON_MOVE_EARLIER: [(f64, f64); 3] = [(6.0, 14.0), (12.0, 8.0), (18.0, 14.0)];
    pub const GTK_ICON_MOVE_LATER: [(f64, f64); 3] = [(6.0, 10.0), (12.0, 16.0), (18.0, 10.0)];
    pub const LINK_CHEVRON: [(f64, f64); 3] = [(10.0, 6.0), (16.0, 12.0), (10.0, 18.0)];
    pub const TARGET_CIRCLE_RADIUS_RATIO: f64 = 0.30;
    pub const TARGET_TICK_RATIOS: (f64, f64) = (0.18, 0.44);
    pub const RULES_TRACK_RATIOS: (f64, f64) = (0.12, 0.88);
    pub const RULES_KNOB_RADIUS_RATIO: f64 = 0.11;
    pub const RULES_SLIDERS: [(f64, f64); 3] = [(0.24, 0.62), (0.50, 0.30), (0.76, 0.72)];

    pub fn gtk_glyph_stroke(scale: f64) -> f64 {
        (Self::GLYPH_STROKE_ON_GRID * scale).max(1.0)
    }

    pub fn glyph_stroke_for_extent(extent: f64) -> f64 {
        (extent * 0.09).max(1.2)
    }

    pub const fn window_icon_box_size(box_side: i32) -> i32 {
        // tessera-window.svg leaves one unit clear on each side of its 16-unit grid.
        const ARTWORK_PERMILLE: i32 = 875;
        let wanted = box_side * Measure::BRAND_MARK_ARTWORK_PERMILLE as i32;
        (wanted + ARTWORK_PERMILLE / 2) / ARTWORK_PERMILLE
    }

    pub fn monitor_topology_size(aspect: f64) -> (f64, f64) {
        const WIDTH: f64 = 1000.0;
        (WIDTH, WIDTH * aspect)
    }

    pub const OWNER_DIALOG_TITLE_GAP: Spacing = Spacing::SheetHead;
    pub const OWNER_DIALOG_EDGE_INSET: u16 = 16;
    pub const XFCE_OWNER_DIALOG_BACKDROP_PERCENT: u8 = 40;
    pub const SEARCH_RESULTS_GAP: Spacing = Spacing::Help;
    pub const SEARCH_POPUP_INSET: Spacing = Spacing::Tight;
    pub const LINK_GLYPH_GAP: u32 = 6;
    pub const COMPACT_NAV_PADDING: (u32, u32) = (12, 4);
    pub const SIDEBAR_CAPTION_SIZE: u32 = 11;
    pub const SIDEBAR_BADGE_GAP: u32 = 8;

    pub(crate) const RULE_ROW_MIN_HEIGHT: u32 = 58;
    /// Inset of a card from the page edge, in logical pixels.
    pub const CARD_EDGE_INSET: u32 = 12;
    /// Maximum number of layout cards per gallery row.
    pub const GALLERY_COLUMNS: u32 = 4;
    /// Block padding of a list row, in logical pixels.
    pub const LIST_ROW_PAD_BLOCK: u32 = 10;
    /// Inline padding of a list row, in logical pixels.
    pub const LIST_ROW_PAD_INLINE: u32 = 12;
    /// Height of one note line under a list-row title, in logical pixels.
    pub const LIST_ROW_NOTE_HEIGHT: u32 = 17;
    /// Height of one radio option (title and caption) when the caption stays one line.
    pub const LIST_ROW_RADIO_OPTION_HEIGHT: u32 = 36;
    /// Space between radio options of one control, in logical pixels.
    pub const LIST_ROW_RADIO_OPTION_GAP: u32 = 8;
    /// Space a page keeps under its last row, past its block padding (`.page` bottom padding).
    pub const PAGE_TAIL: u32 = 90;
    /// Inset at each side of a page when the window is compact, in logical pixels.
    pub const PAGE_SIDE_COMPACT: u32 = 14;
    /// Space above a regular page's first group, in logical pixels.
    pub const PAGE_TOP: u32 = 22;
    /// Space above a compact page's first group, in logical pixels.
    pub const PAGE_TOP_COMPACT: u32 = 16;
    /// Height of the compact navigation band, in logical pixels.
    pub const COMPACT_BAND_HEIGHT: u32 = 71;
    pub const fn spacing(name: Spacing) -> u32 {
        match name {
            Spacing::Page => 28,
            Spacing::Section | Spacing::Banner | Spacing::Group => 22,
            Spacing::Related
            | Spacing::RowPadH
            | Spacing::RowPadV
            | Spacing::RuleRowPadH
            | Spacing::Stacked
            | Spacing::Sheet
            | Spacing::SheetHead => 12,
            Spacing::Tight
            | Spacing::Heading
            | Spacing::Help
            | Spacing::HeadingIndent
            | Spacing::CompactIndent
            | Spacing::Symbol
            | Spacing::InlineOptionLine => 6,
            Spacing::Head => 18,
            Spacing::Row | Spacing::PageFoot => 16,
            Spacing::ControlPadV | Spacing::PanelInset | Spacing::RowCompact => 10,
            Spacing::ControlPadH | Spacing::IconTileGap => 12,
            Spacing::TextInset => 9,
            Spacing::Float | Spacing::BelowPagePicture | Spacing::FilterRow => 14,
            Spacing::NavBand => 4,
            Spacing::ListRowGap | Spacing::Caption => 0,
            Spacing::InlineOption => 18,
            Spacing::OptionColumn => Self::LIST_ROW_RADIO_OPTION_GAP,
            Spacing::RowDescription => 2,
            Spacing::Keycap => crate::toolkit::drawn::DrawnValues::DEFAULT.keycap.gap,
        }
    }

    pub const fn control_size(name: ControlSize) -> u32 {
        match name {
            ControlSize::Regular => 32,
            ControlSize::Compact => 24,
        }
    }

    pub const fn text(name: Text) -> u32 {
        match name {
            Text::Title | Text::Brand => 28,
            Text::Heading => 22,
            Text::CardTitle => 23,
            Text::SheetTitle => 24,
            Text::Body | Text::Mono => 22,
            Text::Caption | Text::Hint | Text::Note | Text::Status | Text::Subhead => 16,
        }
    }

    /// Product metrics; `None` marks native/HIG measurements owned by each provider.
    pub const fn metric(name: Measure) -> Option<u32> {
        Some(match name {
            Measure::MinRowHeight => 69,
            // The height of a row that carries a description note under its title: the title's
            // line (22), the gap under it (2), the description's line (16) and the row's own
            // insets (20). The core measures the row from the content it resolved; this is the
            // height of that content, so the rule never overrides it.
            Measure::DescribedRowHeight => 60,
            Measure::SingleRowHeight => 50,
            Measure::AppTileSize => Self::ICON_TILE_SIDE,
            Measure::RuleRowMinHeight => Self::RULE_ROW_MIN_HEIGHT,
            // One neutral step for both: neither outranks the other unless a provider
            // translates it to a native priority that does.
            Measure::RowTextCompressionResistance | Measure::ButtonCompressionResistance => 180,
            // `input[type=number] { width: 76px }`.
            Measure::NumberBoxWidth => 76,
            Measure::MinTextWidth
            | Measure::ValueWidth
            | Measure::FilterFieldMinWidth
            | Measure::CardMinWidth => 180,
            Measure::SwatchWidth => 50,
            Measure::SidebarWidth => Measure::SIDEBAR_WIDTH,
            Measure::FooterHeight => 47,
            Measure::EntryMinWidth => 76,
            Measure::FootHelpMinWidth => 260,
            Measure::SelectorWidth => 158,
            Measure::AgentCommandMinWidth => 160,
            Measure::IntroChars => 62,
            Measure::SliderWidth | Measure::SliderPreferredWidth | Measure::SliderNarrowWidth => {
                150
            }
            Measure::PopupMaxWidth => 400,
            Measure::CardRadius => 12,
            Measure::CompactInset => 14,
            Measure::CardBorder | Measure::Hairline => 1,
            Measure::GalleryCardMinWidth => 130,
            Measure::AreaCardMinWidth => 170,
            Measure::LevelMinWidth => 72,
            Measure::SearchPopupExtra => 140,
            Measure::NavLabelChars => 30,
            Measure::SearchLabelChars => 22,
            Measure::SearchPlaceChars => 16,
            Measure::SearchEntryChars => 12,
            Measure::DescriptionChars => 55,
            Measure::RowDescriptionChars => 64,
            Measure::StateTextChars => 24,
            Measure::FormDialogWidth => 520,
            Measure::FormDialogMinHeight => 648,
            Measure::WideDialogWidth | Measure::GalleryDialogWidth => 640,
            Measure::BrandMarkSize => 56,
            Measure::IdentityCardMinHeight => 130,
            Measure::LicenseSummaryMinHeight => 113,
            Measure::LicenseFeatureMinHeight => 72,
            Measure::PageFadeMillis => 160,
            Measure::HudFadeStepMillis => 16,
            Measure::RowHeight => 32,
            Measure::CharPx => 8,
            Measure::MonitorNameMinWidth => 64,
            // WCAG 2.2 SC 2.5.8 Target Size (Minimum), 24 x 24 px; Libadwaita and iced read it here.
            // https://www.w3.org/TR/WCAG22/#target-size-minimum
            Measure::MinTarget => 24,
            Measure::PageColumnMaxWidth => 704,
            Measure::ParagraphMaxWidth => u32::MAX,
            Measure::HealthBar => 4,
            Measure::DropLine => 2,
            Measure::IconSide | Measure::StatusItemSide => Self::GLYPH_SIDE,
            Measure::ToastMaxWidth => 560,
            Measure::ControlHeight => 34,
            Measure::SidebarMaxPercent => 140,
            Measure::FormLabelPercent => 40,
            Measure::HeadingTitleMaxPercent => 50,
            Measure::MarkRadiusPercent => 25,
            Measure::RadioTitleInset => 26,
            Measure::SidebarRowInset => 16,
            Measure::SidebarInset => 12,
            Measure::SidebarIconGap => 10,
            Measure::HeaderGap
            | Measure::GroupTitleBand
            | Measure::NavRowHeight
            | Measure::NavIconSize
            | Measure::SearchHeight
            | Measure::TitlebarHeight
            | Measure::SearchResultRows => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_toast_type_scales_with_body_and_keeps_the_line_height() {
        for (body_points, expected_points, expected_height) in
            [(10.0, 9.3, 18.0), (20.0, 18.6, 36.0)]
        {
            let (points, height) = DesignValues::qt_toast_type(body_points);
            assert!((points - expected_points).abs() < f64::EPSILON * 16.0);
            assert_eq!(height, expected_height);
        }
    }

    #[test]
    fn qt_title_line_is_the_title_line_height_in_whole_pixels() {
        for (body_points, expected) in [(DesignValues::QT_BODY_POINTS, 22.0), (20.0, 44.0)] {
            assert_eq!(DesignValues::qt_title_line_px(body_points), expected);
        }
    }

    #[test]
    fn glyph_geometry_uses_the_declared_grid_at_two_scales() {
        let [(x, y), _, (right, bottom)] = DesignValues::LINK_CHEVRON;
        for (side, want, stroke) in [
            (12.0, (5.0, 3.0, 5.0, 9.0), 1.0),
            (48.0, (20.0, 12.0, 20.0, 36.0), 3.2),
        ] {
            let scale = side / DesignValues::GLYPH_GRID;
            assert_eq!((x * scale, y * scale, right * scale, bottom * scale), want);
            assert_eq!(DesignValues::gtk_glyph_stroke(scale), stroke);
        }
        assert_eq!(DesignValues::window_icon_box_size(32), 29);
        assert_eq!(DesignValues::window_icon_box_size(56), 51);
        assert_eq!(DesignValues::monitor_topology_size(0.5), (1000.0, 500.0));
        assert_eq!(DesignValues::monitor_topology_size(1.25), (1000.0, 1250.0));
        assert_eq!(DesignValues::glyph_stroke_for_extent(8.0), 1.2);
        assert_eq!(DesignValues::glyph_stroke_for_extent(100.0), 9.0);
    }

    #[test]
    fn surface_spacing_preserves_native_dialog_and_navigation_dimensions() {
        assert_eq!(DesignValues::OWNER_DIALOG_EDGE_INSET, 16);
        assert_eq!(DesignValues::XFCE_OWNER_DIALOG_BACKDROP_PERCENT, 40);
        assert_eq!(
            DesignValues::spacing(DesignValues::OWNER_DIALOG_TITLE_GAP),
            12
        );
        assert_eq!(DesignValues::SEARCH_RESULTS_GAP, Spacing::Help);
        assert_eq!(DesignValues::SEARCH_POPUP_INSET, Spacing::Tight);
        assert_eq!(DesignValues::LINK_GLYPH_GAP, 6);
        assert_eq!(DesignValues::COMPACT_NAV_PADDING, (12, 4));
        assert_eq!(DesignValues::SIDEBAR_CAPTION_SIZE, 11);
        assert_eq!(DesignValues::SIDEBAR_BADGE_GAP, 8);
    }

    #[test]
    fn product_design_values_cover_shared_dimensions_and_leave_native_metrics_unset() {
        assert_eq!(DesignValues::spacing(Spacing::Page), 28);
        assert_eq!(DesignValues::spacing(Spacing::Related), 12);
        assert_eq!(DesignValues::PAGE_TOP, 22);
        assert_eq!(DesignValues::PAGE_TOP_COMPACT, 16);
        assert_eq!(DesignValues::COMPACT_BAND_HEIGHT, 71);
        assert_eq!(DesignValues::spacing(Spacing::Tight), 6);
        assert_eq!(DesignValues::CARD_EDGE_INSET, 12);
        assert_eq!(DesignValues::control_size(ControlSize::Regular), 32);
        assert_eq!(DesignValues::text(Text::Body), 22);
        assert_eq!(DesignValues::metric(Measure::IntroChars), Some(62));
        assert_eq!(DesignValues::metric(Measure::DescriptionChars), Some(55));
        assert_eq!(DesignValues::metric(Measure::RowDescriptionChars), Some(64));
        assert_eq!(DesignValues::metric(Measure::RadioTitleInset), Some(26));
        assert_eq!(DesignValues::metric(Measure::SwatchWidth), Some(50));
        assert_eq!(DesignValues::metric(Measure::SidebarWidth), Some(232));
        assert_eq!(DesignValues::metric(Measure::RuleRowMinHeight), Some(58));
        assert_eq!(
            DesignValues::metric(Measure::IdentityCardMinHeight),
            Some(130)
        );
        assert_eq!(
            DesignValues::metric(Measure::LicenseSummaryMinHeight),
            Some(113)
        );
        assert_eq!(DesignValues::metric(Measure::NavRowHeight), None);
    }
}
