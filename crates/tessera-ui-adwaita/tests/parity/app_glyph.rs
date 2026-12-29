// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Application icons use the neutral symbol when no native icon is available.
//!
//! The widgets need a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita --test
//! app_glyph`.

use crate::support;

use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_ui::toolkit::app_glyph::AppGlyph;
use tessera_ui::toolkit::component::{NodeKind, Symbol, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_adwaita::peers::AdwFactory;

const ALL: [(AppGlyph, &str); 7] = [
    (AppGlyph::Browser, "browser"),
    (AppGlyph::Terminal, "terminal"),
    (AppGlyph::Editor, "editor"),
    (AppGlyph::Calculator, "calculator"),
    (AppGlyph::Folder, "folder"),
    (AppGlyph::Music, "music"),
    (AppGlyph::Window, "window"),
];

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_application_fallback_uses_a_neutral_symbol() {
    let test = "every_application_fallback_uses_a_neutral_symbol";
    if !support::test_env::require_profile(test, &["x11-bare", "x11", "all"]) {
        return;
    }
    let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() else {
        support::test_env::unrun(test, "libadwaita", "libadwaita look is unavailable");
        return;
    };
    crate::support::synced(move || {
        gtk4::init().expect("GTK display is available");
        tessera_ui_gtk_toolkit::platform::ensure_icon_resources();
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.AppGlyphTest")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let window = NodeId::root(Surface::Preferences).child("window");
        let ids: Vec<_> = ALL.iter().map(|(_, name)| window.child(name)).collect();
        let root = TreeNode::new(window.clone(), NodeKind::Window).with_children(
            ALL.iter()
                .zip(&ids)
                .map(|((glyph, _), id)| {
                    TreeNode::new(id.clone(), NodeKind::Diagram)
                        .with_text(TextRef::verbatim("no.such.app"))
                        .with_symbol(Symbol::Application(*glyph))
                        .with_decorative(true)
                })
                .chain(std::iter::once(
                    TreeNode::new(window.child("native"), NodeKind::Diagram)
                        .with_text(TextRef::verbatim("tessera-app-browser-symbolic"))
                        .with_symbol(Symbol::Application(AppGlyph::Browser))
                        .with_decorative(true),
                ))
                .collect::<Vec<_>>(),
        );
        let tree = Tree::new(root).expect("the ids are unique and nested");
        let factory = AdwFactory::new(
            look.adw(),
            &app,
            Rc::new(crate::support::en_localizer()),
            Rc::new(|_| {}),
        )
        .expect("libadwaita initializes");
        let mut realizer = Realizer::new(factory);
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &crate::support::en_localizer(),
                Placement::Containers,
            )
            .expect("the tree realizes");
        for ((glyph, _), id) in ALL.iter().zip(&ids) {
            let tile = realizer.factory().native(id).expect("the tile");
            let symbol = tile
                .last_child()
                .and_downcast::<gtk4::DrawingArea>()
                .expect("the fallback is a neutral symbol");
            assert!(
                symbol.content_width() > 0 && symbol.content_height() > 0,
                "{glyph:?}"
            );
        }
        let native = realizer
            .factory()
            .native(&window.child("native"))
            .expect("native tile");
        let image = native
            .last_child()
            .and_downcast::<gtk4::Image>()
            .expect("application icon");
        assert_eq!(
            image.icon_name().as_deref(),
            Some("tessera-app-browser-symbolic")
        );
    });
}
