// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 side of the control choice: [`WinUiProfile`] says which Fluent control draws each
//! kind of node, [`WinUiTranslation`] gives each semantic name its Fluent value and [`PrefsMetrics`]
//! holds the pixel values the preference pages draw at. Pure, so it is tested on every host.

use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::layout::{ShellFrame, TranslationTable};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui_tables::windows::Win32Translation;

const CARD_INSET: u32 = {
    let card =
        tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::provider::Design::Windows)
            .card;
    card.border_width + card.padding_inline
};

/// The Fluent control class that realizes each kind of node.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinUiProfile;

impl WinUiProfile {
    /// The WinUI 3 class of the control that draws `kind`.
    pub const fn control(kind: NodeKind) -> &'static str {
        match kind {
            NodeKind::Window | NodeKind::SecondarySurface | NodeKind::Hud => {
                "Microsoft.UI.Xaml.Window"
            }
            NodeKind::Header | NodeKind::Footer => "Microsoft.UI.Xaml.Controls.Grid",
            NodeKind::Sidebar => "Microsoft.UI.Xaml.Controls.NavigationView",
            NodeKind::NavItem => "Microsoft.UI.Xaml.Controls.NavigationViewItem",
            NodeKind::Separator => "Microsoft.UI.Xaml.Controls.NavigationViewItemSeparator",
            NodeKind::Search | NodeKind::SearchPopup => "Microsoft.UI.Xaml.Controls.AutoSuggestBox",
            NodeKind::Page => "Microsoft.UI.Xaml.Controls.ScrollViewer",
            NodeKind::Group => "Microsoft.UI.Xaml.Controls.StackPanel",
            NodeKind::Fold => "Microsoft.UI.Xaml.Controls.Expander",
            NodeKind::Card => "CommunityToolkit.WinUI.Controls.SettingsCard",
            NodeKind::List | NodeKind::Table => "Microsoft.UI.Xaml.Controls.ListView",
            NodeKind::ListRow => "Microsoft.UI.Xaml.Controls.ListViewItem",
            NodeKind::Chip | NodeKind::Button | NodeKind::FieldButton => {
                "Microsoft.UI.Xaml.Controls.Button"
            }
            NodeKind::Diagram | NodeKind::Preview | NodeKind::AreaBoard => {
                "Microsoft.UI.Xaml.Controls.Canvas"
            }
            NodeKind::Switch => "Microsoft.UI.Xaml.Controls.ToggleSwitch",
            NodeKind::Choice => "Microsoft.UI.Xaml.Controls.ComboBox",
            NodeKind::Radio => "Microsoft.UI.Xaml.Controls.RadioButton",
            NodeKind::Entry | NodeKind::TextField | NodeKind::ShortcutRecorder => {
                "Microsoft.UI.Xaml.Controls.TextBox"
            }
            NodeKind::Number => "Microsoft.UI.Xaml.Controls.NumberBox",
            NodeKind::Color => "Microsoft.UI.Xaml.Controls.ColorPicker",
            NodeKind::MenuButton => "Microsoft.UI.Xaml.Controls.DropDownButton",
            NodeKind::Link => "Microsoft.UI.Xaml.Controls.HyperlinkButton",
            NodeKind::Note | NodeKind::Info => "Microsoft.UI.Xaml.Controls.TextBlock",
            NodeKind::Feedback | NodeKind::Banner => "Microsoft.UI.Xaml.Controls.InfoBar",
            NodeKind::Dialog | NodeKind::Question | NodeKind::Sheet => {
                "Microsoft.UI.Xaml.Controls.ContentDialog"
            }
            NodeKind::Toast | NodeKind::Notification => "Microsoft.UI.Xaml.Controls.TeachingTip",
            NodeKind::TrayMenu => "Microsoft.UI.Xaml.Controls.MenuFlyout",
            NodeKind::MenuItem => "Microsoft.UI.Xaml.Controls.MenuFlyoutItem",
        }
    }
}

impl Profile for WinUiProfile {
    fn accent_uptake(part: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        match part {
            // The focus underline and the text of a link paint the accent in force too, but the
            // conformance check of the accent reads neither.
            tessera_ui::accent::AccentPart::Switch
            | tessera_ui::accent::AccentPart::Choice
            | tessera_ui::accent::AccentPart::Radio
            | tessera_ui::accent::AccentPart::Number
            | tessera_ui::accent::AccentPart::SelectedNavItem
            | tessera_ui::accent::AccentPart::Link
            | tessera_ui::accent::AccentPart::TextFocus
            | tessera_ui::accent::AccentPart::ShortcutRecorder
            | tessera_ui::accent::AccentPart::AccentChip => {
                tessera_ui::accent::AccentUptake::SystemAccent
            }
            tessera_ui::accent::AccentPart::PrimaryButton => {
                tessera_ui::accent::AccentUptake::Tinted
            }
        }
    }
    type Role = &'static str;

    fn role(kind: NodeKind) -> Self::Role {
        Self::control(kind)
    }

    fn role_at(site: &RoleSite) -> Self::Role {
        if site.kind == NodeKind::Switch && site.look == Look::CaptionedCheckbox {
            "Microsoft.UI.Xaml.Controls.CheckBox"
        } else {
            Self::control(site.kind)
        }
    }

    fn sidebar_role() -> Self::Role {
        Self::control(NodeKind::Sidebar)
    }

    fn placed_by_system(site: &RoleSite) -> bool {
        matches!(
            site.kind,
            NodeKind::TrayMenu | NodeKind::MenuItem | NodeKind::Notification
        )
    }
}

/// UI Automation heading level for a core heading: the page is 1, a group is 2, a line inside a group is 3.
#[must_use]
pub(crate) const fn uia_heading_level(level: tessera_ui::toolkit::component::HeadingLevel) -> u8 {
    use tessera_ui::toolkit::component::HeadingLevel;
    match level {
        HeadingLevel::One => 1,
        HeadingLevel::Two => 2,
        HeadingLevel::Three => 3,
    }
}

/// Fluent by name. WinUI 3 draws the same Windows 11 design the Win32 shell measures, so
/// it answers with that one table instead of a second copy of the numbers.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinUiTranslation(Win32Translation);

impl TranslationTable for WinUiTranslation {
    fn row_cards(&self) -> bool {
        self.0.row_cards()
    }

    fn spacing(&self, name: Spacing) -> u32 {
        self.0.spacing(name)
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        self.0.shell_frame(role)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        self.0.control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        self.0.text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        self.0.metric(name)
    }

    fn rule_row_step(&self) -> u32 {
        self.0.rule_row_step()
    }

    fn one_control(&self, look: Look) -> bool {
        self.0.one_control(look)
    }

    fn page_head_in_list(&self) -> bool {
        self.0.page_head_in_list()
    }
}

// The pixel values the Windows preference pages draw at, each taken from the WinUI 3 control
// styles (`microsoft-ui-xaml` `RadioButton_themeresources.xaml`), the Windows Community Toolkit
// `SettingsCard` style, or the Windows 11 type ramp
// (https://learn.microsoft.com/windows/apps/design/signature-experiences/typography).

/// The native metrics the WinUI pages draw with.
pub struct PrefsMetrics;

impl PrefsMetrics {
    /// The page title size: the Body Large step of the Windows 11 type ramp, 18/24 epx.
    pub const PAGE_TITLE_PX: u32 = DesignValues::WINDOWS_PAGE_TITLE_PX;
    /// The row title weight: 500 on the continuous `wght` axis of Segoe UI Variable, between
    /// its Regular (400) and Semibold (600).
    pub const ROW_TITLE_WEIGHT: Weight = DesignValues::WINDOWS_ROW_TITLE_WEIGHT;
    /// The radio row floor: the 32 px glyph area of a WinUI `RadioButton` plus the 6 px top of
    /// its `Padding` (8,6,0,0).
    pub const RADIO_ROW_HEIGHT_PX: u32 = DesignValues::WINDOWS_RADIO_ROW_HEIGHT_PX;
    /// The radio glyph: the Fluent `RadioButton` glyph of the Windows table,
    /// `Win32Translation::RADIO_GLYPH`.
    pub const RADIO_GLYPH_PX: u32 = Win32Translation::RADIO_GLYPH;
    /// Radio column indent into its row: the card border plus the card's inline pad, as the
    /// row frame draws them.
    pub const RADIO_INDENT_PX: u32 = CARD_INSET;
    /// A row title starts after the card border and the card's inline pad.
    pub const ROW_TITLE_INSET_PX: u32 = CARD_INSET;
}

#[cfg(test)]
mod table_tests {
    use tessera_ui_test_support::test_support::assert_wrapper_forwards;

    use super::{Win32Translation, WinUiTranslation};

    #[test]
    fn winui_table_forwards_every_answer_of_the_win32_table() {
        assert_wrapper_forwards(&WinUiTranslation::default(), &Win32Translation, &[]);
    }
}

#[cfg(test)]
mod heading_tests {
    use tessera_ui::toolkit::component::HeadingLevel;

    use super::uia_heading_level;

    #[test]
    fn page_and_group_titles_map_to_uia_heading_levels() {
        assert_eq!(uia_heading_level(HeadingLevel::One), 1);
        assert_eq!(uia_heading_level(HeadingLevel::Two), 2);
        assert_eq!(uia_heading_level(HeadingLevel::Three), 3);
    }
}

#[cfg(test)]
mod accent_ceiling {
    #[test]
    fn the_parts_left_to_the_system_accent_stay_under_the_ceiling() {
        tessera_ui_test_support::conformance::assert_accent_ceiling::<super::WinUiProfile>(
            "tessera-ui-windows",
        );
    }
}

#[test]
fn welcome_window_is_a_top_level_surface() {
    assert_eq!(
        WinUiProfile::control(NodeKind::SecondarySurface),
        WinUiProfile::control(NodeKind::Window)
    );
}
