// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout of the configuration failure band.

use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn configuration_actions_follow_the_boxed_file_line() {
    use tessera_ui::preferences::pages::notices::banner;
    use tessera_ui::toolkit::component::{Level, Look};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut band = banner(
            &NodeId::root(Surface::Preferences),
            "configuration",
            Level::Failure,
            [TextRef::verbatim("14 x: ]")],
            Some(TextRef::verbatim("Open")),
        );
        let code = &mut band.children[0].children[0];
        code.look = Look::Command;
        let line = code.id.clone();
        let open = band.id.child("action");
        let retry = band.id.child("retry");
        band.children.push(
            TreeNode::new(retry.clone(), NodeKind::Button).with_text(TextRef::verbatim("Retry")),
        );
        let tree = Tree::new(band).expect("configuration band");
        let app = application();
        let mut peers = realizer(&app);
        realize(&mut peers, &tree, "en");
        let native = |id: &NodeId| peers.factory().native(id).expect("a peer");
        let code = native(&line);
        let open = native(&open);
        let retry = native(&retry);
        let footer = open.parent().expect("actions");
        assert_eq!(
            footer.prev_sibling(),
            code.parent().and_then(|text| text.parent())
        );
        assert_eq!(open.next_sibling(), Some(retry.clone()));
        assert!(open.has_css_class("suggested-action"));
        assert!(!retry.has_css_class("suggested-action"));
        assert!(code.has_css_class("tessera-pill-command"));
    });
}
