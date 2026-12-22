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
