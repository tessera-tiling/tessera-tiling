// SPDX-License-Identifier: GPL-3.0-or-later
//! Live X11 contract tests for multi-output RandR enumeration (`OutputEnumeration::outputs`),
//! `OutputId` stability across repeated queries, and per-output `OutputGeometry::work_area`
//! containment and `_NET_WM_STRUT_PARTIAL` dock inset handling.

#![cfg(target_os = "linux")]

use crate::common;

use std::collections::HashSet;

use tessera_backend::{BackendSession, OutputId, OutputInfo};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt};

use common::live_window::{LiveWindow, set_cardinals};

fn open_xfwm4_session() -> BackendSession {
    let registry = tessera_backend_x11::registry();
    assert_eq!(registry.ids(), vec![tessera_backend_x11::XFWM4_SLUG]);
    registry
        .select(None)
        .unwrap_or_else(|error| panic!("live Xfwm4 session required on DISPLAY: {error}"))
}

fn assert_contained_in_frame(work_area: Rect, frame: Rect, context: &str) {
    assert!(
        work_area.width() > 0 && work_area.height() > 0,
        "{context}: work_area must be non-empty, got {work_area:?}"
    );
    assert_eq!(
        work_area.intersection(frame),
        Some(work_area),
        "{context}: work_area {work_area:?} must be contained within output frame {frame:?}"
    );
}

fn frames_disjoint(a: Rect, b: Rect) -> bool {
    a.intersection(b).is_none()
}

/// A dock client window that publishes `_NET_WM_WINDOW_TYPE_DOCK` and
/// `_NET_WM_STRUT_PARTIAL`; dropping it destroys the window so shared displays
/// remain clean.
fn live_dock(frame: Rect, strut_partial: [u32; 12], title: &str) -> LiveWindow {
    LiveWindow::builder(title.as_bytes())
        .at(
            i16::try_from(frame.x()).expect("dock x fits i16"),
            i16::try_from(frame.y()).expect("dock y fits i16"),
        )
        .size(
            u16::try_from(frame.width()).expect("dock width fits u16"),
            u16::try_from(frame.height()).expect("dock height fits u16"),
        )
        .dock(strut_partial)
        .map()
}

fn resize_height(dock: &LiveWindow, height: u32) {
    dock.connection
        .configure_window(dock.window, &ConfigureWindowAux::new().height(height))
        .expect("configure dock height");
    dock.connection.flush().expect("flush dock configure");
}

/// Needs the RandR dummy harness: run through the `x11-dummy` live session.
#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4: run with the x11-dummy live session cargo test ... -- --ignored"]
fn output_enumeration_reports_connected_outputs_with_stable_opaque_ids_and_non_empty_frames() {
    if !common::require_dummy_harness() {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = open_xfwm4_session();

    let enumeration = session
        .output_enumeration()
        .expect("Xfwm4Session must expose OutputEnumeration");
    let geometry = session
        .output_geometry()
        .expect("Xfwm4Session must expose OutputGeometry");

    let first_outputs = enumeration.outputs().expect("enumerate outputs");
    common::require_outputs(&first_outputs, 2);

    let mut seen_ids = HashSet::with_capacity(first_outputs.len());
    for info in &first_outputs {
        assert!(
            info.connected,
            "OutputEnumeration::outputs must only report connected outputs: {info:?}"
        );
        assert!(
            !info.name.is_empty(),
            "connected output must have a non-empty name: {info:?}"
        );
        let frame = info
            .frame
            .expect("connected output must carry a non-empty frame");
        assert!(
            frame.width() > 0 && frame.height() > 0,
            "connected output frame must have positive dimensions: {info:?}"
        );
        assert!(
            seen_ids.insert(info.output),
            "each connected output must have a distinct opaque OutputId; duplicate in {first_outputs:?}"
        );

        let area = geometry
            .work_area(info.output)
            .expect("work_area for connected output");
        assert_contained_in_frame(area, frame, &info.name);
    }

    // Repeated queries on the same session, across ticks, and across a fresh
    // session must yield identical OutputInfo entries and opaque OutputIds.
    let second_outputs = enumeration
        .outputs()
        .expect("second output enumeration on same session");
    assert_eq!(second_outputs, first_outputs);

    let snapshot = session.snapshot().expect("session snapshot");
    assert_eq!(
        snapshot.outputs, first_outputs,
        "snapshot output list must match OutputEnumeration::outputs"
    );

    let ticked = session
        .tick()
        .expect("session tick")
        .snapshot
        .expect("tick snapshot");
    assert_eq!(
        ticked.outputs, first_outputs,
        "tick snapshot outputs must keep identical OutputIds and order"
    );

    let after_tick_outputs = enumeration
        .outputs()
        .expect("output enumeration after tick");
    assert_eq!(after_tick_outputs, first_outputs);

    let fresh_session = open_xfwm4_session();
    let fresh_outputs = fresh_session
        .output_enumeration()
        .expect("fresh OutputEnumeration")
        .outputs()
        .expect("fresh outputs");
    assert_eq!(
        fresh_outputs, first_outputs,
        "a freshly opened session must derive identical opaque OutputIds and frames"
    );

    // Unknown OutputId must be rejected cleanly by OutputGeometry.
    let bogus_id = OutputId::from_stable_key("connector:Bogus-Disconnected-99");
    assert!(
        !seen_ids.contains(&bogus_id),
        "bogus OutputId must not collide with connected outputs"
    );
    assert_eq!(
        geometry.work_area(bogus_id),
        Err(tessera_backend::unknown_output(bogus_id))
    );
}

/// Needs the RandR dummy harness: run through the `x11-dummy` live session.
#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4: run with the x11-dummy live session cargo test ... -- --ignored"]
fn work_area_is_contained_in_output_frame_and_reflects_per_output_dock_strut_partial_insets() {
    if !common::require_dummy_harness() {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = open_xfwm4_session();

    let outputs: Vec<OutputInfo> = session
        .output_enumeration()
        .expect("OutputEnumeration")
        .outputs()
        .expect("outputs");
    common::require_outputs(&outputs, 2);

    let baseline_areas: Vec<(OutputInfo, Rect, Rect)> = outputs
        .iter()
        .cloned()
        .map(|info| {
            let frame = info.frame.expect("connected output has frame");
            let area = session
                .output_geometry()
                .expect("OutputGeometry")
                .work_area(info.output)
                .expect("baseline work_area");
            assert_contained_in_frame(area, frame, &info.name);
            (info, frame, area)
        })
        .collect();

    // Pick two disjoint outputs so we can prove that a dock on target_a insets
    // target_a (and any enclosing full-screen monitor) without insetting disjoint target_b.
    let (idx_a, idx_b) = (0..baseline_areas.len())
        .flat_map(|i| ((i + 1)..baseline_areas.len()).map(move |j| (i, j)))
        .find(|&(i, j)| frames_disjoint(baseline_areas[i].1, baseline_areas[j].1))
        .unwrap_or_else(|| {
            panic!(
                "expected at least two spatially disjoint outputs on DISPLAY, saw {baseline_areas:?}"
            )
        });

    let (output_a, frame_a, baseline_a) = &baseline_areas[idx_a];
    let (output_b, frame_b, baseline_b) = &baseline_areas[idx_b];

    // Map a top dock on output_a reserving 44px from the top edge of output_a.
    let top_inset_1: u32 = 44;
    let dock_a_frame = Rect::new(frame_a.x(), frame_a.y(), frame_a.width(), top_inset_1)
        .expect("valid dock_a rect");
    let top_reserve_1 = u32::try_from(frame_a.y()).expect("non-negative frame_a.y") + top_inset_1;
    let start_x_a = u32::try_from(frame_a.x()).expect("non-negative frame_a.x");
    let end_x_a = start_x_a + frame_a.width() - 1;
    let strut_a_1 = [0, 0, top_reserve_1, 0, 0, 0, 0, 0, start_x_a, end_x_a, 0, 0];

    let expected_a_1 = Rect::new(
        baseline_a.x(),
        frame_a.y() + i32::try_from(top_inset_1).expect("fits i32"),
        baseline_a.width(),
        baseline_a.height() - top_inset_1,
    )
    .expect("expected_a_1 rect");

    {
        let dock_a = live_dock(dock_a_frame, strut_a_1, "tessera-contract-dock-a");

        let observed_a_1 = common::wait_until(
            "output_a work_area to reflect 44px top _NET_WM_STRUT_PARTIAL",
            common::DEADLINE,
            || {
                let _ = session.tick();
                session
                    .output_geometry()
                    .expect("OutputGeometry")
                    .work_area(output_a.output)
                    .expect("work_area for output_a")
            },
            |area| *area == expected_a_1,
        );
        assert_contained_in_frame(observed_a_1, *frame_a, &output_a.name);

        let observed_b_after_dock_a = session
            .output_geometry()
            .expect("OutputGeometry")
            .work_area(output_b.output)
            .expect("work_area for output_b");
        assert_contained_in_frame(observed_b_after_dock_a, *frame_b, &output_b.name);
        assert_eq!(
            observed_b_after_dock_a, *baseline_b,
            "disjoint output_b ({}) must not be inset by output_a's dock",
            output_b.name
        );

        // Update dock_a's _NET_WM_STRUT_PARTIAL to 76px and verify live update.
        let top_inset_2: u32 = 76;
        let top_reserve_2 =
            u32::try_from(frame_a.y()).expect("non-negative frame_a.y") + top_inset_2;
        let strut_a_2 = [0, 0, top_reserve_2, 0, 0, 0, 0, 0, start_x_a, end_x_a, 0, 0];
        resize_height(&dock_a, top_inset_2);
        set_cardinals(
            &dock_a.connection,
            dock_a.window,
            "_NET_WM_STRUT_PARTIAL",
            &strut_a_2,
        );
        dock_a
            .connection
            .flush()
            .expect("flush _NET_WM_STRUT_PARTIAL");

        let expected_a_2 = Rect::new(
            baseline_a.x(),
            frame_a.y() + i32::try_from(top_inset_2).expect("fits i32"),
            baseline_a.width(),
            baseline_a.height() - top_inset_2,
        )
        .expect("expected_a_2 rect");

        let observed_a_2 = common::wait_until(
            "output_a work_area to reflect updated 76px top _NET_WM_STRUT_PARTIAL",
            common::DEADLINE,
            || {
                let _ = session.tick();
                session
                    .output_geometry()
                    .expect("OutputGeometry")
                    .work_area(output_a.output)
                    .expect("work_area for output_a")
            },
            |area| *area == expected_a_2,
        );
        assert_contained_in_frame(observed_a_2, *frame_a, &output_a.name);

        // Also map an independent dock on output_b's top edge (52px) and verify both
        // disjoint outputs reflect their own dock struts simultaneously.
        let top_inset_b: u32 = 52;
        let dock_b_frame = Rect::new(frame_b.x(), frame_b.y(), frame_b.width(), top_inset_b)
            .expect("valid dock_b rect");
        let top_reserve_b =
            u32::try_from(frame_b.y()).expect("non-negative frame_b.y") + top_inset_b;
        let start_x_b = u32::try_from(frame_b.x()).expect("non-negative frame_b.x");
        let end_x_b = start_x_b + frame_b.width() - 1;
        let strut_b = [0, 0, top_reserve_b, 0, 0, 0, 0, 0, start_x_b, end_x_b, 0, 0];
        let _dock_b = live_dock(dock_b_frame, strut_b, "tessera-contract-dock-b");

        let expected_b = Rect::new(
            baseline_b.x(),
            frame_b.y() + i32::try_from(top_inset_b).expect("fits i32"),
            baseline_b.width(),
            baseline_b.height() - top_inset_b,
        )
        .expect("expected_b rect");

        let observed_b_inset = common::wait_until(
            "output_b work_area to reflect 52px top _NET_WM_STRUT_PARTIAL",
            common::DEADLINE,
            || {
                let _ = session.tick();
                session
                    .output_geometry()
                    .expect("OutputGeometry")
                    .work_area(output_b.output)
                    .expect("work_area for output_b")
            },
            |area| *area == expected_b,
        );
        assert_contained_in_frame(observed_b_inset, *frame_b, &output_b.name);

        // Every connected output's work_area must still be contained within its frame.
        for (info, frame, _) in &baseline_areas {
            let area = session
                .output_geometry()
                .expect("OutputGeometry")
                .work_area(info.output)
                .expect("work_area with active docks");
            assert_contained_in_frame(area, *frame, &info.name);
        }
    }

    // Once the docks are dropped, every output's work_area must return to baseline.
    for (info, frame, baseline) in &baseline_areas {
        let restored = common::wait_until(
            "output work_area to restore baseline after dock destruction",
            common::DEADLINE,
            || {
                let _ = session.tick();
                session
                    .output_geometry()
                    .expect("OutputGeometry")
                    .work_area(info.output)
                    .expect("work_area after dock drop")
            },
            |area| area == baseline,
        );
        assert_contained_in_frame(restored, *frame, &info.name);
    }
}
