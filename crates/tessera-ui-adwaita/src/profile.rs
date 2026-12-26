// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita profile: the native GObject type that realizes each kind of node.

use tessera_ui::preferences::pages::rows::is_popup_id;
use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::id::Surface as TreeSurface;
use tessera_ui::toolkit::profile::{Profile, RoleSite};

/// The libadwaita side of the node tree.
///
/// A role is the GObject type name of the native widget or object, or `None` when the session
/// desktop integration owns it (the tray menu and system notifications belong to
/// `tessera-ui-platform-freedesktop`).
#[derive(Clone, Copy, Debug)]
pub struct AdwProfile;

impl Profile for AdwProfile {
    fn accent_uptake(part: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        match part {
            tessera_ui::accent::AccentPart::Switch | tessera_ui::accent::AccentPart::Number => {
                tessera_ui::accent::AccentUptake::Tinted
            }
            // Libadwaita has no per-widget tint for these, so they follow the system accent.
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
            | NodeKind::Sheet
            | NodeKind::AreaBoard
            | NodeKind::Banner => "GtkBox",
            NodeKind::Card => tessera_ui_gtk_toolkit::CARD_BOX_TYPE,
            NodeKind::Toast => "AdwToast",
            NodeKind::Question => "AdwAlertDialog",
            NodeKind::NavItem => "GtkListBoxRow",
            NodeKind::Separator => "GtkSeparator",
            NodeKind::Link
            | NodeKind::FieldButton
            | NodeKind::ShortcutRecorder
            | NodeKind::MenuItem => "GtkButton",
            NodeKind::Button => "AdwActionRow",
            NodeKind::MenuButton => "GtkMenuButton",
            NodeKind::Search => "GtkSearchEntry",
            NodeKind::SearchPopup => "GtkPopover",
            NodeKind::Page => "GtkScrolledWindow",
            NodeKind::Group | NodeKind::List | NodeKind::Table => "GtkListBox",
            NodeKind::Chip | NodeKind::Fold => "GtkToggleButton",
            NodeKind::Diagram | NodeKind::Preview => "GtkDrawingArea",
            NodeKind::Switch => "AdwSwitchRow",
            NodeKind::Choice => "AdwComboRow",
            NodeKind::Radio => "GtkCheckButton",
            NodeKind::Entry => "AdwEntryRow",
            NodeKind::TextField => "GtkEntry",
            NodeKind::Number => "AdwSpinRow",
            NodeKind::Color => "GtkColorDialogButton",
            NodeKind::Dialog | NodeKind::SecondarySurface | NodeKind::Hud => "GtkWindow",
            NodeKind::TrayMenu | NodeKind::Notification => return None,
        })
    }

    fn sidebar_role() -> Option<&'static str> {
        Self::role(NodeKind::Sidebar)
    }

    /// Picks the native GObject type when placement changes the widget.
    ///
    /// A dialog footer is a `GtkBox` that holds its buttons instead of a window footer label. A
    /// bare group arranges its children in a `GtkBox` instead of a framed `GtkListBox`. A choice
    /// that is no `row:<id>/control` is a `GtkDropDown`: libadwaita draws a combo row only as the
    /// row itself. A switch or button outside `row:<id>/control` stays a plain GTK widget.
    fn role_at(site: &RoleSite) -> Option<&'static str> {
        match (site.kind, site.parent) {
            (NodeKind::Footer, Some(NodeKind::Dialog)) => Some("GtkBox"),
            (NodeKind::Group, parent)
                if site.lays_out_in_a_line()
                    || !site.titled
                    || site.look == Look::FormHeading
                    || site.id.surface() == TreeSurface::Hud
                    || parent
                        .is_none_or(|kind| kind == NodeKind::List || kind == NodeKind::Card) =>
            {
                Some("GtkBox")
            }
            // A choice that is no row's control nor the pop-up of one, as the layout box of an area
            // card that spans the card, is a plain drop-down: the factory makes it so.
            (NodeKind::Choice, _) if !site.is_row_control() && !is_popup_id(site.id) => {
                Some("GtkDropDown")
            }
            (NodeKind::Switch, _) if site.look == Look::CaptionedCheckbox => Some("GtkCheckButton"),
            (NodeKind::Switch, _) if !site.is_row_control() => Some("GtkSwitch"),
            (NodeKind::Button, _) if !site.is_row_control() => Some("GtkButton"),
            (NodeKind::Number, _) if !site.is_row_control() || site.is_value_box() => {
                Some("GtkSpinButton")
            }
            _ => Self::role(site.kind),
        }
    }
}

#[cfg(test)]
mod tests {
    use tessera_ui::toolkit::component::{Look, NodeKind};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::LayoutSpec;
    use tessera_ui::toolkit::profile::{Profile, RoleSite};

    use super::AdwProfile;

    #[test]
    fn single_choice_uses_radios_up_to_four_and_combo_row_past_four() {
        assert_eq!(AdwProfile::single_choice_role(2), Some("GtkCheckButton"));
        assert_eq!(
            AdwProfile::single_choice_role(AdwProfile::FEW_OPTIONS),
            Some("GtkCheckButton")
        );
        assert_eq!(
            AdwProfile::single_choice_role(AdwProfile::FEW_OPTIONS + 1),
            Some("AdwComboRow")
        );
    }

    /// A row number of the number-box width (the resize step) is the plain spin button of its row; any
    /// other row number is a spin row.
    #[test]
    fn a_value_width_number_is_a_plain_spin_button_and_a_row_number_is_a_spin_row() {
        use tessera_ui::toolkit::layout::SizeRule;
        use tessera_ui::toolkit::names::Measure;
        let control = NodeId::root(Surface::Preferences)
            .child("page")
            .child("group")
            .keyed("row", "item")
            .child("control");
        let row_number = LayoutSpec::of(NodeKind::Number);
        let value = LayoutSpec {
            size: SizeRule::Metric(Measure::NumberBoxWidth),
            ..LayoutSpec::of(NodeKind::Number)
        };
        let site = |layout| RoleSite {
            kind: NodeKind::Number,
            id: &control,
            layout,
            titled: true,
            parent: Some(NodeKind::ListRow),
            look: Look::Plain,
        };
        assert_eq!(AdwProfile::role_at(&site(&value)), Some("GtkSpinButton"));
        assert_eq!(AdwProfile::role_at(&site(&row_number)), Some("AdwSpinRow"));
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn row_controls_and_nested_choices_pick_the_expected_native_type() {
        let row = NodeId::root(Surface::Preferences)
            .child("page")
            .child("group")
            .keyed("row", "item");
        let control = row.child("control");
        let layout = LayoutSpec::of(NodeKind::Switch);
        let row_switch = RoleSite {
            kind: NodeKind::Switch,
            id: &control,
            layout: &layout,
            titled: true,
            parent: Some(NodeKind::ListRow),
            look: Look::Plain,
        };
        assert_eq!(AdwProfile::role_at(&row_switch), Some("AdwSwitchRow"));

        let bare_switch = RoleSite {
            kind: NodeKind::Switch,
            id: &row.child("select"),
            layout: &layout,
            titled: false,
            parent: Some(NodeKind::ListRow),
            look: Look::Plain,
        };
        assert_eq!(AdwProfile::role_at(&bare_switch), Some("GtkSwitch"));

        let list_choice = RoleSite {
            kind: NodeKind::Choice,
            id: &row.child("move"),
            layout: &layout,
            titled: false,
            parent: Some(NodeKind::ListRow),
            look: Look::Plain,
        };
        assert_eq!(AdwProfile::role_at(&list_choice), Some("GtkDropDown"));

        let row_choice = RoleSite {
            kind: NodeKind::Choice,
            id: &control,
            layout: &layout,
            titled: true,
            parent: Some(NodeKind::ListRow),
            look: Look::Plain,
        };
        assert_eq!(AdwProfile::role_at(&row_choice), Some("AdwComboRow"));
    }
}

#[cfg(test)]
mod accent_ceiling {
    #[test]
    fn the_parts_left_to_the_system_accent_stay_under_the_ceiling() {
        tessera_ui_test_support::conformance::assert_accent_ceiling::<super::AdwProfile>(
            "tessera-ui-adwaita",
        );
    }
}
