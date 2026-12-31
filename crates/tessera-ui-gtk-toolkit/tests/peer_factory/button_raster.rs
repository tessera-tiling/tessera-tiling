// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::factory::ToolkitFactory;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_linux_test_support::gtk::symbol_cases::draw_every_symbol;

#[test]
#[ignore = "live session: requires a private GTK display"]
fn symbol_nodes_draw_neutral_colour_and_size() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.ButtonRaster")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        draw_every_symbol(|words, node| {
            let mut factory = GtkFactory::new(&app, Rc::clone(words), Rc::new(|_| {}));
            let peer: Box<dyn Peer> = match node.kind {
                NodeKind::Button => Box::new(factory.button(node)),
                NodeKind::Banner => Box::new(factory.banner(node)),
                NodeKind::Card => Box::new(factory.card(node)),
                NodeKind::Diagram => Box::new(factory.diagram(node)),
                NodeKind::Link => Box::new(factory.link(node)),
                NodeKind::Note => Box::new(factory.note(node)),
                NodeKind::NavItem => Box::new(factory.nav_item(node)),
                _ => unreachable!(),
            };
            let native = factory.native(&node.id).expect("symbol node");
            let root = if node.kind == NodeKind::Note {
                native.parent().expect("note row")
            } else {
                native
            };
            (peer, root)
        });
    });
}
