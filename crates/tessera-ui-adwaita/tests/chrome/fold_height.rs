// SPDX-License-Identifier: GPL-3.0-or-later
//! The fold header of the Adwaita window keeps the height the libadwaita parity sheet gives it:
//! the rules the GTK look draws for its own window (a 50 px header) must not reach this one.
//!
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita --test chrome --
//! fold_height`.

use crate::support;

use crate::support::{en, en_localizer, fold_toggle, looks, section_stack, settle, settle_layout};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::GnomeHig;

/// The height the core gives a fold header: one row, the table's minimum row height.
fn adwaita_fold_height() -> i32 {
    Libadwaita.metric(Measure::MinRowHeight) as i32
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_fold_header_is_not_the_gtk_fold_height() {
    crate::support::synced(|| {
        let mut adwaita = 0;
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app = support::application(format!("app.tesseratiling.test.fold_height.{style}"));
            let snapshot = || PreferencesModel::from_config(Settings::default(), &en_localizer());
            crate::support::configure_with_snapshot(&app, look, snapshot(), snapshot, |_| Ok(()));
            app.activate_action("preferences", None);
            settle();
            let window = app
                .windows()
                .into_iter()
                .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
                .expect("the preferences window is open");
            let root = window.child().expect("the window has a root");
            // The About page keeps folds: its Help card holds the report opened by a header.
            section_stack(&root).set_visible_child_name(SectionId::About.id());
            settle();
            let toggle = fold_toggle(&root, &en("ui-section-debug-details"))
                .expect("the report fold has a header");
            if window.has_css_class("tessera-adw") {
                adwaita += 1;
                let fold_height = adwaita_fold_height();
                eprintln!(
                    "adwaita fold header: {} px",
                    toggle.measure(gtk4::Orientation::Vertical, -1).0
                );
                assert!(
                    toggle.measure(gtk4::Orientation::Vertical, -1).0 == fold_height,
                    "{style}: the fold header is {} px, want {fold_height} (the GTK look's {})",
                    toggle.measure(gtk4::Orientation::Vertical, -1).0,
                    GnomeHig.metric(Measure::SingleRowHeight)
                );
            }
            if window.has_css_class("tessera-adw") {
                settle_layout();
                assert_eq!(
                    left_edge_alpha(&toggle),
                    0,
                    "{style}: the fold header paints a background, the sheet gives it none"
                );
            }
            window.destroy();
        }
        assert!(adwaita > 0, "a look draws the Adwaita window");
    });
}

/// The alpha of the pixel at the vertical middle of the widget's left edge, where a button
/// background would show and no label or icon sits.
fn left_edge_alpha(widget: &gtk4::ToggleButton) -> u8 {
    let (width, height) = (widget.width(), widget.height());
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(widget)).snapshot(
        &snapshot,
        f64::from(width),
        f64::from(height),
    );
    // A header that paints nothing leaves no render node: transparent.
    let Some(node) = snapshot.to_node() else {
        return 0;
    };
    let renderer = widget
        .native()
        .and_then(|native| native.renderer())
        .expect("the window has a renderer");
    let texture = renderer.render_texture(
        &node,
        Some(&gtk4::graphene::Rect::new(
            0.0,
            0.0,
            width as f32,
            height as f32,
        )),
    );
    let stride = usize::try_from(texture.width()).expect("positive width") * 4;
    let mut bytes = vec![0; stride * usize::try_from(texture.height()).expect("positive height")];
    texture.download(&mut bytes, stride);
    let row = usize::try_from(texture.height() / 2).expect("positive row");
    bytes[row * stride + 3]
}
