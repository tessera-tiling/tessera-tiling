// SPDX-License-Identifier: GPL-3.0-or-later
//! The button of a row whose text takes several lines: GTK asks its label for the width that
//! fits the height of the row, and the label must not answer with a wrapped one.

use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_button_beside_a_tall_text_keeps_its_label_on_one_line() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let button = NodeId::root(Surface::Preferences).child("button");
        let tree = Tree::new(
            TreeNode::new(button.clone(), NodeKind::Button).with_text(TextRef::verbatim("Use now")),
        )
        .expect("the id is unique");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let widget = realizer.factory().native(&button).expect("the button");
        let natural = |height| widget.measure(gtk4::Orientation::Horizontal, height).1;
        let (least, one_line, _, _) = widget.measure(gtk4::Orientation::Horizontal, -1);

        assert!(least < one_line, "a long label may still wrap");
        assert_eq!(
            natural(200),
            one_line,
            "the height of the row wraps nothing"
        );
    });
}
