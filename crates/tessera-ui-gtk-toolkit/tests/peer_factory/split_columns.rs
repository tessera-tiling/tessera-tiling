// SPDX-License-Identifier: GPL-3.0-or-later
//! Two `Fill` columns share the width equally (`1fr 1fr`), whatever their content asks.

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis, LayoutSpec, SizeRule};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

use crate::support;

fn column(id: &NodeId, key: &'static str, text: tessera_i18n::Message) -> TreeNode {
    let id = id.child(key);
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(TreeNode::new(id.child("text"), NodeKind::Info).with_text(TextRef::new(text)))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_fill_columns_of_unequal_minimum_share_the_width_equally() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.peerFactory.splitColumns");
        let window = NodeId::root(Surface::Preferences).child("window");
        let split = window.child("split");
        let tree = Tree::new(
            TreeNode::new(window, NodeKind::Window)
                .with_text(TextRef::new(tessera_i18n::ids::UI_PREFERENCES_TITLE))
                .with_child(
                    TreeNode::new(split.clone(), NodeKind::Group)
                        .with_layout(LayoutSpec {
                            axis: Axis::Horizontal,
                            align: Align::Stretch,
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_child(column(
                            &split,
                            "a",
                            tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_BODY,
                        ))
                        .with_child(column(&split, "b", tessera_i18n::ids::UI_AREAS_SEARCH)),
                ),
        )
        .expect("ids are unique and nested");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            std::rc::Rc::new(Localizer::with_locale("en")),
            std::rc::Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the tree realizes");
        let native = |key: &'static str| {
            realizer
                .factory()
                .native(&split.child(key))
                .expect("a peer")
        };
        let (wide, narrow) = (native("a"), native("b"));
        let toplevel = wide
            .root()
            .and_downcast::<gtk4::Window>()
            .expect("a window");
        toplevel.set_default_size(700, 300);
        toplevel.present();
        support::settle_layout();
        let min = |w: &gtk4::Widget| w.measure(gtk4::Orientation::Horizontal, -1).0;
        assert!(min(&wide) > min(&narrow), "the columns differ in minimum");
        assert!(
            (wide.width() - narrow.width()).abs() <= 1,
            "the columns are equal: {} and {}",
            wide.width(),
            narrow.width()
        );
    });
}
