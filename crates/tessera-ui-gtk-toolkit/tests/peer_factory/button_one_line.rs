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
        let root = NodeId::root(Surface::Preferences);
        let widths = |name: &'static str, text: &str| {
            let button = root.child(name);
            let tree = Tree::new(
                TreeNode::new(button.clone(), NodeKind::Button).with_text(TextRef::verbatim(text)),
            )
            .expect("the id is unique");
            let mut realizer = realizer(&app);
            realize(&mut realizer, &tree, "en");
            let widget = realizer.factory().native(&button).expect("the button");
            let (least, one_line, _, _) = widget.measure(gtk4::Orientation::Horizontal, -1);
            let in_a_tall_row = widget.measure(gtk4::Orientation::Horizontal, 200).1;
            (least, one_line, in_a_tall_row)
        };

        let (least, one_line, tall) = widths("short", "Use now");
        assert_eq!(
            (least, tall),
            (one_line, one_line),
            "a short label never wraps"
        );
        let (least, one_line, tall) = widths("long", "Open the folder of the custom layouts");
        assert!(least < one_line, "a long label may still wrap");
        assert_eq!(tall, one_line, "the height of the row wraps nothing");
    });
}
