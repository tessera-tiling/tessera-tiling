// SPDX-License-Identifier: GPL-3.0-or-later
//! Live X11 RandR geometry tests for the private Xorg dummy harness
//! (the `x11-dummy` live session). Ignored by default; they require
//! `TESSERA_X11_DUMMY_HARNESS=1` and a live xfwm4 on DISPLAY.
//!
//! Not covered: output rotation and fractional scale (dummy driver rejects both).
//! Not covered: EDID-based output identity. The dummy outputs have no EDID, so
//! their `OutputId` comes from the connector name alone.

#![cfg(target_os = "linux")]

use crate::common;

use common::live_window::LiveWindow;
use common::{PRIMARY, SECONDARY, snapshot, xrandr};

use std::collections::BTreeMap;
use std::thread::sleep;
use std::time::Duration;

use tessera_backend::WindowId;
use tessera_backend::operation::OperationResult;
use tessera_backend::{BackendEvent, BackendSession, OutputId, OutputInfo};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConfigureNotifyEvent, ConnectionExt as _, EventMask};

const CYCLES: usize = 100;
const DUMMY_DEADLINE: Duration = Duration::from_secs(10);

fn connected(session: &BackendSession) -> Vec<OutputInfo> {
    let all = session
        .output_enumeration()
        .expect("Xfwm4Session must expose OutputEnumeration")
        .outputs()
        .expect("enumerate outputs");
    all.into_iter().filter(|info| info.connected).collect()
}

fn wait_for(session: &BackendSession, what: &str, mut ready: impl FnMut() -> bool) {
    common::wait_until(
        what,
        DUMMY_DEADLINE,
        || {
            // Pump session events so RandR changes reach the output cache.
            session.tick().expect("pump session events");
            ready()
        },
        |ready| *ready,
    );
}

fn frames_disjoint(a: Rect, b: Rect) -> bool {
    a.intersection(b).is_none()
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn two_outputs_have_distinct_stable_ids_and_disjoint_frames() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let session = common::open_registry_session();

    let first = snapshot(&session);
    common::require_outputs(&first.keys().collect::<Vec<_>>(), 2);
    let (primary_id, primary_frame) = first[PRIMARY];
    let (secondary_id, secondary_frame) = first[SECONDARY];
    assert_ne!(primary_id, secondary_id, "distinct OutputIds required");
    assert!(
        frames_disjoint(primary_frame, secondary_frame),
        "{PRIMARY} {primary_frame:?} and {SECONDARY} {secondary_frame:?} must not overlap"
    );

    // A fresh session starts with a cold monitor cache, so this compares with
    // a full RandR query rather than the first snapshot's cache.
    let fresh = snapshot(&common::open_registry_session());
    assert_eq!(first, fresh, "IDs and frames must match a fresh session");
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn randr_read_reports_both_outputs_with_programmed_geometry() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let frame = |x| Rect::new(x, 0, 1920, 1080).expect("non-empty rect");

    // Harness default: secondary to the right of the primary at the origin.
    let shot = snapshot(&session);
    assert_eq!(shot.len(), 2, "exactly two connected outputs: {shot:?}");
    assert_eq!(shot[PRIMARY].1, frame(0));
    assert_eq!(shot[SECONDARY].1, frame(1920));

    // Secondary left of the primary: the primary now sits at a non-zero origin
    // (a negative CRTC x is refused by the server, so xrandr shifts the layout).
    xrandr(&[
        "--output",
        SECONDARY,
        "--mode",
        common::DUMMY_MODE,
        "--left-of",
        PRIMARY,
    ]);
    wait_for(&session, "secondary left of primary", || {
        snapshot(&session).get(PRIMARY).map(|o| o.1) == Some(frame(1920))
    });
    let shot = snapshot(&session);
    assert_eq!(shot[SECONDARY].1, frame(0));
    assert_eq!(shot[PRIMARY].1, frame(1920));
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn hotplug_mid_session_removes_and_restores_secondary_output() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let before = snapshot(&session);
    assert!(before.contains_key(SECONDARY));

    xrandr(&["--output", SECONDARY, "--off"]);
    wait_for(&session, "secondary output to disappear", || {
        !snapshot(&session).contains_key(SECONDARY)
    });
    assert!(
        snapshot(&session).contains_key(PRIMARY),
        "primary must survive unplug"
    );

    xrandr(&[
        "--output",
        SECONDARY,
        "--mode",
        common::DUMMY_MODE,
        "--right-of",
        PRIMARY,
    ]);
    wait_for(
        &session,
        "secondary output back with its OutputId and frame",
        || snapshot(&session) == before,
    );
    let restored = snapshot(&session);
    assert_eq!(restored, before, "hotplug changed OutputIds or frames");
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn hundred_reconfigure_cycles_keep_ids_and_frames_stable() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let baseline = snapshot(&session);
    common::require_outputs(&baseline.keys().collect::<Vec<_>>(), 2);
    let (px, py) = (baseline[PRIMARY].1.x(), baseline[PRIMARY].1.y());
    let pw = i32::try_from(baseline[PRIMARY].1.width()).expect("width fits i32");
    let ph = i32::try_from(baseline[PRIMARY].1.height()).expect("height fits i32");
    let (sw, sh) = (
        baseline[SECONDARY].1.width(),
        baseline[SECONDARY].1.height(),
    );

    for cycle in 0..CYCLES {
        // Alternate the secondary between right-of and below the primary.
        let placement = if cycle % 2 == 0 {
            "--right-of"
        } else {
            "--below"
        };
        xrandr(&[
            "--output",
            SECONDARY,
            "--mode",
            common::DUMMY_MODE,
            placement,
            PRIMARY,
        ]);
        let (want_x, want_y) = if placement == "--right-of" {
            (px + pw, py)
        } else {
            (px, py + ph)
        };
        let expected = Rect::new(want_x, want_y, sw, sh).expect("non-empty frame");
        wait_for(&session, &format!("cycle {cycle} layout to settle"), || {
            snapshot(&session)
                .get(SECONDARY)
                .is_some_and(|(_, frame)| *frame == expected)
        });

        let now = snapshot(&session);
        let ids: BTreeMap<_, _> = now.iter().map(|(n, (id, _))| (n.clone(), *id)).collect();
        let base_ids: BTreeMap<_, _> = baseline
            .iter()
            .map(|(n, (id, _))| (n.clone(), *id))
            .collect();
        assert_eq!(ids, base_ids, "OutputIds drifted at cycle {cycle}");
        assert_eq!(
            now[PRIMARY].1, baseline[PRIMARY].1,
            "primary frame drifted at cycle {cycle}"
        );
        assert_eq!(
            now[SECONDARY].1, expected,
            "secondary frame drifted at cycle {cycle}"
        );
        assert!(
            frames_disjoint(now[PRIMARY].1, now[SECONDARY].1),
            "cycle {cycle}: frames overlap"
        );
    }

    // Back to the starting layout: the final state must equal the baseline.
    xrandr(&[
        "--output",
        SECONDARY,
        "--mode",
        common::DUMMY_MODE,
        "--right-of",
        PRIMARY,
    ]);
    wait_for(&session, "layout to return to the baseline", || {
        snapshot(&session) == baseline
    });
    assert_eq!(
        snapshot(&session),
        baseline,
        "final state drifted from the baseline"
    );
}

fn window_state(session: &BackendSession, id: WindowId) -> Option<(Option<OutputId>, Rect)> {
    let snapshot = session.snapshot().expect("session snapshot");
    snapshot.window(id).map(|w| (w.output, w.frame))
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn live_window_survives_secondary_hotplug_with_its_frame_and_output() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let outputs = snapshot(&session);
    common::require_outputs(&outputs.keys().collect::<Vec<_>>(), 2);
    let primary_id = outputs[PRIMARY].0;

    let fixture = LiveWindow::builder(b"tessera-hotplug-live-window")
        .at(100, 100)
        .no_min_size()
        .map();
    let id = fixture.id();
    common::wait_for_window_in_snapshot(session.driver(), id);
    let target = Rect::new(200, 200, 400, 300).expect("non-empty rect");
    session
        .driver()
        .geometry_request()
        .expect("geometry_request facet")
        .request(id, target)
        .expect("geometry request");
    wait_for(&session, "window to settle on the primary", || {
        window_state(&session, id) == Some((Some(primary_id), target))
    });

    xrandr(&["--output", SECONDARY, "--off"]);
    wait_for(&session, "secondary output to disappear", || {
        !snapshot(&session).contains_key(SECONDARY)
    });
    assert_eq!(
        window_state(&session, id),
        Some((Some(primary_id), target)),
        "a window on the primary must survive the secondary's unplug unchanged"
    );

    xrandr(&[
        "--output",
        SECONDARY,
        "--mode",
        common::DUMMY_MODE,
        "--right-of",
        PRIMARY,
    ]);
    wait_for(&session, "secondary output to come back", || {
        snapshot(&session).contains_key(SECONDARY)
    });
    assert_eq!(
        window_state(&session, id),
        Some((Some(primary_id), target)),
        "a window on the primary must survive the secondary's replug unchanged"
    );
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn hundred_window_relocations_across_outputs_land_exactly_without_drift() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let outputs = snapshot(&session);
    common::require_outputs(&outputs.keys().collect::<Vec<_>>(), 2);
    let (primary_id, secondary_id) = (outputs[PRIMARY].0, outputs[SECONDARY].0);
    let (pf, sf) = (outputs[PRIMARY].1, outputs[SECONDARY].1);

    let fixture = LiveWindow::builder(b"tessera-relocation-drift")
        .at(100, 100)
        .no_min_size()
        .map();
    let id = fixture.id();
    common::wait_for_window_in_snapshot(session.driver(), id);
    let facet = session
        .driver()
        .geometry_request()
        .expect("geometry_request facet");

    for cycle in 0..CYCLES {
        // Alternate outputs; the offset changes every cycle so a rounding
        // error that accumulates cannot cancel out.
        let (output, frame) = if cycle % 2 == 0 {
            (primary_id, pf)
        } else {
            (secondary_id, sf)
        };
        let step = i32::try_from(cycle % 50).expect("step fits i32") * 7;
        let target =
            Rect::new(frame.x() + 40 + step, frame.y() + 40 + step, 400, 300).expect("rect");
        let result = facet.request(id, target).expect("geometry request");
        // The facet does not wait for xfwm4: the order is pending (or already
        // satisfied); the window's real state decides below.
        assert!(
            matches!(
                result,
                OperationResult::Applied { .. } | OperationResult::PendingConfirmation { .. }
            ),
            "cycle {cycle}: relocation to {target:?} was not accepted, got {result:?}"
        );
        wait_for(
            &session,
            &format!("cycle {cycle} window on its output"),
            || window_state(&session, id) == Some((Some(output), target)),
        );
    }
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn swapping_positions_and_moving_primary_keep_output_ids() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let baseline = connected(&session);
    common::require_outputs(&baseline.iter().map(|o| &o.name).collect::<Vec<_>>(), 2);
    let ids: BTreeMap<String, OutputId> = baseline
        .iter()
        .map(|info| (info.name.clone(), info.output))
        .collect();
    let frame = |x| Rect::new(x, 0, 1920, 1080).expect("non-empty rect");

    // Reorder: swap the two positions. The list follows the spatial order and
    // every OutputId stays bound to its connector.
    xrandr(&[
        "--output", SECONDARY, "--pos", "0x0", "--output", PRIMARY, "--pos", "1920x0",
    ]);
    wait_for(&session, "outputs to swap positions", || {
        snapshot(&session).get(PRIMARY).map(|o| o.1) == Some(frame(1920))
    });
    let swapped = connected(&session);
    assert_eq!(
        swapped.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
        [SECONDARY, PRIMARY],
        "the output list must follow the spatial order"
    );
    for info in &swapped {
        assert_eq!(info.output, ids[&info.name], "OutputId changed on reorder");
    }

    // Primary change: the flag moves to the other output, ids stay.
    xrandr(&["--output", SECONDARY, "--primary"]);
    wait_for(&session, "primary to move to the secondary", || {
        connected(&session)
            .iter()
            .any(|o| o.name == SECONDARY && o.primary)
    });
    let moved = connected(&session);
    assert_eq!(
        moved
            .iter()
            .filter(|o| o.primary)
            .map(|o| o.name.as_str())
            .collect::<Vec<_>>(),
        [SECONDARY],
        "exactly one primary output"
    );
    for info in &moved {
        assert_eq!(
            info.output, ids[&info.name],
            "OutputId changed on primary move"
        );
    }
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn mode_change_keeps_output_id_and_updates_frame() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let baseline = connected(&session);
    common::require_outputs(&baseline.iter().map(|o| &o.name).collect::<Vec<_>>(), 2);
    let id_before = baseline
        .iter()
        .find(|o| o.name == SECONDARY)
        .map(|o| o.output)
        .expect("secondary output");

    xrandr(&["--output", SECONDARY, "--mode", "T1280"]);
    wait_for(&session, "secondary frame to shrink to 1280x720", || {
        snapshot(&session).get(SECONDARY).map(|o| o.1)
            == Some(Rect::new(1920, 0, 1280, 720).expect("non-empty rect"))
    });

    let changed = connected(&session);
    let after = changed
        .iter()
        .find(|o| o.name == SECONDARY)
        .expect("secondary output after mode change");
    assert_eq!(after.output, id_before, "OutputId changed on mode change");
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn raw_set_crtc_config_with_negative_origin_is_refused() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::{self, ConnectionExt as _, Rotation};

    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let (conn, screen_num) = x11rb::connect(None).expect("connect to harness display");
    let root = conn.setup().roots[screen_num].root;
    let resources = conn
        .randr_get_screen_resources_current(root)
        .expect("send GetScreenResourcesCurrent")
        .reply()
        .expect("GetScreenResourcesCurrent");
    let secondary = resources
        .outputs
        .iter()
        .copied()
        .find(|&output| {
            let info = conn
                .randr_get_output_info(output, resources.config_timestamp)
                .expect("send GetOutputInfo")
                .reply()
                .expect("GetOutputInfo");
            info.name == SECONDARY.as_bytes()
        })
        .expect("secondary output");
    let output_info = conn
        .randr_get_output_info(secondary, resources.config_timestamp)
        .expect("send GetOutputInfo")
        .reply()
        .expect("GetOutputInfo");
    let crtc = conn
        .randr_get_crtc_info(output_info.crtc, resources.config_timestamp)
        .expect("send GetCrtcInfo")
        .reply()
        .expect("GetCrtcInfo");
    let before = snapshot(&session);
    let reply = conn
        .randr_set_crtc_config(
            output_info.crtc,
            x11rb::CURRENT_TIME,
            resources.config_timestamp,
            -200,
            0,
            crtc.mode,
            Rotation::ROTATE0,
            &[secondary],
        )
        .expect("send SetCrtcConfig")
        .reply()
        .expect("SetCrtcConfig reply");
    let after_crtc = conn
        .randr_get_crtc_info(output_info.crtc, x11rb::CURRENT_TIME)
        .expect("send GetCrtcInfo")
        .reply()
        .expect("GetCrtcInfo after set");
    // Negative wait: the server answered FAILED; give a late (wrong) change time to show before asserting nothing moved.
    sleep(Duration::from_millis(500));
    // The protocol carries INT16 origins; the server refuses x<0 rather than normalizing it.
    assert_eq!(reply.status, randr::SetConfig::FAILED);
    assert_eq!((after_crtc.x, after_crtc.y), (crtc.x, crtc.y));
    // A new session reads the server; the cache `before` filled would answer from memory.
    assert_eq!(snapshot(&common::open_registry_session()), before);
}

/// Asserts that every output-geometry read refuses `output` as not connected.
fn assert_output_refused(session: &BackendSession, output: OutputId, when: &str) {
    let geometry = session
        .output_geometry()
        .expect("Xfwm4Session must expose OutputGeometry");
    let refused = Some(tessera_backend::unknown_output(output));
    assert_eq!(
        geometry.work_area(output).err(),
        refused,
        "{when}: work_area"
    );
    assert_eq!(geometry.scale(output).err(), refused, "{when}: scale");
    assert_eq!(geometry.rotation(output).err(), refused, "{when}: rotation");
    assert_eq!(
        geometry.coordinate_space(output).err(),
        refused,
        "{when}: coordinate_space"
    );
}

/// Whether the next tick of `session` reports an output change.
fn tick_reports_outputs_changed(session: &BackendSession) -> bool {
    session
        .tick()
        .expect("pump session events")
        .events
        .iter()
        .any(|event| matches!(event, BackendEvent::OutputsChanged))
}

/// Sends the root the `ConfigureNotify` of the screen size it had before an
/// unplug: a delayed event of the old generation. The server does not deliver
/// a RandR `ScreenChangeNotify` that a client sends, so the core event stands in.
fn send_old_root_configure(old_root: Rect) {
    let (connection, screen) = common::connect();
    let root = connection.setup().roots[screen].root;
    let configure = ConfigureNotifyEvent {
        response_type: x11rb::protocol::xproto::CONFIGURE_NOTIFY_EVENT,
        sequence: 0,
        event: root,
        window: root,
        above_sibling: x11rb::NONE,
        x: 0,
        y: 0,
        width: u16::try_from(old_root.width()).expect("root width fits u16"),
        height: u16::try_from(old_root.height()).expect("root height fits u16"),
        border_width: 0,
        override_redirect: false,
    };
    connection
        .send_event(false, root, EventMask::STRUCTURE_NOTIFY, configure)
        .expect("send the old root configure")
        .check()
        .expect("the server accepts the old root configure");
    connection.flush().expect("flush");
}

/// The X server accepts any `config_timestamp` and never counts generations,
/// so a stale event or id must be refused by what the session reads back.
#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn an_unplugged_output_id_is_refused_and_a_late_old_generation_event_does_not_revive_it() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let _restore = common::restore_dummy_layout();
    let session = common::open_registry_session();
    let before = snapshot(&session);
    common::require_outputs(&before.keys().collect::<Vec<_>>(), 2);
    let (primary_id, secondary_id) = (before[PRIMARY].0, before[SECONDARY].0);
    let old_root = Rect::bounding_box(before.values().map(|(_, frame)| *frame))
        .expect("two outputs have a bounding box");

    xrandr(&["--output", SECONDARY, "--off"]);
    wait_for(&session, "secondary output to disappear", || {
        !snapshot(&session).contains_key(SECONDARY)
    });
    let unplugged = snapshot(&session);
    assert_output_refused(&session, secondary_id, "after unplug");
    let geometry = session
        .output_geometry()
        .expect("Xfwm4Session must expose OutputGeometry");
    assert_eq!(
        geometry.work_area(primary_id),
        Ok(before[PRIMARY].1),
        "the primary keeps its id and work area"
    );

    common::wait_until(
        "the unplug's RandR events to drain",
        common::DEADLINE,
        || tick_reports_outputs_changed(&session),
        |changed| !*changed,
    );
    send_old_root_configure(old_root);
    common::wait_until(
        "the late old-generation event to reach the session",
        common::DEADLINE,
        || tick_reports_outputs_changed(&session),
        |changed| *changed,
    );
    assert_eq!(
        snapshot(&session),
        unplugged,
        "a late event of the old generation brought back the old outputs"
    );
    assert_output_refused(
        &session,
        secondary_id,
        "after the late old-generation event",
    );

    xrandr(&[
        "--output",
        SECONDARY,
        "--mode",
        common::DUMMY_MODE,
        "--right-of",
        PRIMARY,
    ]);
    wait_for(&session, "secondary output back", || {
        snapshot(&session) == before
    });
    assert_eq!(
        geometry.work_area(secondary_id),
        Ok(before[SECONDARY].1),
        "the replugged output answers under its old id again"
    );
}
