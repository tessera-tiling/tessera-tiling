// SPDX-License-Identifier: GPL-3.0-or-later
//! The Notifications section is decided by tessera-ui: the channels offered, their label and
//! help ids, the selected one, and when the overlay sub-rows show.

use tessera_settings::NotificationStyle;
use tessera_ui::Desktop;
use tessera_ui::view_model::{notification_overlay_rows_shown, notification_section};

#[test]
fn offers_overlay_then_system_with_help_ids() {
    let section = notification_section(
        NotificationStyle::Hud,
        Default::default(),
        Some(Desktop::Gnome.notice_style_label()),
    );
    let styles: Vec<_> = section.options.iter().map(|o| o.style).collect();
    assert_eq!(styles, [NotificationStyle::Hud, NotificationStyle::System]);
    let helps: Vec<_> = section.options.iter().map(|o| o.help_id).collect();
    assert_eq!(
        helps,
        [
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_OVERLAY_HELP,
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_HELP
        ]
    );
}

#[test]
fn exactly_the_saved_style_is_selected() {
    for (style, index) in [(NotificationStyle::Hud, 0), (NotificationStyle::System, 1)] {
        let section = notification_section(style, Default::default(), None);
        assert_eq!(section.selected(), index);
        assert_eq!(section.options.iter().filter(|o| o.selected).count(), 1);
    }
}

#[test]
fn overlay_rows_show_only_on_the_overlay_channel() {
    assert!(
        notification_section(NotificationStyle::Hud, Default::default(), None).overlay_rows_shown
    );
    assert!(
        !notification_section(NotificationStyle::System, Default::default(), None)
            .overlay_rows_shown
    );
    assert!(notification_overlay_rows_shown(NotificationStyle::Hud));
    assert!(!notification_overlay_rows_shown(NotificationStyle::System));
}
#[test]
fn denied_notification_access_offers_a_prominent_settings_button() {
    use tessera_ui::SectionId;
    use tessera_ui::accent::{AccentPart, AccentUptake};
    use tessera_ui::notification::NotificationAccess;
    use tessera_ui::preferences::pages::application;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::profile::Profile;
    use tessera_ui::view_model::PreferencesDraft;

    struct TestProfile;
    impl Profile for TestProfile {
        type Role = NodeKind;
        fn role(kind: NodeKind) -> NodeKind {
            kind
        }
        fn sidebar_role() -> NodeKind {
            NodeKind::Sidebar
        }
        fn accent_uptake(_: AccentPart) -> AccentUptake {
            AccentUptake::SystemAccent
        }
    }
    fn buttons(node: &TreeNode) -> Vec<&TreeNode> {
        std::iter::once(node)
            .filter(|node| {
                node.kind == NodeKind::Button
                    && node.text.as_ref().is_some_and(|text| {
                        text.id == tessera_i18n::ids::UI_BUTTON_OPEN_NOTIFICATION_SETTINGS.as_str()
                    })
            })
            .chain(node.children.iter().flat_map(buttons))
            .collect()
    }
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.general.notification_access = NotificationAccess::Denied;
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let pages = draft.pages(&localizer);
    let page = pages
        .iter()
        .find(|page| page.section == SectionId::Application)
        .unwrap();
    let tree = application::page::<TestProfile>(&NodeId::root(Surface::Preferences), page).unwrap();
    let buttons = buttons(&tree);
    assert_eq!(buttons.len(), 1);
    assert!(buttons[0].prominent);
}
