// SPDX-License-Identifier: GPL-3.0-or-later
//! A child that spans the compact line (`span_compact: Full`) takes a line of its own in the
//! controls of a row that wraps, as the core declares; the wide form keeps one line.
//!
//! The widgets need a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test
//! peer_factory peer_span_compact::`.

use crate::test_env;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, Compact, LayoutSpec, Span};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_child_that_spans_the_compact_line_takes_a_line_of_its_own() {
    if !test_env::require_profile(
        "a_child_that_spans_the_compact_line_takes_a_line_of_its_own",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::new(
            Some("app.tesseratiling.test.peer_span_compact"),
            gtk4::gio::ApplicationFlags::NON_UNIQUE,
        );
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let row = list.keyed("row", "command");
        let controls = row.child("controls");
        let button = |key: &'static str| {
            TreeNode::new(controls.child(key), NodeKind::Button)
                .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_MORE))
        };
        let full = button("more").with_layout(LayoutSpec {
            span_compact: Span::Full,
            ..LayoutSpec::of(NodeKind::Button)
        });
        let group = TreeNode::new(controls.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                compact: Compact::Wrap,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(button("first"))
            .with_child(button("second"))
            .with_child(full);
        let line = TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_MORE))
            .with_child(group);
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Page)
                .with_child(TreeNode::new(list, NodeKind::List).with_child(line)),
        )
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
        let group = realizer
            .factory()
            .native(&controls)
            .expect("the group has its widget");
        // Wide enough for the three buttons on one line.
        let height = |compact: bool| {
            realizer.factory().set_compact(compact);
            group.measure(gtk4::Orientation::Vertical, 2000).0
        };
        let (wide, narrow) = (height(false), height(true));
        assert!(
            narrow > wide,
            "compact {narrow} px is not taller than wide {wide} px: the last child has no line of its own"
        );
    });
}
