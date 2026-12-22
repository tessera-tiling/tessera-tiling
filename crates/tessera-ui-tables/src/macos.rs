// SPDX-License-Identifier: GPL-3.0-or-later
//! The value of every name `tessera-ui` gives chrome, in the Apple Human Interface Guidelines:
//! the one place where a macOS design number lives. Structure, order and
//! alignment come from the node; this table only says how much a name is on macOS.
//!
//! The text scale derives from the AppKit system font size; the other names are the
//! standard metrics of the guidelines, in points.

use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::{ShellFrame, TranslationTable};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
/// The point size of the AppKit system font (`NSFont::systemFontSize()`), the body text.
/// `tessera-ui-macos` checks it against AppKit on a Mac.
pub const SYSTEM_FONT_SIZE: f64 = 13.0;

/// Percent the body text is grown by, for a capture of the window at a larger text size (macOS
/// has no system text-size setting; Dynamic Type does not exist on the Mac). 100 outside a
/// preview.
static TEXT_SCALE_PERCENT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);

/// Sets the text scale of the macOS table, in percent (100 = none, never below 100). Set before
/// the window is built.
pub fn set_text_scale_percent(percent: u32) {
    TEXT_SCALE_PERCENT.store(percent.max(100), std::sync::atomic::Ordering::Relaxed);
}

fn body_size() -> f64 {
    SYSTEM_FONT_SIZE * f64::from(TEXT_SCALE_PERCENT.load(std::sync::atomic::Ordering::Relaxed))
        / 100.0
}

/// The Apple HIG values of the names of `tessera-ui`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AppKitTable;

impl AppKitTable {
    /// The ink of a muted text (`--muted`), which reads at 4.5:1 on a card. The secondary label of
    /// the system is half the strength of the label in the light scheme and does not.
    #[must_use]
    pub const fn muted(dark: bool) -> [u8; 3] {
        if dark {
            [0xa9, 0xa9, 0xae]
        } else {
            [0x5c, 0x5c, 0x61]
        }
    }

    /// The line height of a text role, in points, as CSS leads a line: the body at the system
    /// size is 18.85, the fraction [`TranslationTable::text`] rounds up for the core. A
    /// paragraph draws this value, so its lines never grow by the rounding.
    pub fn text(&self, name: Text) -> f64 {
        font_size(name) * f64::from(name.line_height_permille()) / 1000.0
    }
    /// The inset of a static AppKit label cell, in points.
    pub fn label_inset(&self) -> f64 {
        2.0
    }
    /// Page margin in AppKit points, converted from the core's logical pixels.
    pub fn page_margin(&self) -> f64 {
        f64::from(DesignValues::spacing(Spacing::Page))
    }
    /// Regular-page top inset in AppKit points, converted from the core.
    pub fn page_top(&self) -> f64 {
        f64::from(DesignValues::PAGE_TOP)
    }
    /// Compact-page top inset in AppKit points, converted from the core.
    pub fn page_top_compact(&self) -> f64 {
        f64::from(DesignValues::PAGE_TOP_COMPACT)
    }
    /// Compact navigation band height in AppKit points, converted from the core.
    pub fn compact_band_height(&self) -> f64 {
        f64::from(DesignValues::COMPACT_BAND_HEIGHT)
    }
}

/// The space at the trailing end of the search box: `.nav-search input` keeps
/// its key cap 8 px from the edge.
pub const SEARCH_HINT_INSET: u32 = 8;
/// The gap between the state line and the switch of the title bar: 10 px.
pub const TITLEBAR_GAP: u32 = 10;
/// The point size of a text role (the body follows the system text size). The caption,
/// which is also the help line under a title, is `.9em` of the body.
pub fn font_size(role: Text) -> f64 {
    let body = body_size();
    match role {
        Text::Title => body * 2.0,
        Text::Brand | Text::CardTitle | Text::SheetTitle => {
            body * f64::from(role.em_permille()) / 1000.0
        }
        Text::Heading | Text::Body | Text::Mono => body,
        Text::Caption | Text::Hint | Text::Note | Text::Status | Text::Subhead => {
            body * f64::from(role.em_permille()) / 1000.0
        }
    }
}
/// CSS weight of medium text.
pub const MEDIUM: u32 = 500;

/// The size of a text the core declares as a percentage of the body text: the captions of the
/// navigation and the key caps of the search hint.
pub fn font_size_percent(percent: u32) -> f64 {
    body_size() * f64::from(percent) / 100.0
}

/// The height of a line of a text of `percent` of the body text: the core's line height of a
/// line of text times the size of the text.
pub fn line_height_percent(percent: u32) -> f64 {
    font_size_percent(percent) * f64::from(Text::Caption.line_height_permille()) / 1000.0
}

/// The AppKit font weight (`NSFontWeight`, from -1.0 to 1.0) of a CSS weight:
/// the value AppKit names for each step of the CSS scale.
pub const fn font_weight_scale(css: u32) -> f64 {
    match css {
        0..=150 => -0.8,
        151..=250 => -0.6,
        251..=350 => -0.4,
        351..=450 => 0.0,
        451..=550 => 0.23,
        551..=625 => 0.3,
        // Past semibold, short of bold: the variable face draws it between the two faces.
        626..=675 => 0.35,
        676..=750 => 0.4,
        751..=850 => 0.56,
        _ => 0.62,
    }
}

impl TranslationTable for AppKitTable {
    fn spacing(&self, name: Spacing) -> u32 {
        match name {
            // The margin of a page: the left and right margin of every card and heading.
            Spacing::Page => DesignValues::spacing(Spacing::Page),
            // The gap between groups: `.group`, as the pages declare it.
            Spacing::Section => 22,
            // The standard space between related controls.
            Spacing::Related => 8,
            Spacing::Tight => 4,
            // The gaps of the pages of the app.
            Spacing::Head => 18,
            Spacing::Banner => 16,
            Spacing::Group => 22,
            Spacing::Heading => 8,
            Spacing::Row | Spacing::RowCompact => DesignValues::spacing(name),
            // The title line to its description: `.copy>p { margin-top: 2px }`,
            // now that both lines hold the 1.45 line height the core declares.
            Spacing::Help => 2,
            Spacing::HeadingIndent => 2,
            Spacing::RowPadH => 12,
            Spacing::RowPadV => 12,
            Spacing::RuleRowPadH => 14,
            Spacing::CompactIndent => 44,
            Spacing::ControlPadV => 10,
            Spacing::ControlPadH => 12,
            Spacing::Symbol => 6,
            Spacing::PanelInset => 10,
            Spacing::TextInset => 9,
            Spacing::Float => 14,
            // `.screen { margin-bottom: 14px }`.
            Spacing::BelowPagePicture => 14,
            Spacing::NavBand => 4,
            // The stack that holds the rows of a group spaces them as related controls.
            Spacing::ListRowGap => 8,
            // The parts of a row that stacks them: `.row.stack`.
            Spacing::Stacked => 10,
            // The options of a choice on one line: `.radios.inline` column gap.
            Spacing::InlineOption => 18,
            // The lines of a wrapped `.radios.inline` choice: its row gap.
            Spacing::InlineOptionLine => 6,
            // A sheet's padding and the gap under its head (`.sheet`, `.sheet-head`).
            Spacing::Sheet => 20,
            Spacing::SheetHead => 16,
            // The filter line of Atalhos over the list: `.sc-filter { margin-bottom: 14px }`.
            Spacing::FilterRow => 14,
            // A caption stands 2 px under its label and the options of a column stand 8 px
            // apart (`.check small`, `.radios { gap: 8px }`); the prototype measures the help
            // 2 px past the radio line on macOS.
            Spacing::Caption => 2,
            Spacing::OptionColumn => 8,
            Spacing::RowDescription => 2,
            // The keys of a combination stand the drawn key cap gap apart (`.keys`).
            Spacing::Keycap => tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.keycap.gap,
        }
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        match name {
            // `NSControl.ControlSize.regular` and `.small`.
            ControlSize::Regular => 22,
            ControlSize::Compact => 19,
        }
    }

    fn text(&self, name: Text) -> u32 {
        // The line the core measures is the whole point above the line it draws:
        // the body's 18.85 pt stands at 19 there, and a paragraph draws its own fraction.
        self.text(name).ceil() as u32
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::HeaderGap => 20,
            // The row of the app is as tall as a plain row.
            Measure::MinRowHeight => 50,
            // A row that holds a description under its title is as tall as the row of a
            // single line: the description's line stands inside the row's own insets.
            Measure::DescribedRowHeight => 50,
            Measure::SingleRowHeight => 50,
            Measure::AppTileSize => 32,
            // A rule row is as tall as a rule card row.
            Measure::RuleRowMinHeight => 58,
            // The text of a row keeps 60 pt at its least.
            Measure::MinTextWidth => 60,
            // The priorities AppKit gives the constraints of a row.
            Measure::RowTextCompressionResistance => 250,
            // The label of a button holds out before the text of a row.
            Measure::ButtonCompressionResistance => 260,
            // The width of the sidebar.
            Measure::SidebarWidth => 220,
            Measure::FooterHeight => 44,
            Measure::ValueWidth => 76,
            Measure::SwatchWidth => 50,
            // A whole number beside its title keeps the value column's box.
            Measure::NumberBoxWidth => 76,
            // The least width of a field of a form line.
            Measure::EntryMinWidth => 140,
            Measure::FilterFieldMinWidth => 180,
            // The core owns this width; this library does not pick another.
            Measure::SelectorWidth => 158,
            Measure::AgentCommandMinWidth => 160,
            // `.page-head p` is 62 `ch`; `wrap_text` counts a `ch` as the digit
            // zero of the font.
            Measure::IntroChars => 62,
            Measure::SliderWidth => 150,
            // The slider already has this width, so its look does not change.
            Measure::SliderPreferredWidth => 160,
            // The macOS slider has no narrow form; it keeps the width of the slider.
            Measure::SliderNarrowWidth => 160,
            Measure::PopupMaxWidth => 360,
            // `.page` in the compact form: `padding: 16px 14px`.
            Measure::CompactInset => 14,
            // The corner radius of a card of the app.
            Measure::CardRadius => 9,
            Measure::CardBorder => 1,
            // `titled` puts the heading label of a group at the top of the group's own stack,
            // above the rows: the band is the line height of that heading, the whole
            // point the core measures with.
            Measure::GroupTitleBand => self.text(Text::Heading).ceil() as u32,
            // A title holds its width one step above the `NSLayoutPriorityDefaultHigh` (750) of
            // the equal-width link between two titles, so the link never wraps a title; the knob
            // of a slider keeps its width below it, so the width of a stacked row wins.
            // The narrowest a card of a page may be.
            Measure::CardMinWidth => 230,
            Measure::GalleryCardMinWidth => 130,
            // A card of the areas board (two fit a narrow window) and the monitor name before a
            // cell of the layouts table.
            Measure::AreaCardMinWidth => 170,
            // Source-list row, its symbol and its search box; the results list
            // is 140 pt wider than the box; the title bar is the least row and a related gap.
            // `.nav-item` (34) and the 2 of the gap under it: a source list gives
            // no space between its rows, so the row carries the gap (GtkListBox does the same).
            Measure::NavRowHeight => 36,
            Measure::NavIconSize => 18,
            // The side of the square mark of the application, as the identity card shows it.
            Measure::BrandMarkSize => 56,
            Measure::IdentityCardMinHeight => 130,
            Measure::LicenseSummaryMinHeight => 113,
            Measure::SearchHeight => 32,
            Measure::SearchPopupExtra => 140,
            Measure::TitlebarHeight => 46,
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
            Measure::PageFadeMillis => 160,
            Measure::HudFadeStepMillis => 16,
            // The row of a control: the height of the AppKit control.
            Measure::RowHeight => 22,
            // An average character of the body font: 3/5 of its 13 pt line, rounded down.
            Measure::CharPx => 7,
            Measure::MonitorNameMinWidth => 64,
            // Apple HIG, Accessibility, Buttons and controls: a macOS control is at least 20 x 20 pt.
            // https://developer.apple.com/design/human-interface-guidelines/accessibility#Buttons-and-controls
            Measure::MinTarget => 20,
            // The 760 pt page includes 28 pt padding on each side.
            Measure::PageColumnMaxWidth => 704,
            Measure::Hairline => 1,
            // No cap: a paragraph of a card wraps at the width of its card; the Apple HIG gives
            // no figure for it.
            Measure::ParagraphMaxWidth => u32::MAX,
            // Pixels (`.toast`, `.bulk`, `.page-head p` 62ch, `.banner` bar 4 px); the rest is
            // what the macOS peers keep today.
            Measure::BannerBar => 4,
            Measure::DropLine => 2,
            Measure::IconSide => 16,
            // The side of the menu-bar mark (the PNG side of `status_icon`): 18 pt of the 22 pt
            // menu-bar working area, as tall as the system icons; the 18/36 px PNGs carry no
            // transparent padding.
            Measure::StatusItemSide => 18,
            Measure::ToastMaxWidth => 560,
            Measure::ControlHeight => 30,
            // The column grows past 220 for a longer name, as in every library,
            // so no locale wraps a page name (`Espacios de trabajo y ventanas`).
            Measure::SidebarMaxPercent => 140,
            Measure::FormLabelPercent => 40,
            Measure::HeadingTitleMaxPercent => 50,
            Measure::MarkRadiusPercent => 25,
            Measure::RadioTitleInset => 20,
            Measure::SidebarRowInset => 16,
            Measure::SidebarInset => 8,
            Measure::SidebarIconGap => 10,
            // The editor sheet of the rules, as wide as a form.
            Measure::FormDialogWidth => 520,
            Measure::FormDialogMinHeight => 520,
            // The wide sheet (`.sheet.wide`).
            Measure::WideDialogWidth => 640,
        }
    }

    /// A segmented group is one `NSSegmentedControl`; its chips are the segments.
    fn one_control(&self, look: Look) -> bool {
        look == Look::Segmented
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(Measure::RuleRowMinHeight) + self.metric(Measure::Hairline)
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
    fn brand_text_uses_the_scale_declared_by_the_core() {
        let expected = SYSTEM_FONT_SIZE * f64::from(Text::Brand.em_permille()) / 1000.0;
        assert_eq!(font_size(Text::Brand), expected);
    }

    /// Every name of `tessera-ui` has a native value that takes room.
    #[test]
    fn every_name_translates_to_a_value_that_takes_room() {
        let table = AppKitTable;
        for name in Spacing::ALL {
            // A caption stands past its label (`.check small`): zero stays allowed.
            assert!(
                table.spacing(*name) > 0 || *name == Spacing::Caption,
                "{name:?}"
            );
        }
        for name in ControlSize::ALL {
            assert!(table.control_size(*name) > 0, "{name:?}");
        }
        for name in Text::ALL {
            assert!(table.text(*name) > 0.0, "{name:?}");
        }
        for name in Measure::ALL {
            assert!(table.metric(*name) > 0, "{name:?}");
        }
    }

    #[test]
    fn the_sidebar_holds_its_floor_and_widens_for_a_longer_name() {
        let table = AppKitTable;
        let shell = tessera_ui::toolkit::layout::LayoutSpec::of(
            tessera_ui::toolkit::component::NodeKind::Window,
        );
        let width = |page| tessera_ui::toolkit::layout::sidebar_width(&shell, &table, page, 0);
        let floor = table.metric(Measure::SidebarWidth);
        assert_eq!(width(100), floor);
        assert!(width(166) > floor);
        assert!(width(300) > width(166));
    }

    /// A page breathes more than a group of related controls, and a title is taller than its
    /// caption.
    #[test]
    fn the_names_keep_the_order_they_stand_for() {
        let table = AppKitTable;
        assert!(table.spacing(Spacing::Page) > table.spacing(Spacing::Related));
        assert!(table.spacing(Spacing::Related) > table.spacing(Spacing::Tight));
        assert!(
            table.control_size(ControlSize::Regular) > table.control_size(ControlSize::Compact)
        );
        assert!(table.text(Text::Title) > table.text(Text::Caption));
    }
}

#[cfg(test)]
mod weight_tests {
    use super::font_weight_scale;

    #[test]
    fn font_weight_scale_follows_the_css_scale() {
        assert_eq!(font_weight_scale(100), -0.8);
        assert_eq!(font_weight_scale(400), 0.0);
        assert_eq!(font_weight_scale(600), 0.3);
        assert_eq!(font_weight_scale(650), 0.35);
        assert_eq!(font_weight_scale(700), 0.4);
        assert_eq!(font_weight_scale(900), 0.62);
        let steps: Vec<f64> = (100..=900).step_by(50).map(font_weight_scale).collect();
        assert!(steps.windows(2).all(|pair| pair[0] <= pair[1]));
    }
}
