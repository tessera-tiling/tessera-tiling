// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::{PreferencesModel, Welcome, welcome};
#[test]
fn welcome_window_has_five_named_commands_in_every_language() {
    for locale in shipped_locales() {
        let mut model =
            PreferencesModel::from_config(&Default::default(), &Localizer::with_locale(locale));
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
