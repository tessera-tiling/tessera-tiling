// SPDX-License-Identifier: GPL-3.0-or-later

use gtk4::prelude::*;
use tessera_ui::toolkit::component::{NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_linux_test_support::gtk::accessible::{
    accessible_property_text, accessible_relation_targets,
};

#[test]
#[ignore = "live session: needs a private GTK display"]
fn a_box_only_number_with_its_own_caption_keeps_its_accessible_name_on_update() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = super::application();
        let page = NodeId::root(Surface::Preferences).child("page");
        let row = page.child("rule");
        let number = row.child("threshold");
        let tree = |name: &str, value| {
            Tree::new(
                TreeNode::new(page.clone(), NodeKind::Group).with_child(
                    TreeNode::new(row.clone(), NodeKind::ListRow)
                        .with_text(TextRef::verbatim("Float small windows"))
                        .with_child(
                            TreeNode::new(number.clone(), NodeKind::Number)
                                .with_box_only(true)
                                .with_text(TextRef::verbatim(name.to_owned()))
                                .with_state(NodeState::Number(NumberState {
                                    value,
                                    low: 0,
                                    high: 4000,
                                    step: 1,
                                    draft: None,
                                })),
                        )
                        .with_child(
                            TreeNode::new(row.child("enabled"), NodeKind::Switch)
                                .with_text(TextRef::verbatim("Float small windows"))
                                .with_state(NodeState::Checked(true)),
                        ),
                ),
            )
            .expect("unique tree nodes")
        };
        let mut realizer = super::realizer(&app);
        super::realize(&mut realizer, &tree("Small-window threshold", 200), "en");
        let field = realizer
            .factory()
            .control_of(&number)
            .and_downcast::<gtk4::SpinButton>()
            .expect("the native number field");
        let assert_name = |expected| {
            assert_eq!(
                accessible_property_text(&field, gtk4::AccessibleProperty::Label).as_deref(),
                Some(expected),
            );
            assert!(
                accessible_relation_targets(&field, gtk4::AccessibleRelation::LabelledBy)
                    .is_none_or(|targets| targets.is_empty()),
                "the field has a single name source",
            );
        };
        assert_name("Small-window threshold");

        super::realize(&mut realizer, &tree("Minimum window size", 220), "en");
        assert_eq!(field.value_as_int(), 220);
        assert_name("Minimum window size");
    });
}
