// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced profile: the a11y role each kind of node carries into the mirror.

use tessera_ui::toolkit::component::{NodeKind, Role};
use tessera_ui::toolkit::profile::{Profile, RoleSite};

/// The iced side of the node tree.
///
/// A role is the a11y [`Role`] the neutral tree carries: the mirror stores the node as the
/// core resolved it, so iced reports the core's role unchanged. The tray menu and system
/// notifications are placed by the session, not by iced ([`crate::services`] delegates them
/// to the platform backends).
#[derive(Clone, Copy, Debug)]
pub struct IcedProfile;

impl Profile for IcedProfile {
    fn accent_uptake(part: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        match part {
            tessera_ui::accent::AccentPart::Switch => tessera_ui::accent::AccentUptake::Tinted,
            // The theme primary may reach these too, but no read-back proves it yet.
            tessera_ui::accent::AccentPart::Choice
            | tessera_ui::accent::AccentPart::Radio
            | tessera_ui::accent::AccentPart::Number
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
    type Role = Role;

    fn role(kind: NodeKind) -> Role {
        kind.role()
    }

    fn placed_by_system(site: &RoleSite) -> bool {
        matches!(
            site.kind,
            NodeKind::TrayMenu | NodeKind::MenuItem | NodeKind::Notification
        )
    }

    fn sidebar_role() -> Role {
        Self::role(NodeKind::Sidebar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule of the radio group: up to five visible options a radio button, past it a popup.
    #[test]
    fn a_single_choice_is_a_radio_for_few_options_and_a_popup_for_many() {
        assert_eq!(IcedProfile::single_choice_role(2), NodeKind::Radio.role());
        assert_eq!(
            IcedProfile::single_choice_role(IcedProfile::FEW_OPTIONS + 1),
            NodeKind::Choice.role()
        );
    }

    #[test]
    fn the_session_places_the_tray_menu_and_notifications() {
        let layout = tessera_ui::toolkit::layout::LayoutSpec::of(NodeKind::TrayMenu);
        let id =
            tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences);
        let tray = RoleSite {
            kind: NodeKind::TrayMenu,
            id: &id,
            layout: &layout,
            titled: true,
            parent: None,
            look: tessera_ui::toolkit::component::Look::Plain,
        };
        assert!(IcedProfile::placed_by_system(&tray));
    }
}

#[cfg(test)]
mod accent_ceiling {
    #[test]
    fn the_parts_left_to_the_system_accent_stay_under_the_ceiling() {
        tessera_ui_test_support::conformance::assert_accent_ceiling::<super::IcedProfile>(
            "tessera-ui-iced",
        );
    }
}
