// SPDX-License-Identifier: GPL-3.0-or-later
//! The help line under a radio stands past its round control, under the label of the radio.
//!
//! Run with: the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window`.

use std::rc::Rc;

use crate::support;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_help_of_a_radio_option_is_inset_to_its_label() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.radioHelpInset");
        let root = NodeId::root(Surface::Preferences).child("group");
        let help = root.child("help");
        let radio = TreeNode::new(root.child("radio"), NodeKind::Radio)
            .with_text(TextRef::verbatim("Option"))
            .with_described_by([help.clone()]);
        let note = TreeNode::new(help.clone(), NodeKind::Note).with_text(TextRef::verbatim("Help"));
        let group = TreeNode::new(root.clone(), NodeKind::Group)
            .with_child(radio)
            .with_child(note);
        let tree = Tree::new(group).expect("a tree");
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
            .expect("the option realizes");
        let widget = realizer.factory().native(&help).expect("the help line");
        let inset = i32::try_from(GnomeHig.metric(Measure::RadioTitleInset)).unwrap();
        assert_eq!(widget.margin_start(), inset);
    });
}
