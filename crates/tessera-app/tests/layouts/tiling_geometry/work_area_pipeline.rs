// SPDX-License-Identifier: GPL-3.0-or-later
//! The area each output tiles into, from the
//! backend's work area and the screen padding, up to the frames requested.
//! Every test here names its finding.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::{BackendEvent, WindowId, WorkAreaSource};
use tessera_core::Command;
use tessera_core::geometry::{Insets, Rect};
use tessera_ui::PreferencesChange;

/// A 30 px top panel on both outputs, as the xfwm4 adapter reports it from
/// the panel struts while the output frames stay whole.
fn panel_work_areas(fx: &Fixture) {
    let mut areas = fx.shared.work_areas.lock().unwrap();
    areas.insert(SCREEN_A, rect(0, 30, 1000, 770));
    areas.insert(SCREEN_B, rect(1000, 30, 1000, 770));
}

/// The frame the fake window manager holds for `window`.
fn held_frame(fx: &Fixture, window: u64) -> Rect {
    let inventory = fx
        .shared
        .inventory
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(snapshot);
    inventory
        .window(WindowId::new(window))
        .expect("the window exists")
        .frame
}

/// F1: xfwm4 4.20 never leaves a frame over a panel strut: clientConstrainPos
/// (placement.c:548-563) moves it below the strut and keeps its height. With
/// ignore-menu-bar the session tiles into the whole output frame
/// (observe), so a frame on the top band ends 30 px past the output
/// (live: ghostty 1090,10 1265x1420 became 1090,30 1265x1420, bottom 1450 > 1440).
#[test]
fn ignore_menu_bar_never_tiles_under_a_panel_strut_on_xfwm4() {
    let mut fx = fixture("layouts: [tall]\nignore-menu-bar: true\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    panel_work_areas(&fx);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();

    let area = rect(0, 30, 1000, 770);
    for window in [1, 2] {
        let frame = held_frame(&fx, window);
        assert!(
            area.intersection(frame) == Some(frame),
            "window {window} at {frame:?} is under the 30 px panel strut; xfwm4 moves it to y=30 \
             keeping its height, past the output bottom 800"
        );
    }
}

/// F1's counterpart: where the window manager lets a frame cover a strut,
/// `ignore-menu-bar` still tiles into the whole
/// output frame.
#[test]
fn ignore_menu_bar_tiles_the_whole_frame_where_struts_are_not_enforced() {
    let mut fx = fixture("layouts: [tall]\nignore-menu-bar: true\n");
    *fx.shared.work_area_source.lock().unwrap() = WorkAreaSource::TesseraComputedFromReservations;
    panel_work_areas(&fx);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(
        fx.session
            .state()
            .output_work_area(output_id(&fx.session, "A")),
        Some(rect(0, 0, 1000, 800))
    );
}

/// F3b: a work area that changes without an `OutputsChanged` event (a panel
/// that maps, changes its strut or quits: the drain reports struts only
/// for tiled windows) is stored by refresh_outputs and never
/// applied, so the windows stay under the panel.
#[test]
fn a_work_area_change_seen_without_an_outputs_event_retiles() {
    let mut fx = fixture("layouts: [tall]\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session.handle(Input::Tick).result.unwrap();
    panel_work_areas(&fx);
    fx.session.handle(Input::Tick).result.unwrap();

    let area = rect(0, 30, 1000, 770);
    assert_eq!(
        fx.session
            .state()
            .output_work_area(output_id(&fx.session, "A")),
        Some(area),
        "precondition: the tick observed the new work area"
    );
    for window in [1, 2] {
        let frame = held_frame(&fx, window);
        assert!(
            area.intersection(frame) == Some(frame),
            "window {window} stays at {frame:?} after the work area became {area:?}"
        );
    }
}

/// A resolution change arrives as `OutputsChanged` with a grown output frame
/// and the work area the window manager reports for it, so the windows retile
/// into the new area as they do when a panel appears.
#[test]
fn a_resolution_change_with_an_outputs_event_retiles_into_the_new_area() {
    let mut fx = fixture("layouts: [tall]\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session.handle(Input::Tick).result.unwrap();
    let before = held_frame(&fx, 1);

    let mut grown = snapshot();
    grown.outputs[0].frame = Some(rect(0, 0, 1600, 900));
    *fx.shared.inventory.lock().unwrap() = Some(grown);
    fx.shared
        .work_areas
        .lock()
        .unwrap()
        .insert(SCREEN_A, rect(0, 0, 1600, 900));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();

    let area = rect(0, 0, 1600, 900);
    assert_eq!(
        fx.session
            .state()
            .output_work_area(output_id(&fx.session, "A")),
        Some(area),
        "precondition: the tick observed the grown work area"
    );
    for window in [1, 2] {
        let frame = held_frame(&fx, window);
        assert!(
            area.intersection(frame) == Some(frame),
            "window {window} at {frame:?} is outside the grown output {area:?}"
        );
    }
    assert_ne!(
        held_frame(&fx, 1),
        before,
        "window 1 must retile into the grown area, not keep its old frame"
    );
}

/// The boundary of F3b: an area the session derives from the output frame
/// (here `ignore-menu-bar` where the window manager lets a frame cover a
/// strut) is no observation of the work area. A frame that changes without an
/// `OutputsChanged` event is stored and owes no relayout.
#[test]
fn a_frame_derived_area_change_without_an_outputs_event_owes_no_relayout() {
    let mut fx = fixture("layouts: [tall]\nignore-menu-bar: true\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    *fx.shared.work_area_source.lock().unwrap() = WorkAreaSource::TesseraComputedFromReservations;
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    let mut shrunk = snapshot();
    shrunk.outputs[0].frame = Some(rect(0, 0, 800, 800));
    *fx.shared.inventory.lock().unwrap() = Some(shrunk);
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(
        fx.session
            .state()
            .output_work_area(output_id(&fx.session, "A")),
        Some(rect(0, 0, 800, 800)),
        "precondition: the tick stored the new frame-derived area"
    );
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|entry| entry.starts_with("geometry:")),
        "a frame-derived area is no observation of the work area: {log:?}"
    );
}

/// SetPadding only projects and saves;
/// unlike a margin edit (apply_margins) it applies no frame, so the windows
/// keep the old padding until an unrelated event re-tiles.
#[test]
fn a_screen_padding_edit_from_preferences_retiles() {
    let mut fx = fixture("layouts: [tall]\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session.handle(Input::Tick).result.unwrap();
    apply_change(&mut fx.session, PreferencesChange::SetPadding(20)).unwrap();
    fx.session.handle(Input::Tick).result.unwrap();

    let padded = rect(20, 20, 960, 760);
    for window in [1, 2] {
        let frame = held_frame(&fx, window);
        assert!(
            padded.intersection(frame) == Some(frame),
            "window {window} at {frame:?} ignores the 20 px padding {padded:?}"
        );
    }
}

/// With a layout for each monitor the padding still belongs to every monitor: the edit
/// reaches both at once, and turning it off gives the space back on both.
#[test]
fn a_screen_padding_edit_reaches_every_monitor_with_a_layout_of_its_own() {
    let mut fx = fixture("independent-layouts-per-output: true\nlayouts: [tall]\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session.handle(Input::Tick).result.unwrap();
    for (padding, a, b) in [
        (
            20,
            [rect(20, 20, 480, 760), rect(500, 20, 480, 760)],
            rect(1020, 20, 960, 760),
        ),
        (
            0,
            [rect(0, 0, 500, 800), rect(500, 0, 500, 800)],
            rect(1000, 0, 1000, 800),
        ),
    ] {
        apply_change(&mut fx.session, PreferencesChange::SetPadding(padding)).unwrap();
        fx.session.handle(Input::Tick).result.unwrap();
        assert_eq!([1, 2].map(|window| held_frame(&fx, window)), a);
        assert_eq!(held_frame(&fx, 3), b);
    }
    apply_change(&mut fx.session, PreferencesChange::SetPadding(20)).unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    let mut slots = fx.session.state().layouts().values();
    assert!(
        slots.all(|slot| slot.options.margins == Insets::default()),
        "a stored layout has no copy of the padding"
    );
}

/// project_options replaces the whole
/// LayoutOptions with config.layout_options(), so a padding or margin edit resets the main pane
/// ratio and count the user set.
#[test]
fn a_screen_padding_edit_keeps_the_main_pane_ratio() {
    let mut fx = fixture("layouts: [tall]\n");
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.7),
    ))
    .map(drop)
    .unwrap();
    let a = output_id(&fx.session, "A");
    assert_eq!(
        fx.session.state().output_options(a).main_pane_ratio,
        0.7,
        "precondition: the ratio was set"
    );

    apply_change(&mut fx.session, PreferencesChange::SetPadding(0)).unwrap();

    assert_eq!(fx.session.state().output_options(a).main_pane_ratio, 0.7);
}

/// The screen padding is copied into every remembered LayoutOptions;
/// switching back to a layout restores the copy taken before the padding edit
/// (apply_layout memory restore), so that layout keeps the old padding.
#[test]
fn a_layout_restored_from_memory_uses_the_current_screen_padding() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\n");
    fx.handle(tessera_app::wiring::Input::Command(Command::CycleLayout {
        forward: true,
    }))
    .map(drop)
    .unwrap();
    apply_change(&mut fx.session, PreferencesChange::SetPadding(20)).unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::CycleLayout {
        forward: true,
    }))
    .map(drop)
    .unwrap();

    assert_eq!(
        fx.session
            .state()
            .output_options(output_id(&fx.session, "A"))
            .margins,
        Insets {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20
        }
    );
}

#[test]
fn each_output_gets_its_own_coordinate_space_scale() {
    use tessera_core::geometry::RationalScale;

    let (fx, a, b) = scaled_fixture();

    let space_a = fx
        .session
        .state()
        .output_coordinate_space(a)
        .expect("space A");
    let space_b = fx
        .session
        .state()
        .output_coordinate_space(b)
        .expect("space B");
    assert_eq!(space_a.scale(), RationalScale::new(5, 4).unwrap());
    assert_eq!(space_b.scale(), RationalScale::new(2, 1).unwrap());
}

#[test]
fn logical_placements_ignore_the_output_scale() {
    let (fx, a, _) = scaled_fixture();

    // 1000x800 work area, 2 windows in Tall -> 500x800 each.
    let logical_a = fx
        .session
        .state()
        .placements_for_output(a)
        .expect("logical A");
    assert_eq!(logical_a.len(), 2);
    assert_eq!(logical_a[0].frame.width(), 500);
    assert_eq!(logical_a[0].frame.height(), 800);
}

#[test]
fn native_placements_apply_the_output_scale() {
    let (fx, a, _) = scaled_fixture();

    // 1.25x: 500 * 1.25 = 625, 800 * 1.25 = 1000.
    let native_a = fx
        .session
        .state()
        .native_placements_for_output(a)
        .expect("native A");
    assert_eq!(native_a.len(), 2);
    assert_eq!(native_a[0].frame, rect(0, 0, 625, 1000));
    assert_eq!(native_a[1].frame, rect(625, 0, 625, 1000));
}

#[test]
fn mixed_dpi_windows_stay_within_their_own_output() {
    let (mut fx, a, b) = scaled_fixture();
    // The 2.0x output reports a work area spilling onto both neighbours.
    fx.shared
        .work_areas
        .lock()
        .unwrap()
        .insert(SCREEN_B, rect(900, 0, 1200, 800));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();

    for (output, frame) in [(a, rect(0, 0, 1000, 800)), (b, rect(1000, 0, 1000, 800))] {
        let placements = fx
            .session
            .state()
            .placements_for_output(output)
            .expect("placements");
        assert!(!placements.is_empty());
        for placement in placements {
            assert_eq!(
                placement.frame.intersection(frame),
                Some(placement.frame),
                "{placement:?} leaves {frame:?}"
            );
        }
    }
}
