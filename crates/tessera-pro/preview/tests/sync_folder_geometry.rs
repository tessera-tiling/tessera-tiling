// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_pro::preferences::{sync, sync_state::SyncPageState};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::Placement;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_linux_test_support::gtk::{application, settle, wait_until};

fn check(look: Rc<dyn GtkLook>, id: &str) {
    let _extension = tessera_pro_preview::for_capture_page("sync");
    let words = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&words);
    tessera_pro_preview::reference(&mut model);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let state = SyncPageState::new(content.clone(), Rc::new(move || model.clone()));
    let tree = state.tree();
    let page = sync::page_id(&content);
    let app = application(format!("app.tesseratiling.test.sync_folder_geometry.{id}"));
    let drawn = DrawnValues::for_design(look.design());

    for dark in [false, true] {
        gtk4::Settings::default()
            .unwrap()
            .set_gtk_application_prefer_dark_theme(dark);
        let width = 430;
        let window = gtk4::ApplicationWindow::builder()
            .application(&app)
            .default_width(width)
            .default_height(900)
            .build();
        window.add_css_class(if id == "adwaita" {
            "tessera-adw"
        } else {
            "tessera-xfce"
        });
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
        let choose = realizer
            .native(&sync::choose_id(&page))
            .expect("choose button");
        let disable = realizer
            .native(&sync::disable_id(&page))
            .expect("disable button");
        assert!(
            choose.is_mapped() && disable.is_mapped(),
            "{id} dark={dark}: buttons are not mapped"
        );
        let choose = choose.compute_bounds(&root).expect("choose on page");
        let disable = disable.compute_bounds(&root).expect("disable on page");
        assert!(
            choose.width() > 0.0
                && disable.width() > 0.0
                && (choose.y() - disable.y()).abs() < 1.0
                && choose.x() + choose.width() <= disable.x()
                && disable.x() + disable.width() <= root.width() as f32,
            "{id} {width} dark={dark}: folder buttons are not side by side: {choose:?}, {disable:?}"
        );
        window.destroy();
        settle();
    }
}

#[test]
#[ignore = "requires a private desktop session"]
fn gtk_sync_folder_buttons_share_a_line_at_430px() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        gtk4::init().expect("GTK display");
        check(Rc::new(PlainLook::xfce()), "gtk");
    });
}

#[test]
#[ignore = "requires a private desktop session and libadwaita"]
fn adwaita_sync_folder_buttons_share_a_line_at_430px() {
    tessera_ui_linux_test_support::gtk::synced(|| {
        gtk4::init().expect("GTK display");
        assert!(tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun(
            "adwaita_sync_folder_buttons_share_a_line_at_430px"
        ));
        check(
            tessera_ui_linux_test_support::adwaita::adwaita_look(),
            "adwaita",
        );
    });
}
