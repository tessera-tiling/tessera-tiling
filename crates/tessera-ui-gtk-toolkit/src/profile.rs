// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK profile: the native component of GTK 4 that realizes each kind of node.

use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface as TreeSurface;
use tessera_ui::toolkit::layout::{Axis, container_form};
use tessera_ui::toolkit::profile::{Profile, RoleSite};

/// The GTK side of the node tree. A role is the GTK type name of the native control, `None`
/// where GTK has no component (the tray and the notifier belong to `tessera-ui-platform-freedesktop`).
#[derive(Clone, Copy, Debug)]
pub struct GtkProfile;

impl Profile for GtkProfile {
    fn accent_uptake(part: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        match part {
            tessera_ui::accent::AccentPart::Switch | tessera_ui::accent::AccentPart::Number => {
                tessera_ui::accent::AccentUptake::Tinted
            }
            // GTK has no per-widget tint for these, so they follow the theme's accent.
            tessera_ui::accent::AccentPart::Choice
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
    type Role = Option<&'static str>;

    fn role(kind: NodeKind) -> Option<&'static str> {
        Some(match kind {
            NodeKind::Window => "GtkApplicationWindow",
            NodeKind::Header => "GtkHeaderBar",
            NodeKind::Footer | NodeKind::Note | NodeKind::Feedback | NodeKind::Info => "GtkLabel",
            NodeKind::Sidebar
            | NodeKind::ListRow
            | NodeKind::Banner
            | NodeKind::Sheet
            | NodeKind::Toast
            | NodeKind::AreaBoard => "GtkBox",
            NodeKind::Card => crate::peers::card_box::TYPE_NAME,
            NodeKind::NavItem => "GtkListBoxRow",
            NodeKind::Separator => "GtkSeparator",
            NodeKind::Button
            | NodeKind::Link
            | NodeKind::FieldButton
            | NodeKind::ShortcutRecorder
            | NodeKind::MenuItem => "GtkButton",
            NodeKind::MenuButton => "GtkMenuButton",
            NodeKind::Search => "GtkSearchEntry",
            NodeKind::SearchPopup => "GtkPopover",
            NodeKind::Page => "GtkScrolledWindow",
            NodeKind::Group | NodeKind::List | NodeKind::Table => "GtkListBox",
            NodeKind::Chip | NodeKind::Fold => "GtkToggleButton",
            NodeKind::Diagram | NodeKind::Preview => "GtkDrawingArea",
            NodeKind::Switch => "GtkSwitch",
            NodeKind::Choice => "GtkDropDown",
            NodeKind::Radio => "GtkCheckButton",
            NodeKind::Entry | NodeKind::TextField => "GtkEntry",
            NodeKind::Number => "GtkSpinButton",
            NodeKind::Color => "GtkColorDialogButton",
            NodeKind::Dialog | NodeKind::Question | NodeKind::SecondarySurface | NodeKind::Hud => {
                "GtkWindow"
            }
            NodeKind::TrayMenu | NodeKind::Notification => return None,
        })
    }

    fn sidebar_role() -> Option<&'static str> {
        Self::role(NodeKind::Sidebar)
    }

    /// Where a node sits changes two components: the footer of a dialog is a box that hosts the
    /// buttons answering it (the footer of a window is a line of text), and a group that wraps,
    /// has no title, sits in the HUD or has no list for a parent only arranges its children, so
    /// it is a box, not a framed list. A chip drawn as a tag is a label.
    fn role_at(site: &RoleSite) -> Option<&'static str> {
        let group = container_form(site.layout, site.look, false, &DrawnValues::DEFAULT);
        match (site.kind, site.parent) {
            (NodeKind::Footer, Some(NodeKind::Dialog)) => Some("GtkBox"),
            // A tag states a fact and is not pressed: a pill of text, no toggle.
            (NodeKind::Chip, _) if matches!(site.look, Look::Tag(_)) => Some("GtkLabel"),
            (NodeKind::Group, parent)
                if group.wrap
                    || !site.titled
                    || site.look == Look::FormHeading
                    || group.axis == Axis::Horizontal
                    || site.id.surface() == TreeSurface::Hud
                    || parent
                        .is_none_or(|kind| kind == NodeKind::List || kind == NodeKind::Card) =>
            {
                Some("GtkBox")
            }
            (NodeKind::Switch, _) if site.look == Look::CaptionedCheckbox => Some("GtkCheckButton"),
            _ => Self::role(site.kind),
        }
    }
}

#[cfg(test)]
mod accent_ceiling {
    #[test]
    fn the_parts_left_to_the_system_accent_stay_under_the_ceiling() {
        tessera_ui_test_support::conformance::assert_accent_ceiling::<super::GtkProfile>(
            "tessera-ui-gtk",
        );
    }
}
