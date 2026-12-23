// SPDX-License-Identifier: GPL-3.0-or-later
//! The welcome window: the trees every provider draws of it.

use tessera_i18n::Localizer;

use super::{SWEPT_SCHEMES, viewport};
use crate::Platform;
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
    Tree::new(tessera_ui::preferences::welcome::tree(&model).unwrap()).unwrap()
}
