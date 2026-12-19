// SPDX-License-Identifier: GPL-3.0-or-later
//! A text field reports an edit only when its text changes: GTK also says a field changed when
//! the field only lets its input method go as it leaves the screen.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::settle;
use gtk4::prelude::*;
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::id::{NodeId, Surface};

/// Closing a window that holds a text field (as the rule editor goes with the Preferences
/// window) sends no edit: the text is the one the field held, and an edit reported from inside
/// the teardown rebuilt the page and showed the destroyed editor again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_text_field_that_leaves_the_screen_with_its_text_reports_no_edit() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = super::application();
        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .child("page");
        let field = page.child("field");
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group).with_child(
                TreeNode::new(field.clone(), NodeKind::TextField)
                    .with_state(NodeState::Text("Calc".to_owned())),
            ),
        )
        .expect("the ids are unique and nested");
        let events = Rc::new(RefCell::new(Vec::<UiEvent>::new()));
        let mut realizer = super::realizer_with(&app, {
            let events = Rc::clone(&events);
            Rc::new(move |event| events.borrow_mut().push(event))
        });
        super::realize(&mut realizer, &tree, "en");
        let root = realizer.factory().native(&page).expect("the page peer");
        let entry = super::descendants(&root)
            .into_iter()
            .find_map(|widget| widget.downcast::<gtk4::Entry>().ok())
            .expect("the field holds an entry");
        let window = gtk4::Window::new();
        window.set_child(Some(&root));
        window.present();
        settle();
        entry.set_text("Mousepad");
        settle();
        events.borrow_mut().clear();

        window.destroy();
        settle();

        assert_eq!(
            *events.borrow(),
            [],
            "a field whose text did not change reports no edit"
        );
    });
}
