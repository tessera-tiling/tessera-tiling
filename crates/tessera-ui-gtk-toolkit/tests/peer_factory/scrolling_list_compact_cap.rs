// SPDX-License-Identifier: GPL-3.0-or-later
//! A scrolling list takes the height of its rows in the compact form, up to the cap the core
//! declares (`LayoutSpec::compact_max_height`); wide, it keeps no height of its own.
//!
//! The widgets need a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test
//! peer_factory scrolling_list_compact_cap::`.

use crate::test_env;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::LayoutSpec;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

const CAP: u32 = 320;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_scrolling_list_is_as_tall_as_its_rows_up_to_the_compact_cap() {
    if !test_env::require_profile(
        "a_scrolling_list_is_as_tall_as_its_rows_up_to_the_compact_cap",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::new(
            Some("app.tesseratiling.test.scrolling_list_compact_cap"),
            gtk4::gio::ApplicationFlags::NON_UNIQUE,
        );
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let mut node = TreeNode::new(list.clone(), NodeKind::List).with_layout(LayoutSpec {
            scrolls: true,
            compact_max_height: Some(CAP),
            ..LayoutSpec::of(NodeKind::List)
        });
        for index in 0..40 {
            node = node.with_child(
                TreeNode::new(list.keyed("row", index.to_string()), NodeKind::ListRow)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_MORE)),
            );
        }
        let tree = Tree::new(TreeNode::new(page, NodeKind::Page).with_child(node))
            .expect("the ids are unique");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the tree realizes");
        let widget = realizer
            .factory()
            .native(&list)
            .and_then(|rows| rows.ancestor(gtk4::ScrolledWindow::static_type()))
            .expect("the list sits in a scrolled window");
        let height = |compact: bool| {
            realizer.factory().set_compact(compact);
            widget.measure(gtk4::Orientation::Vertical, 400).1
        };
        let (wide, compact) = (height(false), height(true));
        assert_eq!(
            compact, CAP as i32,
            "compact list is {compact} px, not the {CAP} px cap (wide {wide} px)"
        );
    });
}
