// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::{PreferencesModel, Welcome, welcome};
#[test]
fn welcome_window_has_five_named_commands_in_every_language() {
    for locale in shipped_locales() {
        let mut model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale(locale),
        );
        assert!(welcome::tree(&model).is_none());
        model.welcome = Some(Welcome {
            start_at_login: Some(true),
            needs_permission: false,
            can_arrange: true,
        });
        let tree = welcome::tree(&model).unwrap();
        let rows = &tree.children[2].children;
        assert_eq!(rows.len(), 5);
        for row in rows {
            assert!(row.accessible_name.is_some());
        }
        let footer = tree.children.last().unwrap();
        assert_eq!(footer.children.len(), 2);
        assert!(footer.children[1].enabled);
        model.welcome.as_mut().unwrap().can_arrange = false;
        let tree = welcome::tree(&model).unwrap();
        assert!(!tree.children.last().unwrap().children[1].enabled);
    }
}

#[test]
fn welcome_window_tray_explains_the_hold_in_every_locale() {
    use tessera_ui::tray::TrayMenuModel;
    let mut model = TrayMenuModel::new(false, tessera_core::layout::LayoutId::Floating, vec![]);
    model.waiting_for_answer = true;
    for locale in shipped_locales() {
        let l = Localizer::with_locale(locale);
        assert_eq!(
            model.tooltip(&l),
            l.text(tessera_i18n::ids::UI_WELCOME_TOOLTIP)
        );
    }
}

#[test]
fn welcome_window_events_and_unavailable_login() {
    use tessera_ui::preferences::{PreferencesChange as C, WelcomePress, edit::Edit};
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    );
    let mut state = Welcome {
        start_at_login: None,
        needs_permission: false,
        can_arrange: false,
    };
    model.welcome = Some(state);
    let install = welcome::Install::default();
    let tree = install.tree(&model).unwrap();
    let login = tree
        .children
        .iter()
        .find(|n| n.id == welcome::id().child("login"))
        .unwrap();
    assert!(!login.enabled && login.disabled_reason.is_some());
    assert!(welcome::event(state, &login.id, Edit::Toggle(true)).is_none());
    let main = welcome::main_button();
    assert!(welcome::event(state, &main, Edit::Press).is_none());
    state.needs_permission = true;
    assert_eq!(
        welcome::event(state, &main, Edit::Press),
        Some(welcome::Action::Permissions)
    );
    state.needs_permission = false;
    state.can_arrange = true;
    assert_eq!(
        welcome::event(state, &main, Edit::Press),
        Some(welcome::Action::Change(C::PressWelcome(
            WelcomePress::Arrange
        )))
    );
}

#[test]
fn welcome_window_header_waits_without_disabling_a_ready_switch() {
    use tessera_ui::preferences::pages::shell::{ShellOptions, shell_with};
    use tessera_ui::toolkit::component::NodeKind;
    let tree = shell_with(
        |_| true,
        tessera_ui::SectionId::Application,
        Some(false),
        &ShellOptions {
            waiting_for_answer: true,
            ..Default::default()
        },
    );
    let header = tree.nodes().find(|n| n.kind == NodeKind::Header).unwrap();
    let l = Localizer::with_locale("en");
    assert!(header.children.iter().any(|n| {
        n.text
            .as_ref()
            .is_some_and(|t| t.resolve(&l) == l.text(tessera_i18n::ids::UI_WELCOME_WAIT))
    }));
    assert!(
        header
            .children
            .iter()
            .any(|n| n.kind == NodeKind::Switch && n.enabled)
    );
}
