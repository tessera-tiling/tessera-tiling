// SPDX-License-Identifier: GPL-3.0-or-later
//! The welcome window: the trees every provider draws of it.

use tessera_i18n::Localizer;

use super::{SWEPT_SCHEMES, viewport};
use crate::Platform;
use crate::preferences::PreferencesModel;
use crate::preferences::edit::Edit;
use crate::toolkit::component::{Tree, TreeNode};
use crate::toolkit::layout::Viewport;
use crate::toolkit::names::ColorScheme;
use crate::view_model::UiModel;

/// The secondary surface has its own opening width and no section or sidebar.
pub fn welcome_sweep(platform: Platform) -> impl Iterator<Item = (Tree, Viewport, ColorScheme)> {
    tessera_i18n::shipped_locales()
        .into_iter()
        .flat_map(move |locale| {
            [
                (true, false, Some(true)),
                (false, true, Some(false)),
                (false, false, None),
            ]
            .into_iter()
            .flat_map(move |(can_arrange, needs_permission, start_at_login)| {
                let localizer = Localizer::with_locale(locale);
                let mut model = UiModel::for_locale(locale).preferences;
                crate::test_support::platform_session::apply_platform_session(
                    &mut model, &localizer, platform,
                );
                model.welcome = Some(tessera_ui::preferences::Welcome {
                    can_arrange,
                    needs_permission,
                    start_at_login,
                });
                let mut root = tessera_ui::preferences::welcome::tree(&model).unwrap();
                assert_welcome(&root, &model);
                fn localize(node: &mut TreeNode, l: &Localizer) {
                    if let Some(text) = node.text.as_mut() {
                        *text = crate::toolkit::component::TextRef::verbatim(text.resolve(l));
                    }
                    for child in &mut node.children {
                        localize(child, l);
                    }
                }
                localize(&mut root, &localizer);
                let tree = Tree::new(root).unwrap();
                [430, 640].into_iter().flat_map(move |width| {
                    let tree = tree.clone();
                    SWEPT_SCHEMES
                        .into_iter()
                        .map(move |scheme| (tree.clone(), viewport(width), scheme))
                })
            })
        })
}

/// An interactive secondary surface for the native provider value checks.
pub fn welcome_window_tree() -> Tree {
    let mut model = UiModel::for_locale("en").preferences;
    model.welcome = Some(tessera_ui::preferences::Welcome {
        can_arrange: true,
        needs_permission: false,
        start_at_login: Some(true),
    });
    let root = tessera_ui::preferences::welcome::tree(&model).unwrap();
    assert_welcome(&root, &model);
    Tree::new(root).unwrap()
}

fn assert_welcome(root: &TreeNode, model: &PreferencesModel) {
    use tessera_ui::preferences::{PreferencesChange as C, WelcomePress as P, welcome};
    let state = model.welcome.unwrap();
    let answers = root.children.last().unwrap();
    let [_, login, footer] = answers.children.as_slice() else {
        panic!("the shortcut line and the login choice stand over the two buttons");
    };
    let later = welcome::later_button();
    let main = welcome::main_button();
    assert_eq!(footer.children.len(), 2);
    assert_eq!(footer.children[0].id, later);
    assert_eq!(footer.children[1].id, main);
    let expected = if state.can_arrange || state.needs_permission {
        &main
    } else {
        &later
    };
    assert_eq!(welcome::initial_focus(answers), expected);
    assert_eq!(
        welcome::event(state, &later, Edit::Press),
        Some(welcome::Action::Change(C::PressWelcome(P::NotNow)))
    );
    let action = if state.needs_permission {
        Some(welcome::Action::AskPermission)
    } else if state.can_arrange {
        Some(welcome::Action::Change(C::PressWelcome(P::Arrange)))
    } else {
        None
    };
    assert_eq!(welcome::event(state, &main, Edit::Press), action);
    assert_eq!(login.id, welcome::login());
    assert_eq!(
        welcome::event(state, &login.id, Edit::Toggle(false)),
        state
            .start_at_login
            .map(|_| welcome::Action::Change(C::SetWelcomeStartAtLogin(false)))
    );
}
