// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_pro::preferences::{agents, agents_state::AgentsPageState};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::realize::Placement;
use tessera_ui_gtk_toolkit::peers::LookTable;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_linux_test_support::gtk::{application, find_widget, settle, wait_until};

fn label(widget: &gtk4::Widget) -> gtk4::Label {
    find_widget(widget, &|w| w.is::<gtk4::Label>())
        .and_downcast()
        .expect("the node paints a label")
}

fn check(look: Rc<dyn GtkLook>, id: &str) {
    let _extension = tessera_pro_preview::for_capture_page("agents");
    let words = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&words);
    tessera_pro_preview::reference(&mut model);
    let page = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let state = AgentsPageState::new(page.clone(), Rc::new(move || model.clone())).unwrap();
    let tree = state.tree();
    let page = agents::page_id(&page);
    let group = page.keyed("group", "ui-mcp-tools-title");
    let card = group.child("card");
    let app = application(format!("app.tesseratiling.test.agents_geometry.{id}"));
    let drawn = DrawnValues::for_design(look.design());
    let table = LookTable::for_design(look.design());
    for dark in [false, true] {
        gtk4::Settings::default()
            .unwrap()
            .set_gtk_application_prefer_dark_theme(dark);
        for width in [430, 1120] {
            let window = gtk4::ApplicationWindow::builder()
                .application(&app)
                .default_width(width)
                .default_height(900)
                .build();
            if id == "adwaita" {
                window.add_css_class("tessera-adw");
            } else {
                window.add_css_class("tessera-xfce");
            }
            tessera_ui_gtk_toolkit::preferences::style::scheme::install(
                &window,
                &drawn,
                if dark {
                    tessera_ui::color_scheme::SchemeChoice::Dark
                } else {
                    tessera_ui::color_scheme::SchemeChoice::Light
                },
            );
            let mut realizer = look.realizer(&app, Rc::clone(&words), Rc::new(|_| {}));
            realizer.set_compact(width == 430);
            realizer
                .realize(tree, &drawn, &words, Placement::Containers)
                .unwrap();
            let root = realizer.native(&tree.root().id).expect("page root");
            window.set_child(Some(&root));
            realizer.mounted();
            window.present();
            assert!(
                wait_until(|| root.is_mapped() && window.width() == width),
                "{id} did not reach {width}px"
            );
            settle();
            let widget = |id: &NodeId| {
                realizer
                    .native(id)
                    .unwrap_or_else(|| panic!("missing {id}"))
            };
            let bounds = |w: &gtk4::Widget| w.compute_bounds(&root).expect("widget is on page");
            let summary = bounds(&widget(&group.child("result")));
            let card_bounds = bounds(&widget(&card));
            let gap = card_bounds.y() - summary.y() - summary.height();
            assert!(
                (gap - table.spacing(Spacing::Related) as f32).abs() < 1.0,
                "{id} {width} dark={dark}: gap {gap}"
            );
            for subject in ["windows", "layouts", "places", "settings"] {
                let copy = card.keyed("row", subject).child("copy");
                let title = label(&widget(&copy.child("title")));
                let description = label(&widget(&copy.child("description")));
                let x = bounds(title.upcast_ref()).x();
                let other = bounds(description.upcast_ref()).x();
                assert!(
                    (x - other).abs() < 1.0,
                    "{id} {width} {subject}: {x} != {other}"
                );
            }
            let mut levels = 0;
            for node in tree
                .nodes()
                .filter(|n| n.kind == NodeKind::Chip && n.id.key("level").is_some())
            {
                let text = label(&widget(&node.id));
                assert!(text.is_mapped(), "{} is not mapped", node.id);
                let (ink, _) = text.layout().pixel_extents();
                let (x, y) = text.layout_offsets();
                assert!(
                    !text.layout().is_ellipsized()
                        && x + ink.x() >= 0
                        && y + ink.y() >= 0
                        && x + ink.x() + ink.width() <= text.width()
                        && y + ink.y() + ink.height() <= text.height(),
                    "{id} {width} dark={dark}: {:?} ink {ink:?}, allocation {}x{}",
                    text.text(),
                    text.width(),
                    text.height()
                );
                levels += 1;
            }
            assert_eq!(levels, 12);
            window.destroy();
            settle();
        }
    }
}

#[test]
#[ignore = "requires a private desktop session"]
fn gtk_agents_geometry() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        gtk4::init().expect("GTK display");
        check(Rc::new(PlainLook::xfce()), "gtk");
    });
}

#[test]
#[ignore = "requires a private desktop session and libadwaita"]
fn adwaita_agents_geometry() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        gtk4::init().expect("GTK display");
        assert!(tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(
            "adwaita_agents_geometry"
        ));
        check(
            tessera_ui_linux_test_support::adwaita::adwaita_look(),
            "adwaita",
        );
    });
}
