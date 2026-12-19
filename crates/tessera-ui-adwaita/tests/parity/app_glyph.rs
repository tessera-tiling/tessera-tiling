// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Every application glyph the core names draws as an icon of the freedesktop theme: the look's
//! one table names an icon the theme has, and an application the theme does not know is drawn
//! with the icon of its glyph.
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

fn images(widget: &gtk4::Widget, found: &mut Vec<gtk4::Image>) {
    if let Some(image) = widget.downcast_ref::<gtk4::Image>() {
        found.push(image.clone());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        images(&next, found);
        child = next.next_sibling();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_glyph_names_an_icon_the_theme_has_and_the_tile_draws_it() {
    let test = "every_glyph_names_an_icon_the_theme_has_and_the_tile_draws_it";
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
        let theme = gtk4::IconTheme::for_display(&gtk4::gdk::Display::default().expect("display"));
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
            let name = tessera_ui_gtk_toolkit::peers::GtkFactory::symbolic_app_glyph(*glyph);
            let mut found = Vec::new();
            images(
                &realizer.factory().native(id).expect("the tile"),
                &mut found,
            );
            let tile = found
                .iter()
                .find(|image| image.has_css_class("tessera-area-icon"))
                .expect("the tile holds the icon");
            let drawn = tile.icon_name().map(|n| n.to_string());
            assert!(theme.has_icon(name), "{glyph:?}: the theme lacks {name}");
            assert_eq!(drawn.as_deref(), Some(name), "{glyph:?}");
        }
    });
}
