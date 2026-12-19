// SPDX-License-Identifier: GPL-3.0-or-later
//! A control is described by its note once the page root is in a window, not before: GTK may
//! only point a relation at a widget that has a root.
//!
//! Run with: the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window`.

use std::rc::Rc;

use crate::support;
use crate::support::accessible::accessible_relation_targets;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_gtk_toolkit::preferences::LookFactory;
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_control_is_described_by_its_note_once_the_page_is_mounted() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.describedAfterMount");
        let root = NodeId::root(Surface::Preferences).child("group");
        let help = root.child("help");
        let radio = root.child("radio");
        let tree = Tree::new(
            TreeNode::new(root.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(radio.clone(), NodeKind::Radio)
                        .with_text(TextRef::verbatim("Option"))
                        .with_described_by([help.clone()]),
                )
                .with_child(
                    TreeNode::new(help.clone(), NodeKind::Note)
                        .with_text(TextRef::verbatim("Help")),
                ),
        )
        .expect("a tree");
        let mut realizer = Realizer::new(
            GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}))
                .with_table(GnomeHig),
        );
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the page realizes");
        let control = LookFactory::control(realizer.factory(), &radio).expect("the radio");
        let note = realizer.factory().native(&help).expect("the note");
        let described = |control: &gtk4::Widget| {
            accessible_relation_targets(control, gtk4::AccessibleRelation::DescribedBy)
        };
        assert_eq!(
            described(&control),
            None,
            "nothing is described before the page has a window"
        );

        let window = gtk4::Window::new();
        window.set_child(realizer.factory().native(&root).as_ref());
        realizer.factory_mut().mounted();

        assert_eq!(
            described(&control),
            Some(vec![note.as_ptr() as usize]),
            "mounting the page points the radio at its note"
        );
        window.destroy();
    });
}
