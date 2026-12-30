// SPDX-License-Identifier: GPL-3.0-or-later
//! The approved symbols the libadwaita peers draw, in every appearance: the plain GTK cases, over
//! the libadwaita factory.
use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::factory::ToolkitFactory;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_adwaita::peers::AdwFactory;

#[path = "../../../tessera-ui-gtk-toolkit/tests/peer_factory/appearance.rs"]
mod appearance;
#[path = "../../../tessera-ui-gtk-toolkit/tests/peer_factory/symbol_cases.rs"]
mod symbol_cases;

#[test]
#[ignore = "live session: requires a private GTK display"]
fn adwaita_symbol_nodes_draw_neutral_colour_and_size() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display");
        let look =
            tessera_ui_linux_test_support::adwaita::widget_suite_look().expect("libadwaita look");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.AdwSymbolRaster")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        symbol_cases::draw_every_symbol(|words, node| {
            let mut factory = AdwFactory::new(look.adw(), &app, Rc::clone(words), Rc::new(|_| {}))
                .expect("libadwaita factory");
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
                native.parent().unwrap_or(native)
            } else {
                native
            };
            (peer, root)
        });
    });
}
