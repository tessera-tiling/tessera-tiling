// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn new_version_card_precedes_identity() {
    let mut model = support::model();
    let before = page(&support::content(), &support::about(&model), &model);
    model.general.updates.available = Some("9.0.0".into());
    let tree = page(&support::content(), &support::about(&model), &model);
    let pos = tree
        .children
        .iter()
        .position(|n| n.id.key("banner") == Some("new-version"))
        .unwrap();
    let lines = &tree.children[pos].children[0].children;
    assert_eq!(
        lines[0].layout.weight,
        tessera_ui::toolkit::layout::Weight::Semibold
    );
    assert_eq!(
        lines[1].layout.weight,
        tessera_ui::toolkit::layout::Weight::Regular
    );
    assert_eq!(tree.children.len(), before.children.len() + 1);
    assert_eq!(tree.children[pos + 1].id, before.children[pos].id);
    assert_eq!(
        tree.children[pos + 1].layout.lead,
        Some(tessera_ui::toolkit::names::Spacing::Banner)
    );
    assert_eq!(
        model.general.updates.url().unwrap(),
        "https://github.com/tessera-tiling/tessera-tiling/releases/tag/9.0.0"
    );
    model.general.updates.available = Some("../../evil".into());
    assert!(model.general.updates.url().is_none());
}

#[test]
fn new_version_notes_press_opens_the_release_beside_session_warnings() {
    use tessera_ui::preferences::pages::about_state::AboutPageState;
    use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};

    let mut model = troubled();
    model.general.updates.available = Some("9.0.0".into());
    let expected = model.general.updates.url().unwrap();
    let mut state = AboutPageState::new(window(), Rc::new(move || model.clone()), english());
    let button = state
        .tree()
        .nodes()
        .find(|node| node.id.key("banner") == Some("new-version") && node.kind == NodeKind::Button)
        .expect("release notes button")
        .id
        .clone();
    let effects = state.handle_event(&button, Edit::Press).unwrap();
    assert!(matches!(
        effects.as_slice(),
        [PageEffect::Open(tessera_ui::OpenTarget::Url(url))] if url == &expected
    ));
}
