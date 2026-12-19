// SPDX-License-Identifier: GPL-3.0-or-later
//! The slider of a number row adds nothing to its height: the box beside it sets the row.
//!
//! The widgets need a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test
//! peer_factory spacing_row::`.

use crate::test_env;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

fn height(widget: &gtk4::Widget) -> i32 {
    widget.measure(gtk4::Orientation::Vertical, -1).0
}

fn under(widget: &gtk4::Widget, found: &mut Vec<gtk4::Widget>) {
    found.push(widget.clone());
    let mut child = widget.first_child();
    while let Some(next) = child {
        under(&next, found);
        child = next.next_sibling();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_slider_of_a_number_row_is_no_taller_than_its_box() {
    if !test_env::require_profile(
        "the_slider_of_a_number_row_is_no_taller_than_its_box",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::new(
            Some("app.tesseratiling.test.spacing_row"),
            gtk4::gio::ApplicationFlags::NON_UNIQUE,
        );
        let page = NodeId::root(Surface::Preferences).child("page");
        let list = page.child("list");
        let row = list.keyed("row", "tiling.gap");
        let control = TreeNode::new(row.child("control"), NodeKind::Number)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
            .with_state(NodeState::Number(NumberState {
                value: 10,
                low: 2,
                high: 40,
                step: 2,
                draft: None,
            }));
        let line = TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE))
            .with_child(control);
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

        let root = realizer
            .factory()
            .native(&row.child("control"))
            .expect("the number node has its widget");
        let mut all = Vec::new();
        under(&root, &mut all);
        let knob = all
            .iter()
            .find(|w| w.is::<gtk4::Scale>())
            .expect("the row has a slider");
        let field = all
            .iter()
            .find(|w| w.is::<gtk4::SpinButton>())
            .expect("the row has a box");

        assert!(
            height(knob) <= height(field),
            "slider {} px taller than box {} px",
            height(knob),
            height(field)
        );
    });
}
