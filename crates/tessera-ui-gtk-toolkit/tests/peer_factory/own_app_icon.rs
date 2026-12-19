// SPDX-License-Identifier: GPL-3.0-or-later
//! The About mark (`Symbol::OwnApplication`) draws the real Tessera icon of the icon theme, never
//! a drawn stand-in.
//!
//! The widgets need a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test
//! peer_factory own_app_icon::`.

use crate::test_env;

use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::WINDOW_ICON_NAME;
use tessera_ui::toolkit::component::{NodeKind, Symbol, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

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
fn the_about_mark_resolves_to_the_real_tessera_icon() {
    if !test_env::require_profile(
        "the_about_mark_resolves_to_the_real_tessera_icon",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        tessera_ui_gtk_toolkit::platform::ensure_icon_resources();
        let theme = gtk4::IconTheme::for_display(&gtk4::gdk::Display::default().expect("display"));
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.OwnAppIconTest")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let window = NodeId::root(Surface::Preferences).child("window");
        let mark = window.child("mark");
        let root = TreeNode::new(window.clone(), NodeKind::Window).with_children(vec![
            TreeNode::new(mark.clone(), NodeKind::Diagram)
                .with_text(TextRef::verbatim("Tessera"))
                .with_symbol(Symbol::OwnApplication),
        ]);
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
        let mut found = Vec::new();
        images(
            &realizer.factory().native(&mark).expect("the mark"),
            &mut found,
        );
        let icon = found
            .iter()
            .find(|image| image.has_css_class("tessera-about-mark"))
            .expect("the mark holds an icon");
        assert!(
            theme.has_icon(WINDOW_ICON_NAME),
            "the theme lacks the Tessera icon"
        );
        assert_eq!(
            icon.icon_name().as_deref(),
            Some(WINDOW_ICON_NAME),
            "the mark is not the real Tessera icon"
        );
    });
}
