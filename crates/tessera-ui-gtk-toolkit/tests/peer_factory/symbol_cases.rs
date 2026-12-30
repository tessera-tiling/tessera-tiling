// SPDX-License-Identifier: GPL-3.0-or-later
//! The approved symbols a factory's peers draw, against the neutral raster. Shared with the
//! libadwaita raster case.
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::toolkit::app_glyph::AppGlyph;
use tessera_ui::toolkit::component::{Level, Look, NodeKind, Symbol, SymbolInk, TextRef, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Rect, SizeRule};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette;
use tessera_ui_tables::gtk::GnomeHig;

use super::appearance::{dress, in_every_appearance};

const NAME: &str = "Edit";

fn find(root: &gtk4::Widget, wanted: &dyn Fn(&gtk4::Widget) -> bool) -> Option<gtk4::Widget> {
    if wanted(root) {
        return Some(root.clone());
    }
    std::iter::successors(root.first_child(), gtk4::Widget::next_sibling)
        .find_map(|child| find(&child, wanted))
}

/// `realize` builds the peer of a node and hands out its native widget.
pub fn draw_every_symbol(
    mut realize: impl FnMut(&Rc<Localizer>, &ResolvedNode) -> (Box<dyn Peer>, gtk4::Widget),
) {
    let words = Rc::new(Localizer::with_locale("en"));
    in_every_appearance(|scheme, high_contrast, rtl| {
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
            let tree = if kind == NodeKind::Button {
                tree.with_text(TextRef::verbatim(NAME))
            } else {
                tree
            };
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
            let (_peer, root) = realize(&words, &node);
            let icon = match kind {
                NodeKind::Diagram => root.last_child(),
                NodeKind::Link => root.first_child().and_then(|content| content.last_child()),
                NodeKind::NavItem => root.first_child().and_then(|content| content.first_child()),
                _ => root.first_child(),
            }
            .and_then(|at| find(&at, &|widget| widget.is::<gtk4::DrawingArea>()))
            .expect("symbol widget");
            // The symbol is decoration: the words beside it stay the only name.
            assert_eq!(
                icon.accessible_role(),
                gtk4::AccessibleRole::Presentation,
                "{kind:?} {symbol:?}"
            );
            let label = (kind == NodeKind::Button).then(|| {
                find(&root, &|widget| {
                    widget
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|label| label.text() == NAME)
                })
                .expect("the name of the button")
            });
            let holder = if kind == NodeKind::NavItem {
                let list = gtk4::ListBox::new();
                list.append(&root);
                list.upcast::<gtk4::Widget>()
            } else {
                root
            };
            let window = gtk4::Window::builder().child(&holder).build();
            dress(&window, scheme);
            window.present();
            if let Some(label) = label {
                let at = |widget: &gtk4::Widget| widget.compute_bounds(&window).map(|b| b.x());
                assert!(tessera_ui_linux_test_support::gtk::wait_until(|| {
                    label.width() > 0 && icon.width() > 0
                }));
                assert_eq!(at(&icon) > at(&label), rtl, "{symbol:?} rtl={rtl}");
            }
            let scale = icon.scale_factor() as u32;
            let expected = node
                .symbol_picture(SymbolPictureContext::of(
                    &node,
                    &GtkThemePalette,
                    scheme,
                    high_contrast,
                    tessera_ui::Design::Gnome,
                    rtl,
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
                (width as i32, height as i32),
                "{kind:?} {symbol:?} dark={dark} high_contrast={high_contrast} rtl={rtl}",
                dark = scheme.is_dark()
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
