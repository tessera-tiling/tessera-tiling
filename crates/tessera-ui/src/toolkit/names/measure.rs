// SPDX-License-Identifier: GPL-3.0-or-later
//! The measure names and their values per design.

use super::*;

/// A role of measure that the layout needs a native value for.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Measure {
    /// The gap under a header.
    HeaderGap,
    /// The least height of a row.
    MinRowHeight,
    /// The least height of a row that carries a description note under its title: the title's
    /// line and the description's line, with the row's insets. The core measures such a row
    /// from the content it resolved, so a note of more lines raises the row above this.
    DescribedRowHeight,
    /// The least height of a row with no description under its title: one line of text, where
    /// [`Self::DescribedRowHeight`] holds the title and the description.
    SingleRowHeight,
    /// The side of the square tile that holds the icon of an application.
    AppTileSize,
    /// The least height of a rule row.
    RuleRowMinHeight,
    /// The narrowest the text of a row may be squeezed to.
    MinTextWidth,
    /// How hard the text of a row resists being squeezed.
    RowTextCompressionResistance,
    /// How hard the label of a button resists being squeezed.
    ButtonCompressionResistance,
    /// The width of the sidebar.
    SidebarWidth,
    /// The height of the footer.
    FooterHeight,
    /// The width of a value column.
    ValueWidth,
    /// The width of a colour swatch: the colour control, a small well at the end of its row.
    SwatchWidth,
    /// The width of the box of a whole number that stands beside its title (a percentage such
    /// as the resize step): narrower than a value column, so the title keeps its line.
    NumberBoxWidth,
    /// The width of a slider.
    SliderWidth,
    /// The width a slider asks for before it fills its row.
    SliderPreferredWidth,
    /// The width of a slider in a narrow column.
    SliderNarrowWidth,
    /// The widest a popup grows.
    PopupMaxWidth,
    /// The width a form dialog opens with.
    FormDialogWidth,
    /// The least height a form dialog takes: the one of the rule editor with every row of its
    /// form shown, so a row that comes or goes never moves the dialog.
    FormDialogMinHeight,
    /// The width a wide sheet opens with.
    WideDialogWidth,
    /// The width the layout gallery opens with.
    GalleryDialogWidth,
    /// The inset of a compact layout.
    CompactInset,
    /// The corner radius of a card.
    CardRadius,
    /// The border width of a card.
    CardBorder,
    /// The narrowest a card of a page may be.
    CardMinWidth,
    /// The least height of a navigation row of the sidebar.
    NavRowHeight,
    /// The side of the square icon that leads a navigation row.
    NavIconSize,
    /// The side of the square mark of the application, in the identity card.
    BrandMarkSize,
    /// The least height of the identity card of the About page: the 130 px of the spacing
    /// picture at 1120 wide, where the head alone fills the card.
    IdentityCardMinHeight,
    /// The least height of the summary text of the license fold in the Help group of the About
    /// page: the step of the Help group of the spacing picture, 113 px of wrapped text at 430
    /// wide.
    LicenseSummaryMinHeight,
    /// The minimum height of a feature row on Activate.
    LicenseFeatureMinHeight,
    /// The height of the search box.
    SearchHeight,
    /// How much wider the list of search results is than the search box.
    SearchPopupExtra,
    /// The height of the title bar the window draws above its content.
    TitlebarHeight,
    /// How many result rows the search shows before its list scrolls.
    SearchResultRows,
    /// How many characters of body text a navigation label holds before it wraps.
    NavLabelChars,
    /// How many characters of body text the label of a search result holds before it wraps.
    SearchLabelChars,
    /// How many characters of body text the section name of a search result holds before it
    /// wraps.
    SearchPlaceChars,
    /// How many characters the navigation search field may claim before it wraps.
    SearchEntryChars,
    /// How many characters of body text the body of a question holds before it wraps.
    DescriptionChars,
    /// How many `ch` of its text the description under the title of a row holds before it
    /// wraps.
    RowDescriptionChars,
    /// How many characters of body text the state word beside the header switch holds.
    StateTextChars,
    /// How long, in milliseconds, the stack of the sections fades from one page to the next.
    PageFadeMillis,
    /// One step of the HUD fade-in, in milliseconds (one frame at 60 Hz).
    HudFadeStepMillis,
    /// The height of one single-line control row, at the scale of `Self::BASELINE_DPI` dpi.
    RowHeight,
    /// The width of an average character of the body font, at the scale of `Self::BASELINE_DPI`
    /// dpi: how many characters fit in a width is estimated with it, never measured.
    CharPx,
    /// The narrowest a card of the areas board may be.
    AreaCardMinWidth,
    /// The narrowest the name that leads a line of a small table may be (64 px): a monitor beside
    /// a cell of a compact table, a system beside its keys.
    MonitorNameMinWidth,
    /// The narrowest a segment of a permission level may be (`.mcp-levels button`).
    LevelMinWidth,
    /// The least a target the pointer or a finger presses may measure on a side (WCAG 2.5.8).
    MinTarget,
    /// The widest the column of a page grows in a wide window.
    PageColumnMaxWidth,
    /// The width of the thinnest line the toolkit draws: a divider, an outline.
    Hairline,
    /// The widest a paragraph of a card (a note, an information line, a feedback line) grows: a
    /// longer text wraps, so the cards of a row of the gallery stay on one line.
    ParagraphMaxWidth,
    /// The width of the bar at the edge of a health card.
    HealthBar,
    /// The width of the line that marks where a dragged row lands in a list.
    DropLine,
    /// The side of the square icon that stands beside a line of text (a banner, a tree row).
    IconSide,
    /// The side of the mark the status bar or the tray shows. Not [`Self::IconSide`]: that is
    /// the icon that stands beside a line of text.
    StatusItemSide,
    /// The widest the pill of a toast grows; a longer text wraps.
    ToastMaxWidth,
    /// The height of a control that has a box around it (a field).
    ControlHeight,
    /// How far the sidebar may grow, in percent of its width.
    SidebarMaxPercent,
    /// The share of a form row, in percent, the column of the labels takes.
    FormLabelPercent,
    /// The share of a row, in percent, the title of a group heading may take.
    HeadingTitleMaxPercent,
    /// The corner radius of the mark of the application, in percent of its side.
    MarkRadiusPercent,
    /// How far the line under a radio stands in: past the round control, under its title.
    RadioTitleInset,
    /// The inset a row of the sidebar and the header of a group keep at each side.
    SidebarRowInset,
    /// The inset the column of the sidebar keeps around its search and its sections.
    SidebarInset,
    /// Between the icon of a sidebar row and its name.
    SidebarIconGap,
    /// The height of the band above the rows of a titled group, where the group draws its title.
    GroupTitleBand,
    /// The least width of a field that reads an application or a title in a line of a form
    /// (`.app-line input`).
    EntryMinWidth,
    /// The least width of the search field of the Shortcuts page, before the tabs go on the next
    /// line (`.sc-filter input { min-width: 180px }`).
    FilterFieldMinWidth,
    /// The least width of the help at the foot of a page, before the button that restores the page
    /// goes on the next line.
    FootHelpMinWidth,
    /// The width of a menu button drawn as a selector field, not a pill (the prototype
    /// «Mais…», ≈ 158 px).
    SelectorWidth,
    /// The narrowest layout gallery card.
    GalleryCardMinWidth,
    /// The least width of the command shown to connect an agent.
    AgentCommandMinWidth,
    /// How many characters of body text the introduction under a page title holds before it
    /// wraps (the `.page-head p`, 62 `ch`: a `ch` is a digit, wider than the
    /// average character of a text).
    IntroChars,
}

impl Measure {
    /// The axis a measure is an extent along: `Some` for a height or a width, `None` for what has
    /// no single axis (a square side, a gap, a radius, a count, a duration, a priority).
    #[must_use]
    pub const fn axis(self) -> Option<Axis> {
        match self {
            Self::MinRowHeight
            | Self::DescribedRowHeight
            | Self::SingleRowHeight
            | Self::RuleRowMinHeight
            | Self::FooterHeight
            | Self::FormDialogMinHeight
            | Self::NavRowHeight
            | Self::SearchHeight
            | Self::TitlebarHeight
            | Self::RowHeight
            | Self::ControlHeight
            | Self::IdentityCardMinHeight
            | Self::LicenseFeatureMinHeight
            | Self::LicenseSummaryMinHeight => Some(Axis::Vertical),
            Self::MinTextWidth
            | Self::SidebarWidth
            | Self::ValueWidth
            | Self::SwatchWidth
            | Self::NumberBoxWidth
            | Self::SliderWidth
            | Self::SliderPreferredWidth
            | Self::SliderNarrowWidth
            | Self::PopupMaxWidth
            | Self::FormDialogWidth
            | Self::WideDialogWidth
            | Self::GalleryDialogWidth
            | Self::CardMinWidth
            | Self::AreaCardMinWidth
            | Self::LevelMinWidth
            | Self::MonitorNameMinWidth
            | Self::PageColumnMaxWidth
            | Self::ParagraphMaxWidth
            | Self::ToastMaxWidth
            | Self::EntryMinWidth
            | Self::FilterFieldMinWidth
            | Self::FootHelpMinWidth
            | Self::SelectorWidth
            | Self::GalleryCardMinWidth
            | Self::AgentCommandMinWidth => Some(Axis::Horizontal),
            Self::HeaderGap
            | Self::AppTileSize
            | Self::RowTextCompressionResistance
            | Self::ButtonCompressionResistance
            | Self::CompactInset
            | Self::CardRadius
            | Self::CardBorder
            | Self::NavIconSize
            | Self::BrandMarkSize
            | Self::SearchPopupExtra
            | Self::SearchResultRows
            | Self::NavLabelChars
            | Self::SearchLabelChars
            | Self::SearchPlaceChars
            | Self::SearchEntryChars
            | Self::DescriptionChars
            | Self::RowDescriptionChars
            | Self::StateTextChars
            | Self::PageFadeMillis
            | Self::HudFadeStepMillis
            | Self::CharPx
            | Self::MinTarget
            | Self::Hairline
            | Self::HealthBar
            | Self::DropLine
            | Self::IconSide
            | Self::StatusItemSide
            | Self::SidebarMaxPercent
            | Self::FormLabelPercent
            | Self::HeadingTitleMaxPercent
            | Self::MarkRadiusPercent
            | Self::RadioTitleInset
            | Self::SidebarRowInset
            | Self::SidebarInset
            | Self::SidebarIconGap
            | Self::GroupTitleBand
            | Self::IntroChars => None,
        }
    }

    /// The width of the preferences sidebar, in logical pixels.
    pub const SIDEBAR_WIDTH: u32 = 232;
    /// The minimum width of a wrapped combo-row value, in characters.
    pub const COMBO_VALUE_MIN_CHARS: i32 = 12;

    /// The shared dpi baseline for measures whose units scale with display density.
    pub const BASELINE_DPI: u32 = 96;
    /// How much of the `BrandMarkSize` box the visible mosaic of the mark fills, in thousandths.
    /// A mark whose image has transparent padding scales the image so that the artwork, not the
    /// image, has this share.
    pub const BRAND_MARK_ARTWORK_PERMILLE: u32 = 795;
    /// The maximum characters shown for a rule match.
    pub const RULE_MATCH_CHARS: usize = 30;

    /// The maximum characters shown for an areas window title.
    pub const AREAS_WINDOW_TITLE_CHARS: usize = 40;
    /// The largest set of mutually exclusive options presented as a radio group.
    pub const FEW_OPTIONS: usize = 5;

    /// Every name, listed in a stable order.
    pub const ALL: &'static [Self] = &[
        Self::HeaderGap,
        Self::MinRowHeight,
        Self::RuleRowMinHeight,
        Self::MinTextWidth,
        Self::RowTextCompressionResistance,
        Self::ButtonCompressionResistance,
        Self::SidebarWidth,
        Self::FooterHeight,
        Self::ValueWidth,
        Self::SliderWidth,
        Self::SliderPreferredWidth,
        Self::SliderNarrowWidth,
        Self::PopupMaxWidth,
        Self::FormDialogWidth,
        Self::FormDialogMinHeight,
        Self::WideDialogWidth,
        Self::CompactInset,
        Self::CardRadius,
        Self::CardBorder,
        Self::CardMinWidth,
        Self::NavRowHeight,
        Self::NavIconSize,
        Self::BrandMarkSize,
        Self::SearchHeight,
        Self::SearchPopupExtra,
        Self::TitlebarHeight,
        Self::SearchResultRows,
        Self::NavLabelChars,
        Self::SearchLabelChars,
        Self::SearchPlaceChars,
        Self::SearchEntryChars,
        Self::DescriptionChars,
        Self::StateTextChars,
        Self::PageFadeMillis,
        Self::HudFadeStepMillis,
        Self::RowHeight,
        Self::CharPx,
        Self::AreaCardMinWidth,
        Self::MonitorNameMinWidth,
        Self::MinTarget,
        Self::PageColumnMaxWidth,
        Self::Hairline,
        Self::ParagraphMaxWidth,
        Self::HealthBar,
        Self::IconSide,
        Self::StatusItemSide,
        Self::ToastMaxWidth,
        Self::ControlHeight,
        Self::SidebarMaxPercent,
        Self::FormLabelPercent,
        Self::HeadingTitleMaxPercent,
        Self::MarkRadiusPercent,
        Self::RadioTitleInset,
        Self::SidebarRowInset,
        Self::SidebarInset,
        Self::SidebarIconGap,
        Self::GroupTitleBand,
        Self::EntryMinWidth,
        Self::GalleryCardMinWidth,
        Self::AgentCommandMinWidth,
        Self::IntroChars,
        Self::RowDescriptionChars,
        Self::SingleRowHeight,
        Self::AppTileSize,
        Self::FilterFieldMinWidth,
        Self::SelectorWidth,
        Self::IdentityCardMinHeight,
        Self::LicenseSummaryMinHeight,
        Self::SwatchWidth,
        Self::DropLine,
        Self::NumberBoxWidth,
        Self::DescribedRowHeight,
        Self::LicenseFeatureMinHeight,
        Self::GalleryDialogWidth,
        Self::FootHelpMinWidth,
        Self::LevelMinWidth,
    ];
}
