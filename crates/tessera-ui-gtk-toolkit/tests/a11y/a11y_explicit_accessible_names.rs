// SPDX-License-Identifier: GPL-3.0-or-later
//! Proves that controls carry explicit accessible names on the GTK 4.18 floor
//! (WCAG 4.1.2):
//!
//! - `icon_button` carries `Property::Label` matching its tooltip.
//! - `nav_button` carries `Property::Label` matching its section title.
//! - Search entry carries `Property::Label`.
//! - A preview node is an image named by its text, and presentational when it declares no
//!   layout.
//!
//! The widgets need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y a11y_explicit_accessible_names::`.

use crate::support;

use gtk4::prelude::*;
use std::rc::Rc;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::toolkit::component::{NodeKind, PreviewFrame, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_gtk_toolkit::preferences::NavigationShell;

fn en() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

/// The name is the catalog text of `ui-nav-search-label`, not merely present, in each locale.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_entry_is_named_with_the_catalog_text() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        for locale in ["en", "pt-BR"] {
            let localizer = Rc::new(Localizer::with_locale(locale));
            let expected = localizer.text("ui-nav-search-label");
            let index = build_search_index(&localizer);
            let shell =
                NavigationShell::build(localizer, index, SectionId::all()[0], |_| {}, |_| {});

            assert!(
                support::accessible_label_is(&shell.search, &expected),
                "{locale}: the search entry is named \"{expected}\" from construction"
            );
        }
    });
}

/// Each card of the layouts gallery is named with the layout it shows, in
/// each shipped language, so a reader hears which layout the card is.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gallery_cards_are_named_with_their_layout() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        for locale in ["en", "pt-BR"] {
            let open = support::OpenPreferences::open("gallery-card", locale);
            let page = open.page(tessera_ui::preferences::navigation::SectionId::Layouts);
            // The rows of the cycle gallery are `CycleRow` items under the Layouts page.
            let cards: Vec<gtk4::Widget> = support::widgets_under(&page)
                .into_iter()
                .filter(|widget| widget.has_css_class("tessera-cycle-row"))
                .collect();
            assert!(!cards.is_empty(), "{locale}: the gallery holds its cards");
            let localizer = Localizer::with_locale(locale);
            for (place, card) in cards.iter().enumerate() {
                let mut texts = Vec::new();
                support::texts_under(card, &mut texts);
                let visible: Vec<&str> = texts
                    .iter()
                    .map(String::as_str)
                    .filter(|text| !text.is_empty())
                    .collect();
                // The row shows no number: its place in the list is the position it is named with.
                let position = i64::try_from(place + 1).expect("a small list");
                let name = *visible
                    .first()
                    .expect("the card shows the name of its layout");
                let expected = TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ROW_LABEL)
                    .arg("position", TextArg::Count(position))
                    .arg("name", TextArg::Data(name.to_owned()))
                    .resolve(&localizer);
                assert!(
                    support::accessible_label_is(card, &expected),
                    "{locale}: the card is named with the layout it shows ({expected:?}), got {texts:?}"
                );
            }
        }
    });
}

/// The tree of one preview node: it draws the layout `layout` shows, or nothing at all.
fn preview_tree(frame: Option<PreviewFrame>) -> Tree {
    let id = NodeId::root(Surface::Preferences).child("preview");
    let mut node = TreeNode::new(id, NodeKind::Preview)
        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH));
    if let Some(frame) = frame {
        node = node.with_preview(frame);
    }
    Tree::new(node).expect("one node")
}

fn shown(layout: LayoutId) -> Option<PreviewFrame> {
    Some(PreviewFrame {
        layout: Some(layout),
        aspect: 0.625,
        cap_width: None,
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    })
}

fn realize(realizer: &mut Realizer<GtkFactory>, tree: &Tree, locale: &str) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale(locale),
            Placement::Containers,
        )
        .expect("a preview realizes");
}

/// The preview is an image named with the catalog text its node carries, in each shipped
/// language, from the first realization.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_preview_node_is_an_image_named_by_its_text() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.PreviewNames")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        for locale in ["en", "pt-BR"] {
            let mut realizer = Realizer::new(GtkFactory::new(
                &app,
                Rc::new(Localizer::with_locale(locale)),
                Rc::new(|_| {}),
            ));
            let tree = preview_tree(shown(LayoutId::Tall));
            realize(&mut realizer, &tree, locale);
            let id = NodeId::root(Surface::Preferences).child("preview");
            let preview = realizer.factory().native(&id).expect("a peer");
            assert_eq!(
                preview.accessible_role(),
                gtk4::AccessibleRole::Img,
                "a preview exposes AccessibleRole::Img"
            );
            let expected = Localizer::with_locale(locale).text("ui-areas-search");
            assert!(
                support::accessible_label_is(&preview, &expected),
                "{locale}: the preview is named {expected:?}"
            );
        }
    });
}

/// A preview that declares nothing to draw is decoration, not an unnamed image; one that
/// declares a layout again is exposed.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_preview_that_declares_nothing_is_hidden_from_assistive_technology() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.PreviewHidden")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let mut realizer = Realizer::new(GtkFactory::new(&app, en(), Rc::new(|_| {})));
        let id = NodeId::root(Surface::Preferences).child("preview");
        realize(&mut realizer, &preview_tree(shown(LayoutId::Tall)), "en");
        let preview = realizer.factory().native(&id).expect("a peer");
        assert!(
            support::accessible_hidden_is(&preview, false),
            "a preview showing a layout is exposed"
        );
        realize(&mut realizer, &preview_tree(None), "en");
        assert!(
            support::accessible_hidden_is(&preview, true),
            "an empty canvas is decorative"
        );
        realize(&mut realizer, &preview_tree(shown(LayoutId::Wide)), "en");
        assert!(
            support::accessible_hidden_is(&preview, false),
            "declaring a layout again exposes the preview"
        );
    });
}
