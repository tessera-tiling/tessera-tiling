// SPDX-License-Identifier: GPL-3.0-or-later
//! A diagram with no grid draws the glyph its symbol names: a section is the icon of its
//! sidebar row, any other symbol the icon a button draws for it. A decorative glyph is no picture
//! to a screen reader.
//!
//! The widgets need a display: the `x11` live session runs `cargo test -p
//! tessera-ui-gtk-toolkit --test peer_factory symbol_glyph::`.

use crate::test_env;

use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::component::{NodeKind, Symbol, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

fn icon_names(widget: &gtk4::Widget, found: &mut Vec<String>) {
    if let Some(name) = widget
        .downcast_ref::<gtk4::Image>()
        .and_then(gtk4::Image::icon_name)
    {
        found.push(name.to_string());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        icon_names(&next, found);
        child = next.next_sibling();
    }
}

fn drawing_role(widget: &gtk4::Widget) -> Option<gtk4::AccessibleRole> {
    if widget.is::<gtk4::DrawingArea>() {
        return Some(widget.accessible_role());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Some(role) = drawing_role(&next) {
            return Some(role);
        }
        child = next.next_sibling();
    }
    None
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_symbol_diagram_draws_the_glyph_of_its_symbol() {
    if !test_env::require_profile(
        "a_symbol_diagram_draws_the_glyph_of_its_symbol",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        tessera_ui_gtk_toolkit::platform::ensure_icon_resources();
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.SymbolGlyphTest")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let window = NodeId::root(Surface::Preferences).child("window");
        let cases = [
            (
                Symbol::Edit,
                "edit",
                "document-edit-symbolic",
                gtk4::AccessibleRole::Presentation,
            ),
            (
                Symbol::Section(SectionId::Layouts),
                "layouts",
                SectionId::Layouts.icon_name(),
                gtk4::AccessibleRole::Img,
            ),
        ];
        let root = TreeNode::new(window.clone(), NodeKind::Window).with_children(
            cases
                .iter()
                .map(|(symbol, name, _, role)| {
                    TreeNode::new(window.child(name), NodeKind::Diagram)
                        .with_symbol(*symbol)
                        .with_decorative(*role == gtk4::AccessibleRole::Presentation)
                })
                .collect::<Vec<_>>(),
        );
        let tree = Tree::new(root).expect("the ids are unique and nested");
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
        for (symbol, name, icon, role) in cases {
            let diagram = realizer
                .factory()
                .native(&window.child(name))
                .expect("the diagram");
            let mut found = Vec::new();
            icon_names(&diagram, &mut found);
            assert_eq!(found, vec![icon.to_owned()], "{symbol:?}");
            assert_eq!(drawing_role(&diagram), Some(role), "{symbol:?}");
        }
    });
}
