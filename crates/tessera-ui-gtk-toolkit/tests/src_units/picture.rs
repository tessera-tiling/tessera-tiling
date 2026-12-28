// SPDX-License-Identifier: GPL-3.0-or-later
// moved from pictures/picture.rs: mod tests {
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::previews::picture_plan;
use tessera_ui::preferences::pages::previews::{
    sample_preview, spacing_of, spacing_preview, thumbnail_preview,
};
use tessera_ui::preview::{PictureClock, extent};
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
fn tick_is_scheduled_only_for_animated_clocks_with_animations_enabled() {
    let animated = PictureClock {
        loop_ms: 1000,
        settled_ms: 700,
        frame_ms: 33,
    };
    let static_clock = PictureClock {
        loop_ms: 0,
        settled_ms: 700,
        frame_ms: 33,
    };
    assert!(tick_allowed(true, Some(animated)));
    assert!(!tick_allowed(true, Some(static_clock)));
    assert!(!tick_allowed(true, None));
    assert!(!tick_allowed(false, Some(animated)));
    assert!(!tick_allowed(false, None));
}

#[test]
fn artwork_oversized_preview_stops_ticking_after_still_fallback() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let area = gtk4::DrawingArea::new();
        let picture = Picture::new(area.clone());
        let root = NodeId::root(Surface::Preferences);
        let tree = sample_preview(
            &root,
            "tall",
            LayoutId::Tall,
            &DrawnValues::DEFAULT,
            None,
            4,
            None,
        );
        picture.update(&resolve_preview(&tree));
        picture.held.borrow_mut().animations = true;
        start_tick(&picture.held, &area);
        let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 1, 1).unwrap();
        let cr = gtk4::cairo::Context::new(&surface).unwrap();
        paint(&picture.held.borrow(), &area, &cr, 1024., 1024.);
        let until = std::time::Instant::now() + std::time::Duration::from_millis(250);
        while picture.held.borrow().tick.is_some() && std::time::Instant::now() < until {
            glib::MainContext::default().iteration(true);
        }
        assert!(
            picture.held.borrow().tick.is_none(),
            "a still fallback must not keep scheduling animation frames"
        );
        stop_tick(&picture.held);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn picture_reads_clock_from_picture_plan_and_resolves_settled_and_animated_times() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let area = gtk4::DrawingArea::new();
        let picture = Picture::new(area);
        let root = NodeId::root(Surface::Preferences);
        let drawn = DrawnValues::DEFAULT;

        let layout_tree = sample_preview(&root, "tall", LayoutId::Tall, &drawn, None, 4, None);
        let layout_node = resolve_preview(&layout_tree);
        let frame = layout_node.preview.as_ref().expect("preview frame");
        let (width, height) = extent(frame, &drawn);
        let expected_clock = picture_plan(frame, &drawn, width, height, 0)
            .expect("picture plan")
            .clock
            .expect("layout clock");

        picture.update(&layout_node);
        assert_eq!(picture.held.borrow().clock, Some(expected_clock));

        {
            let mut held = picture.held.borrow_mut();
            held.animations = false;
            held.time_ms = 120;
            assert_eq!(held.paint_time_ms(), expected_clock.settled_ms);

            held.animations = true;
            assert_eq!(held.paint_time_ms(), 120);
        }

        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let spacing_tree = spacing_preview(&root, spacing_of(&model), &drawn);
        let spacing_node = resolve_preview(&spacing_tree);
        picture.update(&spacing_node);
        assert_eq!(picture.held.borrow().clock, None);
        assert_eq!(picture.held.borrow().paint_time_ms(), 0);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn picture_schedules_and_stops_timer_from_clock_for_mapped_preview() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let area = gtk4::DrawingArea::new();
        let picture = Picture::new(area.clone());
        let window = gtk4::Window::new();
        window.set_child(Some(&area));
        window.present();
        while glib::MainContext::default().iteration(false) {}

        let root = NodeId::root(Surface::Preferences);
        let drawn = DrawnValues::DEFAULT;
        let layout_tree = sample_preview(&root, "tall", LayoutId::Tall, &drawn, None, 4, None);
        let layout_node = resolve_preview(&layout_tree);

        picture.held.borrow_mut().animations = true;
        picture.update(&layout_node);
        assert!(
            picture.held.borrow().tick.is_some(),
            "mapped animated preview must schedule a timer"
        );

        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let spacing_tree = spacing_preview(&root, spacing_of(&model), &drawn);
        let spacing_node = resolve_preview(&spacing_tree);
        picture.update(&spacing_node);
        assert!(
            picture.held.borrow().tick.is_none(),
            "switching to a preview without a clock must stop the timer"
        );

        window.destroy();
        while glib::MainContext::default().iteration(false) {}
    });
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
