// SPDX-License-Identifier: GPL-3.0-or-later
//! The title line of the rule tester is as tall as the core declares, whatever the body line is.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::rules;
use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
use tessera_ui_test_support::test_support::FlatTable;

/// No spacing and no measure: the tester line is its text line and what the core declares.
fn table() -> FlatTable {
    FlatTable::new(0, 32, 19, 0)
}

#[test]
fn the_title_line_of_the_tester_takes_the_height_the_core_declares() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let state = RulesState::new(
        model.clone(),
        localizer,
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let page = rules::page(&content, &state, &model, None, None);
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_child(TreeNode::new(content.clone(), NodeKind::Page).with_child(page)),
    )
    .expect("the page ids are unique and nested");
    let label = rules::page_id(&content).child("test").child("label");
    let title_line = DrawnValues::DEFAULT
        .look_box(tessera_ui::toolkit::component::Look::TesterTitle)
        .and_then(|look_box| look_box.min_height)
        .expect("the core declares a tester title height");
    let frames = solve(
        &tree,
        &table(),
        Viewport {
            size: Size {
                width: 900,
                height: 900,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, width| Size { width, height: 0 },
    );
    let frame = frames
        .iter()
        .find(|frame| frame.id == label)
        .expect("the tester has a title line");
    assert_eq!(frame.rect.height, title_line);
}
