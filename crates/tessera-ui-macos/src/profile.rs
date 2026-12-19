// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit side of the control choice: which native component realizes each kind.
//!
//! [`AppKitProfile`] is the only visual choice this provider makes: every
//! [`NodeKind`] maps to an AppKit class and the `NSAccessibility` role it reports, the list of
//! the sidebar is an `NSTableView`, and a single choice is a radio group up to [`AppKitProfile::FEW_OPTIONS`]
//! visible options and a pop-up past it (Apple HIG). It holds no AppKit type, so it runs on any
//! host; the native peers that realize the roles are in `crate::peers`.

use tessera_ui::accent::{AccentPart, AccentUptake};
use tessera_ui::preferences::pages::nav::list_id;
use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::profile::{Profile, RoleSite};

/// What AppKit calls a control: its class and its accessibility role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppKitRole {
    pub class: &'static str,
    pub ax_role: AxRole,
}

/// The AppKit side of the control choice.
#[derive(Clone, Copy, Debug)]
pub struct AppKitProfile;

impl AppKitProfile {
    /// The list of the sidebar: the table whose rows are the page buttons.
    const SIDEBAR_LIST: AppKitRole = AppKitRole {
        class: "NSTableView",
        ax_role: AxRole::Table,
    };

    /// The class and the accessibility role of the native component of `kind`.
    const fn class_of(kind: NodeKind) -> AppKitRole {
        let (class, ax_role) = match kind {
            NodeKind::Window => ("NSWindow", AxRole::Window),
            NodeKind::Header
            | NodeKind::Footer
            | NodeKind::Page
            | NodeKind::Group
            | NodeKind::ListRow
            | NodeKind::Toast => ("NSStackView", AxRole::Group),
            // A fold is its header and its body in one column of its own (`preferences::widgets::fold`).
            NodeKind::Fold => ("NSView", AxRole::Group),
            // The sidebar is the column of its search over its list (`SIDEBAR_LIST`).
            NodeKind::Sidebar => ("NSStackView", AxRole::Group),
            // A table of the tree is a column of the rows the tree declares.
            NodeKind::Table => ("NSStackView", AxRole::Table),
            // A row of the sidebar table: the source list exposes it as a row of the table.
            NodeKind::NavItem => ("NSTableView", AxRole::Row),
            NodeKind::Search => ("NSSearchField", AxRole::TextField),
            NodeKind::Card => ("NSBox", AxRole::Group),
            // The system separator box; decorative, so no assistive technology lists it.
            NodeKind::Separator => ("NSBox", AxRole::Group),
            NodeKind::List | NodeKind::SearchPopup => ("NSStackView", AxRole::List),
            NodeKind::Chip
            | NodeKind::Button
            | NodeKind::Link
            | NodeKind::FieldButton
            | NodeKind::ShortcutRecorder => ("NSButton", AxRole::Button),
            NodeKind::Diagram | NodeKind::Preview => ("NSImageView", AxRole::Image),
            // `NSSwitch` reports `AXButton` with the `AXSwitch` subrole.
            NodeKind::Switch => ("NSSwitch", AxRole::Button),
            NodeKind::Choice => ("NSPopUpButton", AxRole::PopUpButton),
            NodeKind::MenuButton => ("NSPopUpButton", AxRole::MenuButton),
            NodeKind::Radio => ("NSButton", AxRole::RadioButton),
            NodeKind::Entry | NodeKind::TextField => ("NSTextField", AxRole::TextField),
            NodeKind::Number => ("NSSlider", AxRole::Slider),
            NodeKind::Color => ("NSColorWell", AxRole::ColorWell),
            NodeKind::Note | NodeKind::Feedback | NodeKind::Info | NodeKind::Banner => {
                ("NSTextField", AxRole::StaticText)
            }
            // A sheet reports `AXSheet` only while it is attached; its window role is `AXWindow`.
            NodeKind::Dialog
            | NodeKind::Question
            | NodeKind::Sheet
            | NodeKind::SecondarySurface => ("NSWindow", AxRole::Window),
            NodeKind::Hud => ("NSPanel", AxRole::Panel),
            NodeKind::TrayMenu => ("NSStatusItem", AxRole::Menu),
            NodeKind::MenuItem => ("NSMenuItem", AxRole::MenuItem),
            NodeKind::Notification => ("UNUserNotificationCenter", AxRole::StaticText),
            NodeKind::AreaBoard => ("NSView", AxRole::Group),
        };

        AppKitRole { class, ax_role }
    }
}

impl Profile for AppKitProfile {
    fn accent_uptake(part: AccentPart) -> AccentUptake {
        match part {
            // The track fill of `NSSlider` and the bezel colour of a push button take the accent.
            AccentPart::Number | AccentPart::PrimaryButton => AccentUptake::Tinted,
            // AppKit offers these no public tint property a peer sets and reads back.
            AccentPart::Switch
            | AccentPart::Choice
            | AccentPart::Radio
            | AccentPart::SelectedNavItem
            | AccentPart::Link
            | AccentPart::TextFocus
            | AccentPart::ShortcutRecorder
            | AccentPart::AccentChip => AccentUptake::SystemAccent,
        }
    }
    type Role = AppKitRole;

    fn role(kind: NodeKind) -> AppKitRole {
        Self::class_of(kind)
    }

    /// A switch drawn as a check box (`Look::Checkbox`) is the system's check box: an
    /// `NSButton` that reports `AXCheckBox`.
    fn role_at(site: &RoleSite) -> AppKitRole {
        match (site.kind, site.look) {
            (NodeKind::List, _) if *site.id == list_id() => Self::SIDEBAR_LIST,
            // The line of the sidebar is a row of its table, as a nav item is.
            (NodeKind::Separator, _) if site.id.is_child_of(&list_id()) => AppKitRole {
                class: Self::SIDEBAR_LIST.class,
                ax_role: AxRole::Group,
            },
            (NodeKind::Info, Look::Report) => AppKitRole {
                class: "NSTextView",
                ax_role: AxRole::TextArea,
            },
            (NodeKind::Switch, Look::Checkbox | Look::CaptionedCheckbox) => AppKitRole {
                class: "NSButton",
                ax_role: AxRole::CheckBox,
            },
            _ => Self::class_of(site.kind),
        }
    }

    fn placed_by_system(site: &RoleSite) -> bool {
        matches!(
            site.kind,
            NodeKind::TrayMenu | NodeKind::MenuItem | NodeKind::Notification
        )
    }

    fn sidebar_role() -> AppKitRole {
        Self::SIDEBAR_LIST
    }
}

/// macOS `NSAccessibility` role assigned to an AppKit view node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AxRole {
    Window,
    Panel,
    TabGroup,
    Row,
    Group,
    PopUpButton,
    MenuButton,
    CheckBox,
    Slider,
    ColorWell,
    TextField,
    TextArea,
    Button,
    Table,
    StaticText,
    RadioButton,
    Image,
    List,
    Menu,
    MenuItem,
}

impl AxRole {
    /// Canonical macOS `NSAccessibilityRole` identifier.
    pub const fn as_ax_str(self) -> &'static str {
        match self {
            Self::Window => "AXWindow",
            Self::Panel => "AXPanel",
            Self::TabGroup => "AXTabGroup",
            Self::Row => "AXRow",
            Self::Group => "AXGroup",
            Self::PopUpButton => "AXPopUpButton",
            Self::MenuButton => "AXMenuButton",
            Self::CheckBox => "AXCheckBox",
            Self::Slider => "AXSlider",
            Self::ColorWell => "AXColorWell",
            Self::TextField => "AXTextField",
            Self::TextArea => "AXTextArea",
            Self::Button => "AXButton",
            Self::Table => "AXTable",
            Self::StaticText => "AXStaticText",
            Self::RadioButton => "AXRadioButton",
            Self::Image => "AXImage",
            Self::List => "AXList",
            Self::Menu => "AXMenu",
            Self::MenuItem => "AXMenuItem",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule of the radio group: up to five visible options a radio button, past it a pop-up.
    #[test]
    fn a_single_choice_is_a_radio_for_few_options_and_a_popup_for_many() {
        let few = AppKitProfile::single_choice_role(2);
        assert_eq!((few.class, few.ax_role), ("NSButton", AxRole::RadioButton));
        let edge = AppKitProfile::single_choice_role(AppKitProfile::FEW_OPTIONS);
        assert_eq!(edge, few);
        let many = AppKitProfile::single_choice_role(12);
        assert_eq!(
            (many.class, many.ax_role),
            ("NSPopUpButton", AxRole::PopUpButton)
        );
    }

    /// The page list of the window is the sidebar's list table, not a tab view, and the
    /// sidebar around it is the column that holds the search above it.
    #[test]
    fn the_page_list_is_the_sidebar_table() {
        assert_eq!(AppKitProfile::sidebar_role().class, "NSTableView");
        assert_eq!(AppKitProfile::role(NodeKind::Sidebar).class, "NSStackView");
        assert_eq!(
            <AppKitProfile as Profile>::role(NodeKind::NavItem).class,
            "NSTableView"
        );
    }

    /// Only the list of the sidebar is the table: any other list of the tree is a stack.
    #[test]
    fn only_the_sidebar_list_is_a_table() {
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::LayoutSpec;

        let layout = LayoutSpec::of(NodeKind::List);
        let at = |id: &NodeId| {
            AppKitProfile::role_at(&RoleSite {
                kind: NodeKind::List,
                id,
                layout: &layout,
                look: Look::Plain,
                titled: false,
                parent: None,
            })
        };
        let table = at(&list_id());
        assert_eq!((table.class, table.ax_role), ("NSTableView", AxRole::Table));
        let other = at(&NodeId::root(Surface::Preferences).child("other"));
        assert_eq!((other.class, other.ax_role), ("NSStackView", AxRole::List));
    }
}

#[cfg(test)]
mod accent_ceiling {
    #[test]
    fn the_parts_left_to_the_system_accent_stay_under_the_ceiling() {
        tessera_ui_test_support::conformance::assert_accent_ceiling::<super::AppKitProfile>(
            "tessera-ui-macos",
        );
    }
}
