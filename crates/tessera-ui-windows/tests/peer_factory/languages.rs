// SPDX-License-Identifier: GPL-3.0-or-later
//! No page cuts a text in any language Tessera ships, the About page with every fold open included.
//! A text that the session itself gives a swept page stays English there; the About page is worded
//! anew.

use std::rc::Rc;

use tessera_ui::Platform;
use tessera_ui::preferences::AboutState;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about;
use tessera_ui::toolkit::component::NodeState;
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui_test_support::conformance::{
    LayoutInvariant, layout_violations, sweep, swept_session,
};

use super::*;

/// The About page of `session` in the language `locale`, with every fold open.
fn about_with_open_folds(
    session: tessera_ui::preferences::PreferencesModel,
    locale: &str,
) -> TreeNode {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let mut state = AboutState::new(session.clone(), Rc::new(Localizer::with_locale(locale)));
    let page = about::page(&content, &state, &session);
    let folds = |page: &TreeNode| -> Vec<(NodeId, bool)> {
        Tree::new(page.clone())
            .expect("the About page is a tree")
            .nodes()
            .filter(|node| node.kind == NodeKind::Fold)
            .map(|node| (node.id.clone(), node.state == NodeState::Checked(true)))
            .collect()
    };
    for (fold, open) in folds(&page) {
        assert!(open || state.toggle_fold(&page.id, &fold), "{fold} opens");
    }
    let page = about::page(&content, &state, &session);
    let open = folds(&page);
    assert!(
        !open.is_empty() && open.iter().all(|(_, open)| *open),
        "{open:?}"
    );
    page
}

/// Puts `page` in the place of the node with its id.
fn replace(node: &mut TreeNode, page: &TreeNode) -> bool {
    if node.id == page.id {
        *node = page.clone();
        return true;
    }
    node.children.iter_mut().any(|child| replace(child, page))
}

#[test]
fn no_page_cuts_a_text_in_any_language() {
    let table = WinUiTranslation::default();
    let drawn = DrawnValues::for_design(tessera_ui::Design::Windows);
    let mut cut = Vec::new();
    for locale in tessera_i18n::shipped_locales() {
        WORDS.set(Localizer::with_locale(locale));
        // The scheme changes no text.
        for page in sweep::<WinUiProfile>(Platform::Windows)
            .filter(|page| page.scheme == ColorScheme::Light)
        {
            let mut trees = vec![page.tree.clone()];
            if page.section == SectionId::About {
                let (session, _) = swept_session(page.state, Platform::Windows);
                let mut root = page.tree.root().clone();
                assert!(
                    replace(&mut root, &about_with_open_folds(session, locale)),
                    "the window shows the About page"
                );
                trees.push(Tree::new(root).expect("the window keeps unique ids"));
            }
            for tree in trees {
                let realizer = realized(&tree, page.viewport, &drawn);
                let inventory = WinUiInventory {
                    records: &realizer.factory().records,
                    viewport: page.viewport,
                    drawn: &drawn,
                    measure: gdi_measure,
                };
                cut.extend(
                    layout_violations::<WinUiProfile>(&tree, &table, &inventory)
                        .into_iter()
                        .filter(|violation| violation.invariant == LayoutInvariant::Truncation)
                        .map(|violation| {
                            format!(
                                "{locale}, {:?} at {}: {}",
                                page.section, page.viewport.size.width, violation.message
                            )
                        }),
                );
            }
        }
    }
    assert!(cut.is_empty(), "texts are cut:\n{}", cut.join("\n"));
}
