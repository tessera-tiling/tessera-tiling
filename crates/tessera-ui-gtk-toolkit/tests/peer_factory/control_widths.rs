// SPDX-License-Identifier: GPL-3.0-or-later
//! The slider and the number box of a row stand at the widths of the core in both forms, however
//! much room the row has.

use gtk4::prelude::*;
use tessera_ui::toolkit::component::{NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: needs a private GTK display"]
fn a_slider_and_its_box_keep_the_widths_of_the_core_in_both_forms() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = super::application();
        let page = NodeId::root(Surface::Preferences).child("page");
        let row = page.child("row");
        let number = row.child("control");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Group).with_child(
                TreeNode::new(row, NodeKind::ListRow)
                    .with_text(TextRef::verbatim("Time on screen"))
                    .with_child(TreeNode::new(number.clone(), NodeKind::Number).with_state(
                        NodeState::Number(NumberState {
                            value: 1500,
                            low: 0,
                            high: 4000,
                            step: 100,
                            draft: None,
                        }),
                    )),
            ),
        )
        .expect("unique tree nodes");
        let mut realizer = super::realizer(&app);
        super::realize(&mut realizer, &tree, "en");
        let field = realizer
            .factory()
            .control_of(&number)
            .and_downcast::<gtk4::SpinButton>()
            .expect("the native number field");
        let pair = field.parent().expect("the slider and its box");
        let slider = pair
            .first_child()
            .and_downcast::<gtk4::Scale>()
            .expect("the slider comes first");
        let px = |name| i32::try_from(GnomeHig.metric(name)).expect("a small width");
        for (compact, name) in [
            (false, Measure::SliderPreferredWidth),
            (true, Measure::SliderNarrowWidth),
        ] {
            realizer.factory().set_compact(compact);
            let height = pair.measure(gtk4::Orientation::Vertical, 600).1;
            pair.size_allocate(&gtk4::Allocation::new(0, 0, 600, height), -1);
            assert_eq!(slider.width(), px(name), "compact {compact}: the slider");
            assert_eq!(
                field.measure(gtk4::Orientation::Horizontal, -1).1,
                px(Measure::NumberBoxWidth),
                "compact {compact}: the box"
            );
        }
    });
}
