// SPDX-License-Identifier: GPL-3.0-or-later
//! Decorative glyphs and text stay out of the accessibility tree.

use super::*;

#[test]
#[ignore = "live session: requires a display"]
fn icon_tile_centres_an_ignored_glyph() {
    gtk4::test_synced(|| {
        use tessera_ui::toolkit::component::{Look, Symbol};
        use tessera_ui::toolkit::id::Surface;
        gtk4::init().expect("GTK");
        let app = test_app();
        let factory = GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}));
        let mut realizer = Realizer::new(factory);
        let page = NodeId::root(Surface::Preferences);
        let id = page.child("tile");
        let tree = Tree::new(
            TreeNode::new(page, NodeKind::Page).with_child(
                TreeNode::new(id.clone(), NodeKind::Diagram)
                    .with_look(Look::IconTile)
                    .with_symbol(Symbol::Edit)
                    .with_decorative(true),
            ),
        )
        .expect("tree");
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(tessera_ui::Design::Xfce),
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("realize");
        let tile = realizer.factory().native(&id).expect("tile");
        assert!(tile.has_css_class("tessera-icon-tile"));
        assert_eq!((tile.width_request(), tile.height_request()), (32, 32));
        let icon = tile.last_child().expect("glyph");
        assert_eq!(icon.halign(), gtk4::Align::Center);
        assert_eq!(icon.accessible_role(), gtk4::AccessibleRole::Presentation);
    });
}

/// A text that only pictures what stands beside it (the order number of a profile, the arrow of
/// the swap offer) is not read.
#[test]
#[ignore = "live session: requires a display"]
fn a_decorative_text_is_not_read() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK");
        let page = NodeId::root(TreeSurface::Preferences);
        let text = |name: &'static str, decorative: bool| {
            TreeNode::new(page.child(name), NodeKind::Info)
                .with_text(TextRef::verbatim(name))
                .with_decorative(decorative)
        };
        let tree = Tree::of(
            TreeNode::new(page.clone(), NodeKind::Page)
                .with_children([text("7", true), text("docked", false)])
                .with_children(
                    [("arrow", true), ("detail", false)].map(|(name, decorative)| {
                        text(name, decorative)
                            .with_drawn_text(tessera_ui::toolkit::names::DrawnText::HudDetail)
                    }),
                ),
        );
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut realizer = Realizer::new(GtkFactory::new(
            &test_app(),
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        for (name, role) in [
            ("7", gtk4::AccessibleRole::Presentation),
            ("docked", gtk4::AccessibleRole::Label),
            ("arrow", gtk4::AccessibleRole::Presentation),
            ("detail", gtk4::AccessibleRole::Label),
        ] {
            let label = realizer.factory().native(&page.child(name)).expect(name);
            assert_eq!(label.accessible_role(), role, "{name}");
        }
    });
}
