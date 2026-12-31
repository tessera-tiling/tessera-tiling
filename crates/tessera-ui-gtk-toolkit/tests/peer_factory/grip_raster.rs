// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use gtk4::prelude::*;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::toolkit::component::{NodeKind, Symbol, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette;
use tessera_ui_linux_test_support::gtk::appearance::{dress, in_every_appearance};
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: requires a private GTK display"]
fn grip_draws_neutral_narrow_artwork() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.GripRaster")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let words = Rc::new(Localizer::with_locale("en"));
        let tree = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram)
            .with_symbol(Symbol::Grip)
            .with_decorative(true);
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 12,
                height: 16,
            }),
            &words,
            Rc::new(DrawnValues::DEFAULT),
        );
        in_every_appearance(|scheme, high_contrast, rtl| {
            let mut factory = GtkFactory::new(&app, Rc::clone(&words), Rc::new(|_| {}));
            let _peer = factory.diagram(&node);
            let root = factory.native(&node.id).expect("grip");
            let area = root
                .first_child()
                .and_downcast::<gtk4::DrawingArea>()
                .expect("grip area");
            let window = gtk4::Window::builder().child(&root).build();
            dress(&window, scheme);
            window.present();
            assert_eq!(area.accessible_role(), gtk4::AccessibleRole::Presentation);
            let scale = area.scale_factor() as u32;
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
            assert_eq!(
                (expected.width, expected.height),
                (12 * scale as usize, 16 * scale as usize)
            );
            assert!(
                expected
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] != 0)
            );
            let mut rendered = None;
            assert!(tessera_ui_linux_test_support::gtk::wait_until(|| {
                let snapshot = gtk4::Snapshot::new();
                gtk4::gdk::prelude::PaintableExt::snapshot(
                    &gtk4::WidgetPaintable::new(Some(&area)),
                    &snapshot,
                    12.0,
                    16.0,
                );
                rendered = snapshot.to_node();
                rendered.is_some()
            }));
            let surface = gtk4::cairo::ImageSurface::create(
                gtk4::cairo::Format::ARgb32,
                12 * scale as i32,
                16 * scale as i32,
            )
            .unwrap();
            let cr = gtk4::cairo::Context::new(&surface).unwrap();
            cr.scale(f64::from(scale), f64::from(scale));
            rendered.expect("painted grip").draw(&cr);
            drop(cr);
            let actual = surface.take_data().unwrap();
            assert!(actual.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0));
            assert_eq!(actual.len(), expected.rgba.len());
            for (a, e) in actual
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.rgba.as_chunks::<4>().0.iter())
            {
                assert!(
                    a[3].abs_diff(e[3]) <= 2,
                    "grip alpha differs: {a:?} vs {e:?}"
                );
                for (actual, expected) in a[..3].iter().zip(e[..3].iter().rev()) {
                    let premultiplied =
                        ((u16::from(*expected) * u16::from(e[3]) + 127) / 255) as u8;
                    assert!(
                        actual.abs_diff(premultiplied) <= 2,
                        "grip color differs: {a:?} vs {e:?}"
                    );
                }
            }
            window.destroy();
        });
    });
}
