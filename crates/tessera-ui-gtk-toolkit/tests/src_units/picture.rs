// SPDX-License-Identifier: GPL-3.0-or-later
// moved from pictures/picture.rs: mod tests {
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::previews::{spacing_of, spacing_preview, thumbnail_preview};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::Position;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis, ContainerHint};
use tessera_ui_gtk_toolkit::preferences::pictures::picture::*;

fn resolve_preview(tree: &tessera_ui::toolkit::component::TreeNode) -> ResolvedNode {
    let localizer = Localizer::with_locale("en");
    ResolvedNode::of(
        tree,
        None,
        0,
        Position::Container(ContainerHint {
            axis: Axis::Vertical,
            align: Align::Start,
            gap: None,
            pad: None,
            drawn_gap: None,
            min_height: None,
            wrap: false,
            max_children_per_line: None,
            line_gap: None,
            shares: true,
            columns: None,
            trail: false,
            buttons: None,
            grid: None,
            title_gap: None,
            flush: false,
            pad_name: None,
        }),
        &localizer,
        Rc::new(DrawnValues::DEFAULT),
    )
}

#[test]
fn reduced_motion_disables_animations_even_when_gtk_enables_them() {
    assert!(animations_allowed(true, None));
    assert!(animations_allowed(true, Some("no-preference")));
    assert!(!animations_allowed(true, Some("reduce")));
    assert!(!animations_allowed(false, None));
    assert!(!animations_allowed(false, Some("no-preference")));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn compact_thumbnail_keeps_its_cap_width() {
    // GTK initializes once per process, on the main thread of `test_synced`; a plain
    // `gtk4::init()` here would run on this test's worker thread and panic.
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let drawn = DrawnValues::DEFAULT;
        let root = NodeId::root(Surface::Preferences);
        let area = gtk4::DrawingArea::new();
        let holder = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        holder.append(&area);
        holder.set_layout_manager(Some(gtk4::glib::Object::new::<ColumnLayout>()));
        let picture = Picture::new(area.clone());
        let thumbnail = thumbnail_preview(&root, "thumb", LayoutId::Tall, &drawn, 72.0);
        picture.update(&resolve_preview(&thumbnail));
        picture.set_compact(true);
        assert_eq!(
            holder.measure(gtk4::Orientation::Horizontal, -1).1,
            72,
            "the compact form keeps a capped thumbnail's width"
        );

        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let spacing = spacing_preview(&root, spacing_of(&model), &drawn);
        picture.update(&resolve_preview(&spacing));
        assert_eq!(
            area.content_width(),
            0,
            "the compact spacing picture fills the page"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn uncapped_and_non_positive_cap_width_reset_to_zero() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let drawn = DrawnValues::DEFAULT;
        let root = NodeId::root(Surface::Preferences);
        let area = gtk4::DrawingArea::new();
        let picture = Picture::new(area.clone());

        let thumbnail = thumbnail_preview(&root, "thumb", LayoutId::Tall, &drawn, 72.0);
        picture.update(&resolve_preview(&thumbnail));
        picture
            .held
            .borrow_mut()
            .frame
            .as_mut()
            .expect("frame")
            .cap_width = None;
        cap_width(&area, &picture.held.borrow());
        assert_eq!(area.content_width(), 0);

        for bad_cap in [-10.0, 0.0, f64::NAN] {
            picture
                .held
                .borrow_mut()
                .frame
                .as_mut()
                .expect("frame")
                .cap_width = Some(bad_cap);
            cap_width(&area, &picture.held.borrow());
            assert_eq!(area.content_width(), 0);
        }
    });
}
