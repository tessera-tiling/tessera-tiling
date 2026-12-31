// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::toolkit::component::{NodeKind, NodeState, Symbol, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Rect, TranslationTable};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_gtk_toolkit::preferences::navigation::NavigationShell;
use tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette;
use tessera_ui_linux_test_support::gtk::appearance::{dress, in_every_appearance};
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: requires a private GTK display"]
fn navigation_symbols_draw_the_neutral_colour_and_size() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let words = Rc::new(Localizer::with_locale("en"));
        in_every_appearance(|scheme, high_contrast, rtl| {
            let shell = NavigationShell::build_for(
                Rc::clone(&words),
                build_search_index(&words),
                SectionId::Application,
                |_| {},
                |_| {},
                tessera_ui::Design::Gnome,
            );
            let window = gtk4::Window::builder().child(&shell.root).build();
            dress(&window, scheme);
            window.present();
            let side = GnomeHig.metric(Measure::NavIconSize);
            for (index, section) in SectionId::all().iter().copied().enumerate() {
                if matches!(section, SectionId::Contributed(_)) {
                    continue;
                }
                shell.mark_active(section);
                let row = shell.list.row_at_index(index as i32).expect("section row");
                let icon = row.child().unwrap().first_child().unwrap();
                assert_eq!(icon.accessible_role(), gtk4::AccessibleRole::Presentation);
                let scale = icon.scale_factor() as u32;
                let tree = TreeNode::new(
                    NodeId::root(Surface::Preferences).child(section.id()),
                    NodeKind::NavItem,
                )
                .with_symbol(Symbol::Section(section))
                .with_state(NodeState::Checked(true));
                let node = ResolvedNode::of(
                    &tree,
                    None,
                    0,
                    Position::Frame(Rect {
                        x: 0,
                        y: 0,
                        width: side,
                        height: side,
                    }),
                    &words,
                    Rc::new(DrawnValues::for_design(tessera_ui::Design::Gnome)),
                );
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
                    .expect("approved section")
                    .raster()
                    .expect("section raster");
                assert_eq!(
                    (expected.width, expected.height),
                    ((side * scale) as usize, (side * scale) as usize)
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
                        &gtk4::WidgetPaintable::new(Some(&icon)),
                        &snapshot,
                        f64::from(side),
                        f64::from(side),
                    );
                    rendered = snapshot.to_node();
                    rendered.is_some()
                }));
                let surface = gtk4::cairo::ImageSurface::create(
                    gtk4::cairo::Format::ARgb32,
                    (side * scale) as i32,
                    (side * scale) as i32,
                )
                .unwrap();
                let cr = gtk4::cairo::Context::new(&surface).unwrap();
                cr.scale(f64::from(scale), f64::from(scale));
                rendered.unwrap().draw(&cr);
                drop(cr);
                let actual = surface.take_data().unwrap();
                assert!(
                    actual.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0),
                    "{section:?} is blank"
                );
                for (a, e) in actual
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(expected.rgba.as_chunks::<4>().0.iter())
                {
                    assert!(a[3].abs_diff(e[3]) <= 2, "{section:?}: {a:?} vs {e:?}");
                    for (actual, expected) in a[..3].iter().zip(e[..3].iter().rev()) {
                        let premultiplied =
                            ((u16::from(*expected) * u16::from(e[3]) + 127) / 255) as u8;
                        assert!(
                            actual.abs_diff(premultiplied) <= 2,
                            "{section:?}: {a:?} vs {e:?}"
                        );
                    }
                }
            }
            window.destroy();
        });
    });
}
