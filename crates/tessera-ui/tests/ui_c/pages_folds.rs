// SPDX-License-Identifier: GPL-3.0-or-later
//! The folds of the pages are the core's: closed by default, flipped by a press on the header,
//! opened by a search that names a row inside, and kept across the rebuild of the page.

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::about::page;
use tessera_ui::preferences::pages::shortcuts;
use tessera_ui::preferences::{AboutState, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
}

fn about_page(state: &AboutState, model: &PreferencesModel) -> TreeNode {
    page(&content(), state, model)
}

fn folds_of(root: &TreeNode) -> Vec<&TreeNode> {
    fn walk<'a>(node: &'a TreeNode, found: &mut Vec<&'a TreeNode>) {
        if node.kind == NodeKind::Fold {
            found.push(node);
        }
        node.children.iter().for_each(|child| walk(child, found));
    }
    let mut found = Vec::new();
    walk(root, &mut found);
    found
}

#[test]
fn every_fold_of_the_about_page_starts_closed_and_a_press_flips_it() {
    let english = Localizer::with_locale("en");
    let model = PreferencesModel::new(&english);
    let mut state = AboutState::new(model.clone(), english.into());
    let root = about_page(&state, &model);
    let folds = folds_of(&root);
    assert_eq!(folds.len(), 4);
    assert!(
        folds
            .iter()
            .all(|fold| fold.state == NodeState::Checked(false))
    );
    assert!(
        folds
            .iter()
            .all(|fold| fold.summary.is_some() || fold.text.is_some())
    );

    let first = folds[0].id.clone();
    assert!(state.toggle_fold(&root.id, &first));
    let root = about_page(&state, &model);
    let opened = folds_of(&root);
    assert_eq!(opened[0].state, NodeState::Checked(true));
    assert!(
        opened[1..]
            .iter()
            .all(|fold| fold.state == NodeState::Checked(false))
    );

    assert!(state.toggle_fold(&root.id, &first));
    assert_eq!(
        folds_of(&about_page(&state, &model))[0].state,
        NodeState::Checked(false)
    );
    assert!(
        !state.toggle_fold(&root.id, &root.id),
        "the page is no fold"
    );
}

#[test]
fn a_search_that_names_a_row_inside_a_closed_fold_opens_that_fold_only() {
    let english = Localizer::with_locale("en");
    let model = PreferencesModel::new(&english);
    let mut state = AboutState::new(model.clone(), english.into());
    let root = about_page(&state, &model);
    let mut tree = Tree::new(root.clone()).expect("the page ids are unique and nested");

    let (fold, anchor) = folds_of(&root)
        .into_iter()
        .find_map(|fold| {
            Tree::new(fold.clone())
                .ok()?
                .nodes()
                .skip(1)
                .find_map(|node| node.anchor.clone())
                .map(|anchor| (fold.id.clone(), anchor))
        })
        .expect("a fold of the page holds an anchored row");

    assert!(state.reveal(&mut tree, &anchor, |state| {
        Tree::new(about_page(state, &model)).ok()
    }));
    let after = about_page(&state, &model);
    assert_eq!(
        tree.get(&fold).map(|node| node.state.clone()),
        Some(NodeState::Checked(true))
    );
    assert_eq!(
        folds_of(&after)
            .iter()
            .filter(|fold| fold.state == NodeState::Checked(true))
            .count(),
        1
    );
    assert!(
        !state.reveal(&mut tree, &anchor, |_| None),
        "already open: nothing to open"
    );
    assert!(!state.reveal(&mut tree, "about.no-such-row", |_| None));
}

#[test]
fn the_folds_of_the_shortcuts_page_toggle_by_their_ids() {
    use std::rc::Rc;
    use tessera_ui::preferences::edit::Edit;

    let english = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&english);
    let mut state =
        shortcuts::ShortcutsPageState::new(content(), english, Box::new(move || model.clone()));
    let page = shortcuts::page_id(&content());
    let bases = page.child("bases");
    assert_eq!(
        state.tree().get(&bases).map(|node| &node.state),
        Some(&NodeState::Checked(false))
    );

    state.on_event(&bases, Edit::Press);
    assert_eq!(
        state.tree().get(&bases).map(|node| &node.state),
        Some(&NodeState::Checked(true))
    );

    state.on_event(&page.child("list"), Edit::Press);
    assert_eq!(
        state.tree().get(&bases).map(|node| &node.state),
        Some(&NodeState::Checked(true))
    );

    state.on_event(&bases, Edit::Press);
    assert_eq!(
        state.tree().get(&bases).map(|node| &node.state),
        Some(&NodeState::Checked(false))
    );
}

#[test]
fn a_closed_fold_realizes_its_header_and_not_its_body_until_it_opens() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_test_support::test_support::{Call, RecordingFactory};

    let english = Localizer::with_locale("en");
    let model = PreferencesModel::new(&english);
    let mut state = AboutState::new(model.clone(), Localizer::with_locale("en").into());
    let root = about_page(&state, &model);
    let fold = folds_of(&root)[0].id.clone();
    let made = |state: &AboutState| {
        let mut realizer = Realizer::new(RecordingFactory::default());
        let tree = Tree::new(about_page(state, &model)).expect("unique ids");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &english,
                Placement::Containers,
            )
            .expect("the page realizes");
        realizer
            .factory()
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Create { id, .. } => Some(id),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let body = |ids: &[NodeId]| ids.iter().filter(|id| id.is_under(&fold)).count();

    let closed = made(&state);
    assert!(closed.contains(&fold));
    assert_eq!(body(&closed), 1, "only the header: {closed:?}");
    state.toggle_fold(&root.id, &fold);
    assert!(body(&made(&state)) > 1);
}

#[test]
fn about_names_the_program_license_in_the_version_and_fold() {
    use tessera_i18n::ids;
    use tessera_ui::preferences::ProgramLicense;

    let english = Localizer::with_locale("en");
    for (notice, name, summary) in [
        (None, "GPL-3.0-or-later", ids::UI_ABOUT_LICENSE_SUMMARY),
        (
            Some(ProgramLicense {
                name: "Example",
                summary: ids::UI_ABOUT_FOLD_LOG_NOTE,
            }),
            "Example",
            ids::UI_ABOUT_FOLD_LOG_NOTE,
        ),
    ] {
        let mut model = PreferencesModel::new(&english);
        if let Some(notice) = notice {
            model.program_license = notice;
        }
        let state = AboutState::new(model.clone(), Localizer::with_locale("en").into());
        let tree = Tree::new(about_page(&state, &model)).unwrap();
        let version = tree.node_of_anchor("about.version").unwrap();
        let fold = tree.node_of_anchor("about.license").unwrap();
        assert!(
            version
                .text
                .as_ref()
                .unwrap()
                .resolve(&english)
                .contains(name)
        );
        assert!(
            fold.summary
                .as_ref()
                .unwrap()
                .resolve(&english)
                .contains(name)
        );
        let note = tree.get(&fold.id.child("body").child("text")).unwrap();
        assert_eq!(
            note.text.as_ref().unwrap().resolve(&english),
            english.text(summary)
        );
    }
}
