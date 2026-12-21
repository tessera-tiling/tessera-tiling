// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral-geometry translation for the opt-in iced provider.

use tessera_ui::toolkit::{
    component::Look,
    design_values::DesignValues,
    layout::{ShellFrame, TranslationTable},
    names::{ControlSize, Measure, Spacing, Text},
};

/// The Tessera translation for the opt-in iced preset.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcedTable;

impl TranslationTable for IcedTable {
    fn spacing(&self, name: Spacing) -> u32 {
        DesignValues::spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        DesignValues::control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        DesignValues::text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            // The title bar is 34px: the 30px header row and 4px under it, so the sidebar and
            // the page start below the bar.
            Measure::HeaderGap => 4,
            // No narrow range width upstream; keep the 96px narrow-column
            // slider target so the control fits beside the row label in compact layouts.
            Measure::SliderNarrowWidth => 96,
            // 16px × 1.45 inherited line-height + the heading's 8px bottom margin, rounded up.
            Measure::GroupTitleBand => 32,
            // a navigation item has a 34px minimum; its inherited line box plus padding is smaller.
            Measure::NavRowHeight => 34,
            // Shared window icon dimensions are 18px square.
            Measure::NavIconSize => 18,
            // 16px × 1.45 line-height + 10px padding + 2px border, rounded up.
            Measure::SearchHeight => 36,
            // The iced minimum titlebar height is 34px.
            Measure::TitlebarHeight => 34,
            // The search matches display is capped at 8 rows.
            Measure::SearchResultRows => 8,
            // Wide page cap 760 px less 28 px side padding: 704.
            Measure::PageColumnMaxWidth => 704,
            // The colour swatch: a small well at the end of its row.
            Measure::SwatchWidth => 50,
            Measure::MinRowHeight
            | Measure::DescribedRowHeight
            | Measure::SingleRowHeight
            | Measure::AppTileSize
            | Measure::RuleRowMinHeight
            | Measure::MinTextWidth
            | Measure::RowTextCompressionResistance
            | Measure::ButtonCompressionResistance
            | Measure::SidebarWidth
            | Measure::FooterHeight
            | Measure::ValueWidth
            | Measure::NumberBoxWidth
            | Measure::SliderWidth
            | Measure::SliderPreferredWidth
            | Measure::PopupMaxWidth
            | Measure::FormDialogWidth
            | Measure::FormDialogMinHeight
            | Measure::WideDialogWidth
            | Measure::CompactInset
            | Measure::CardRadius
            | Measure::CardBorder
            | Measure::CardMinWidth
            | Measure::BrandMarkSize
            | Measure::IdentityCardMinHeight
            | Measure::LicenseSummaryMinHeight
            | Measure::SearchPopupExtra
            | Measure::NavLabelChars
            | Measure::SearchLabelChars
            | Measure::SearchPlaceChars
            | Measure::SearchEntryChars
            | Measure::DescriptionChars
            | Measure::RowDescriptionChars
            | Measure::StateTextChars
            | Measure::PageFadeMillis
            | Measure::HudFadeStepMillis
            | Measure::RowHeight
            | Measure::CharPx
            | Measure::AreaCardMinWidth
            | Measure::MonitorNameMinWidth
            | Measure::MinTarget
            | Measure::Hairline
            | Measure::ParagraphMaxWidth
            | Measure::BannerBar
            | Measure::DropLine
            | Measure::IconSide
            | Measure::StatusItemSide
            | Measure::ToastMaxWidth
            | Measure::ControlHeight
            | Measure::SidebarMaxPercent
            | Measure::FormLabelPercent
            | Measure::HeadingTitleMaxPercent
            | Measure::MarkRadiusPercent
            | Measure::RadioTitleInset
            | Measure::SidebarRowInset
            | Measure::SidebarInset
            | Measure::SidebarIconGap
            | Measure::EntryMinWidth
            | Measure::FilterFieldMinWidth
            | Measure::SelectorWidth
            | Measure::GalleryCardMinWidth
            | Measure::AgentCommandMinWidth
            | Measure::IntroChars => {
                DesignValues::metric(name).expect("all remaining measures are product values")
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iced_geometry_follows_the_effective_prototype_and_shared_policy() {
        let table = IcedTable;
        assert_eq!(table.metric(Measure::HeaderGap), 4);
        assert_eq!(table.metric(Measure::SliderNarrowWidth), 96);
        assert_eq!(table.metric(Measure::GroupTitleBand), 32);
        assert_eq!(table.metric(Measure::NavRowHeight), 34);
        assert_eq!(table.metric(Measure::NavIconSize), 18);
        assert_eq!(table.metric(Measure::SearchHeight), 36);
        assert_eq!(table.metric(Measure::TitlebarHeight), 34);
        assert_eq!(table.metric(Measure::SearchResultRows), 8);
        assert_eq!(
            table.control_size(ControlSize::Regular),
            DesignValues::control_size(ControlSize::Regular)
        );
        assert_eq!(table.text(Text::Body), DesignValues::text(Text::Body));
    }
}
