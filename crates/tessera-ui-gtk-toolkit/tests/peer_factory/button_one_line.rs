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

/// A command that may wrap gives way to the button beside it; a tag never wraps.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn only_a_command_that_may_wrap_takes_several_lines() {
    use tessera_ui::toolkit::component::{Look, TagTone};
    use tessera_ui::toolkit::layout::LayoutSpec;
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let wraps = |look, wrap| {
            let id = NodeId::root(Surface::Preferences).child("words");
            let tree = Tree::new(
                TreeNode::new(id.clone(), NodeKind::Info)
                    .with_look(look)
                    .with_text(TextRef::verbatim("tessera layout new my-layout"))
                    .with_layout(LayoutSpec {
                        wrap,
                        ..LayoutSpec::of(NodeKind::Info)
                    }),
            )
            .expect("the id is unique");
            let mut realizer = realizer(&app);
            realize(&mut realizer, &tree, "en");
            let widget = realizer.factory().native(&id).expect("the words");
            widget.downcast::<gtk4::Label>().expect("a label").wraps()
        };
        assert!(wraps(Look::Command, true));
        assert!(!wraps(Look::Command, false));
        assert!(!wraps(Look::Tag(TagTone::Muted), true));
    });
}
