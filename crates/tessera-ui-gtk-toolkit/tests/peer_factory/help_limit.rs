// SPDX-License-Identifier: GPL-3.0-or-later
//! The help of a row wraps after its limit of characters, however wide the row is.

use tessera_ui::preferences::pages::rows::{form_row, row_help};

use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_long_help_wraps_at_its_limit_in_a_wide_row() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let row = NodeId::root(Surface::Preferences).child("row");
        let help = row.child("copy").child("help");
        let laid_out = |text: String| {
            let title = TreeNode::new(row.child("copy").child("title"), NodeKind::Info)
                .with_text(TextRef::verbatim("Title"));
            let copy = [title, row_help(help.clone(), TextRef::verbatim(text))];
            let switch = TreeNode::new(row.child("switch"), NodeKind::Switch);
            let tree =
                Tree::new(form_row(row.clone(), copy, [switch])).expect("the ids are unique");
            let mut realizer = realizer(&app);
            realize(&mut realizer, &tree, "en");
            let widget = realizer.factory().native(&row).expect("the row");
            let height = widget.measure(gtk4::Orientation::Vertical, 1200).1;
            widget.allocate(1200, height, -1, None);
            let label = realizer.factory().native(&help).expect("the help");
            let limit = label.measure(gtk4::Orientation::Horizontal, -1).1;
            (height, label.width(), limit)
        };

        let (one_line, ..) = laid_out("word".to_owned());
        let (height, width, limit) = laid_out("word ".repeat(20).trim_end().to_owned());
        assert!(
            width <= limit,
            "the help is {width} wide, its limit is {limit}"
        );
        assert!(height > one_line, "the row grows with the second line");
    });
}
