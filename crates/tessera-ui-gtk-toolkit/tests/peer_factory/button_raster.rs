// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::EnvironmentAppearance;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::toolkit::app_glyph::AppGlyph;
use tessera_ui::toolkit::component::{Level, Look, NodeKind, Symbol, SymbolInk, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Rect, SizeRule};
use tessera_ui::toolkit::names::{ColorScheme, Measure};
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette;
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: requires a private GTK display"]
fn symbol_nodes_draw_neutral_colour_and_size() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let words = Rc::new(Localizer::with_locale("en"));
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.ButtonRaster")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        for (kind, symbol) in [
            (NodeKind::Button, Symbol::Edit),
            (NodeKind::Button, Symbol::Plus),
            (NodeKind::Link, Symbol::Disclosure),
            (NodeKind::Note, Symbol::Level(Level::Failure)),
            (NodeKind::Diagram, Symbol::Edit),
            (NodeKind::NavItem, Symbol::Section(SectionId::Layouts)),
            (NodeKind::Banner, Symbol::Level(Level::Failure)),
            (NodeKind::Card, Symbol::StatusGranted),
            (NodeKind::Diagram, Symbol::Application(AppGlyph::Browser)),
            (NodeKind::Diagram, Symbol::Application(AppGlyph::Terminal)),
            (NodeKind::Diagram, Symbol::Application(AppGlyph::Editor)),
            (NodeKind::Diagram, Symbol::Application(AppGlyph::Calculator)),
            (NodeKind::Diagram, Symbol::Application(AppGlyph::Folder)),
            (NodeKind::Diagram, Symbol::Application(AppGlyph::Music)),
            (NodeKind::Diagram, Symbol::Application(AppGlyph::Window)),
        ] {
            let tree = TreeNode::new(NodeId::root(Surface::Preferences), kind)
                .with_symbol(symbol)
                .with_symbol_ink(SymbolInk::Brand);
            let mut node = ResolvedNode::of(
                &tree,
                None,
                0,
                Position::Frame(Rect {
                    x: 0,
                    y: 0,
                    width: 40,
                    height: 40,
                }),
                &words,
                Rc::new(DrawnValues::for_design(tessera_ui::Design::Gnome)),
            );
            node.layout.size = SizeRule::Metric(Measure::BrandMarkSize);
            if kind == NodeKind::Card {
                node.look = Look::StatusBanner;
            }
            let mut factory = GtkFactory::new(&app, Rc::clone(&words), Rc::new(|_| {}));
            let _peer: Box<dyn Peer> = match kind {
                NodeKind::Button => Box::new(factory.button(&node)),
                NodeKind::Banner => Box::new(factory.banner(&node)),
                NodeKind::Card => Box::new(factory.card(&node)),
                NodeKind::Diagram => Box::new(factory.diagram(&node)),
                NodeKind::Link => Box::new(factory.link(&node)),
                NodeKind::Note => Box::new(factory.note(&node)),
                NodeKind::NavItem => Box::new(factory.nav_item(&node)),
                _ => unreachable!(),
            };
            let native = factory.native(&node.id).expect("symbol node");
            let root = if kind == NodeKind::Note {
                native.parent().expect("note row")
            } else {
                native
            };
            let icon = match kind {
                NodeKind::Diagram => root.last_child(),
                NodeKind::Link => root.first_child().and_then(|content| content.last_child()),
                NodeKind::NavItem => root.first_child().and_then(|content| content.first_child()),
                _ => root.first_child(),
            }
            .expect("symbol widget");
            let holder = if kind == NodeKind::NavItem {
                let list = gtk4::ListBox::new();
                list.append(&root);
                list.upcast::<gtk4::Widget>()
            } else {
                root
            };
            let window = gtk4::Window::builder().child(&holder).build();
            window.present();
            let scale = icon.scale_factor() as u32;
            let expected = node
                .symbol_picture(SymbolPictureContext::of(
                    &node,
                    &GtkThemePalette,
                    ColorScheme::Light,
                    tessera_ui_gtk_toolkit::preferences::GtkEnvironmentAppearance
                        .prefers_high_contrast(),
                    tessera_ui::Design::Gnome,
                    false,
                    f64::from(scale),
                    &GnomeHig,
                ))
                .unwrap()
                .raster()
                .unwrap();
            assert!(
                expected
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] != 0)
            );
            let (width, height) = (
                expected.width / scale as usize,
                expected.height / scale as usize,
            );
            let area = icon
                .downcast_ref::<gtk4::DrawingArea>()
                .expect("neutral symbol");
            assert_eq!(
                (area.content_width(), area.content_height()),
                (width as i32, height as i32)
            );
            let mut rendered = None;
            assert!(tessera_ui_linux_test_support::gtk::wait_until(|| {
                let snapshot = gtk4::Snapshot::new();
                gtk4::gdk::prelude::PaintableExt::snapshot(
                    &gtk4::WidgetPaintable::new(Some(&icon)),
                    &snapshot,
                    width as f64,
                    height as f64,
                );
                rendered = snapshot.to_node();
                rendered.is_some()
            }));
            let surface = gtk4::cairo::ImageSurface::create(
                gtk4::cairo::Format::ARgb32,
                expected.width as i32,
                expected.height as i32,
            )
            .unwrap();
            let cr = gtk4::cairo::Context::new(&surface).unwrap();
            cr.scale(f64::from(scale), f64::from(scale));
            rendered.unwrap().draw(&cr);
            drop(cr);
            let actual = surface.take_data().unwrap();
            assert!(actual.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0));
            for (a, e) in actual
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.rgba.as_chunks::<4>().0.iter())
            {
                assert!(a[3].abs_diff(e[3]) <= 2, "{symbol:?}: {a:?} vs {e:?}");
                for (actual, expected) in a[..3].iter().zip(e[..3].iter().rev()) {
                    let premultiplied =
                        ((u16::from(*expected) * u16::from(e[3]) + 127) / 255) as u8;
                    assert!(
                        actual.abs_diff(premultiplied) <= 2,
                        "{symbol:?}: {a:?} vs {e:?}"
                    );
                }
            }
            window.destroy();
        }
    });
}
