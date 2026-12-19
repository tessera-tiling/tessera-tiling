// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt roles of the neutral node kinds: the QML component and accessible role that realize each kind.

use tessera_ui::toolkit::component::{NodeKind as Kind, Role};
use tessera_ui::toolkit::profile::{Profile as ToolkitProfile, RoleSite};

/// What Qt calls a control: its QML component and its accessibility role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QtRole {
    /// The QML type of the delegate that draws the control (`SwitchRow`).
    pub qml: &'static str,
    /// The `Accessible.role` the delegate carries (`CheckBox`).
    pub accessible: &'static str,
}

/// What the Qt realizer picks for each kind of node.
#[derive(Clone, Copy, Debug)]
pub struct QtProfile;

impl ToolkitProfile for QtProfile {
    fn accent_uptake(part: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        match part {
            tessera_ui::accent::AccentPart::Number => tessera_ui::accent::AccentUptake::Tinted,
            // The palette accent may reach these too, but no read-back proves it yet.
            tessera_ui::accent::AccentPart::Switch
            | tessera_ui::accent::AccentPart::Choice
            | tessera_ui::accent::AccentPart::Radio
            | tessera_ui::accent::AccentPart::PrimaryButton
            | tessera_ui::accent::AccentPart::SelectedNavItem
            | tessera_ui::accent::AccentPart::Link
            | tessera_ui::accent::AccentPart::TextFocus
            | tessera_ui::accent::AccentPart::ShortcutRecorder
            | tessera_ui::accent::AccentPart::AccentChip => {
                tessera_ui::accent::AccentUptake::SystemAccent
            }
        }
    }
    type Role = QtRole;

    fn role(kind: Kind) -> QtRole {
        let qml = match kind {
            Kind::Window => "PreferencesWindow",
            Kind::Header | Kind::Footer => "ToolBar",
            Kind::Sidebar => "Sidebar",
            Kind::NavItem => "ItemDelegate",
            Kind::Search | Kind::SearchPopup => "SearchField",
            Kind::Page => "FormCardPage",
            Kind::Group => "GroupHeading",
            Kind::Fold => "FormDelegateCollapsible",
            Kind::Card => "CardSegment",
            Kind::List => "ListView",
            Kind::ListRow => "ItemDelegate",
            Kind::Chip => "Pill",
            Kind::Diagram | Kind::Preview => "RowDiagram",
            Kind::Switch => "SwitchRow",
            Kind::Choice | Kind::MenuButton => "ChoiceRow",
            Kind::Radio => "RadioRow",
            Kind::Entry | Kind::TextField => "EntryRow",
            Kind::Number => "NumberRow",
            Kind::Color => "ColorRow",
            Kind::Button | Kind::FieldButton => "ButtonRow",
            Kind::Link => "LinkButton",
            Kind::Note => "Label",
            Kind::Feedback | Kind::Banner => "InlineMessage",
            Kind::Info => "InfoRow",
            Kind::Table => "FormCard",
            Kind::Dialog | Kind::Question => "Dialog",
            Kind::Sheet => "OverlaySheet",
            Kind::Toast => "Toast",
            Kind::SecondarySurface => "ApplicationWindow",
            Kind::Hud => "HudWindow",
            Kind::TrayMenu => "Menu",
            Kind::MenuItem => "MenuItem",
            Kind::Notification => "Notification",
            Kind::ShortcutRecorder => "KeySequenceItem",
            Kind::AreaBoard => "AreasPanel",
            Kind::Separator => "Separator",
        };
        QtRole {
            qml,
            accessible: accessible(kind.role()),
        }
    }

    fn placed_by_system(site: &RoleSite) -> bool {
        matches!(
            site.kind,
            Kind::TrayMenu | Kind::MenuItem | Kind::Notification
        )
    }

    fn sidebar_role() -> QtRole {
        <Self as ToolkitProfile>::role(Kind::Sidebar)
    }
}

/// The `Accessible.role` Qt publishes for what AT-SPI reads as `role`.
fn accessible(role: Role) -> &'static str {
    match role {
        Role::Window => "Window",
        Role::Region => "Pane",
        Role::Navigation => "ToolBar",
        Role::NavigationItem => "PageTab",
        Role::Search | Role::TextField => "EditableText",
        Role::Group => "Grouping",
        Role::List => "List",
        Role::ListItem => "ListItem",
        Role::Switch => "CheckBox",
        Role::ComboBox => "ComboBox",
        Role::RadioButton => "RadioButton",
        Role::SpinButton => "SpinBox",
        Role::Button => "Button",
        Role::Link => "Link",
        Role::Label => "StaticText",
        Role::Image => "Graphic",
        Role::Status => "Indicator",
        Role::Alert => "AlertMessage",
        Role::Table => "Table",
        Role::Dialog => "Dialog",
        Role::Menu => "PopupMenu",
        Role::MenuItem => "MenuItem",
        Role::Separator => "Separator",
    }
}

#[cfg(test)]
mod accent_ceiling {
    #[test]
    fn the_parts_left_to_the_system_accent_stay_under_the_ceiling() {
        tessera_ui_test_support::conformance::assert_accent_ceiling::<super::QtProfile>(
            "tessera-ui-qt",
        );
    }
}
