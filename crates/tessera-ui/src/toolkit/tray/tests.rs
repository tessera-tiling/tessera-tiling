// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_core::layout::LayoutId;

#[rstest::rstest]
#[case::absent(
    crate::IntegrationState::Absent,
    tessera_i18n::ids::UI_INTEGRATION_TRAY_INSTALL,
    true
)]
#[case::unreadable(crate::IntegrationState::Unreadable("unreadable".into()), tessera_i18n::ids::UI_INTEGRATION_TRAY_INSTALL, false)]
#[case::outdated(
    crate::IntegrationState::Outdated,
    tessera_i18n::ids::UI_INTEGRATION_TRAY_UPDATE,
    false
)]
#[case::installed(
    crate::IntegrationState::Installed,
    tessera_i18n::ids::UI_INTEGRATION_TRAY_ENABLE,
    false
)]
#[case::next_login(
    crate::IntegrationState::NextLogin,
    tessera_i18n::ids::UI_INTEGRATION_RESULT_INSTALLED,
    false
)]
#[case::waiting(
    crate::IntegrationState::Waiting,
    tessera_i18n::ids::UI_INTEGRATION_SCRIPT_WAITING,
    false
)]
#[case::connected(
    crate::IntegrationState::Connected,
    tessera_i18n::ids::UI_INTEGRATION_SCRIPT_WAITING,
    false
)]
fn tray_integration_state_offers_consent_only_when_install_is_available(
    #[case] state: crate::IntegrationState,
    #[case] text: tessera_i18n::Message,
    #[case] asks_consent: bool,
) {
    for waiting_for_answer in [false, true] {
        let mut model = TrayMenuModel::new(false, LayoutId::Grid, vec![]);
        model.waiting_for_answer = waiting_for_answer;
        model.integration = Some(crate::IntegrationStatus {
            kind: crate::IntegrationKind::script(),
            state: state.clone(),
            location: String::new(),
        });
        let tree = tray_menu(&model);
        let item = tree.get(&tray_menu_id().child("organize")).unwrap();
        assert_eq!(item.text, Some(TextRef::new(text)));
        let expected = if waiting_for_answer {
            TrayAction::OpenWelcome
        } else if asks_consent {
            TrayAction::AskIntegrationInstall
        } else {
            TrayAction::OpenPage(SectionId::Session)
        };
        assert_eq!(
            item.action,
            Some(expected),
            "{state:?}, welcome={waiting_for_answer}"
        );
        assert!(item.enabled);
    }
}

#[test]
fn tray_integration_absent_from_model_keeps_organize_action() {
    let model = TrayMenuModel::new(true, LayoutId::Grid, vec![]);
    let tree = tray_menu(&model);
    let item = tree.get(&tray_menu_id().child("organize")).unwrap();
    assert_eq!(item.action, Some(TrayAction::ToggleTiling));
    assert!(item.enabled);
}

#[test]
fn a_missing_permission_marks_the_items_that_need_the_user_with_the_warning_glyph() {
    let tree = tray_menu(
        &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid])
            .with_permission_missing(true),
    );
    let organize = tree
        .root()
        .children
        .iter()
        .find(|child| child.attention.is_some())
        .expect("the organize item asks for attention");
    assert_eq!(organize.symbol, Some(Symbol::Warning));
    assert_eq!(tree.root().symbol, Some(Symbol::Warning));
}

/// The layout submenu of a menu that knows one custom layout, `spiral`, when offered.
fn layout_submenu(offered: bool) -> TreeNode {
    let tree = tray_menu(
        &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid]).with_custom_layouts(
            if offered {
                vec!["spiral".to_owned()]
            } else {
                vec![]
            },
            None,
        ),
    );
    tree.root()
        .children
        .iter()
        .find(|child| child.id.to_string().ends_with("/layout"))
        .expect("the menu has the layout submenu")
        .clone()
}

fn opens_pro(node: &TreeNode) -> bool {
    node.action == SectionId::by_slug("pro").map(TrayAction::OpenPage)
}

#[test]
fn on_an_unknown_platform_no_custom_layout_is_listed() {
    let submenu = layout_submenu(false);
    assert!(
        !submenu
            .children
            .iter()
            .any(|child| child.text == Some(TextRef::verbatim("spiral")) || opens_pro(child)),
        "{:?}",
        submenu.children
    );
}

#[test]
fn a_licensed_custom_layout_is_chosen_from_the_menu() {
    let submenu = layout_submenu(true);
    let spiral = submenu
        .children
        .iter()
        .find(|child| child.text == Some(TextRef::verbatim("spiral")))
        .expect("listed");
    assert!(spiral.enabled);
    assert_eq!(
        spiral.action,
        Some(TrayAction::SelectCustomLayout("spiral".to_owned()))
    );
    assert!(!submenu.children.iter().any(opens_pro));
}

#[test]
fn broken_configuration_tray_exposes_the_file_and_keeps_restore_available() {
    let mut model = TrayMenuModel::new(false, tessera_core::layout::LayoutId::Grid, vec![]);
    model.configuration_broken = Some("line 14".into());
    let tree = tray_menu(&model);
    let items = tray_items(&tree, &Localizer::with_locale("en"));
    assert_eq!(items[0].label, "line 14");
    assert_eq!(items[1].action, Some(TrayAction::OpenConfigFile));
    assert!(
        items
            .iter()
            .any(|i| i.action == Some(TrayAction::RestoreWindowPositions) && i.enabled)
    );
    assert!(
        !items
            .iter()
            .any(|i| i.action == Some(TrayAction::ToggleTiling) && i.enabled)
    );
    model.permission_missing = true;
    assert_ne!(
        tray_items(&tray_menu(&model), &Localizer::with_locale("en"))[0].label,
        "line 14"
    );
}

#[test]
fn broken_configuration_tray_and_stopped_with_or_without_permission() {
    let l = Localizer::with_locale("en");
    for stopped in [false, true] {
        for permission in [false, true] {
            for broken in [false, true] {
                let mut model =
                    TrayMenuModel::new(false, tessera_core::layout::LayoutId::Grid, vec![]);
                model.stopped = stopped;
                model.permission_missing = permission;
                model.configuration_broken = broken.then(|| "line 14".into());
                let tree = tray_menu(&model);
                let items = tray_items(&tree, &l);
                assert_eq!(
                    items
                        .iter()
                        .any(|i| i.action == Some(TrayAction::OpenConfigFile) && i.enabled),
                    broken
                );
                assert_eq!(
                    tree.root().attention.is_some(),
                    stopped || permission || broken
                );
                let restart = Some(TrayAction::Relaunch);
                assert_eq!(
                    items.iter().filter(|item| item.action == restart).count(),
                    usize::from(stopped),
                    "the first level has the restart only while Tessera is stopped"
                );
                if stopped {
                    assert_eq!(items[0].label, l.text("ui-config-tray-stopped"));
                    assert!(items[1].action == restart && items[1].enabled);
                    if broken {
                        assert!(items[2].action == Some(TrayAction::OpenConfigFile));
                    }
                    assert!(
                        tree.nodes()
                            .any(|n| n.action == Some(TrayAction::Relaunch) && n.enabled)
                    );
                    assert!(
                        !tree
                            .nodes()
                            .any(|n| n.action == Some(TrayAction::RestoreWindowPositions)
                                && n.enabled)
                    );
                } else if permission {
                    assert_eq!(
                        items[0].label,
                        l.text(tessera_i18n::ids::UI_TRAY_STATE_PERMISSION)
                    );
                }
            }
        }
    }
}
