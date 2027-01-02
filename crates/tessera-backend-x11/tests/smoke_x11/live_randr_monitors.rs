// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live Xfwm4 RandR test: a screen mode change and a custom monitor reach the cached outputs.
//!
//! It needs the `all` profile of the live-session harness, which starts the private
//! Xvfb, Xfwm4 and D-Bus session the test drives. Run it only through the script:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11 live_randr_monitors::
//! ```
//!
//! Outside that profile each test prints `UNRUN` and returns without passing,
//! so no run touches the user's session.

use std::collections::BTreeMap;
use std::mem::DropGuard;
use std::process::Command;

use crate::common;

use common::{select_xfwm4, wait_for, xrandr_status};
use tessera_backend::BackendSession;
use tessera_core::geometry::{RationalScale, Rect, Rotation};
use x11rb::connection::Connection;
use x11rb::rust_connection::RustConnection;

/// A 1280x720 mode the screen-change test adds to the isolated server.
const TEST_MODE: &str = "1280x720_tessera";

/// The RandR mode id an output runs now. The restore must name the mode by
/// id: the XFCE container's mode is the custom `T1920`, not `1920x1080`.
fn current_mode_id(output_name: &str) -> String {
    use x11rb::protocol::randr::ConnectionExt as _;
    let (conn, screen) = RustConnection::connect(None).expect("connect to the X server");
    let root = conn.setup().roots[screen].root;
    let resources = conn
        .randr_get_screen_resources_current(root)
        .expect("request screen resources")
        .reply()
        .expect("screen resources");
    for output in resources.outputs {
        let info = conn
            .randr_get_output_info(output, resources.config_timestamp)
            .expect("request output info")
            .reply()
            .expect("output info");
        if info.name != output_name.as_bytes() {
            continue;
        }
        let crtc = conn
            .randr_get_crtc_info(info.crtc, resources.config_timestamp)
            .expect("request crtc info")
            .reply()
            .expect("crtc info");
        return format!("0x{:x}", crtc.mode);
    }
    panic!("the RandR output {output_name:?} is gone");
}

/// Puts the original mode back and removes the test mode on drop, even when
/// the screen-change test fails.
fn restore_screen_mode(
    output: String,
    original: String,
) -> DropGuard<(String, String), impl FnOnce((String, String))> {
    DropGuard::new((output, original), |(output, original)| {
        xrandr_status(&["--output", &output, "--mode", &original]);
        xrandr_status(&["--delmode", &output, TEST_MODE]);
        xrandr_status(&["--rmmode", TEST_MODE]);
    })
}

fn first_output(session: &BackendSession) -> tessera_backend::OutputInfo {
    session
        .tick()
        .expect("tick")
        .snapshot
        .expect("a delivered tick has its inventory")
        .outputs
        .first()
        .cloned()
        .expect("the X server exposes a RandR output")
}

/// Needs the `all` profile of the live-session harness: the private display with xfwm4.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_live_screen_change_updates_the_outputs() {
    if !common::require_profile("live_randr_monitors", &["all"]) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    let before = first_output(&session);
    let frame = before.frame.expect("the output is active");
    // The outputs are cached between ticks; a tick without a change keeps them.
    assert_eq!(first_output(&session), before);

    assert!(
        xrandr_status(&[
            "--newmode",
            TEST_MODE,
            "74.25",
            "1280",
            "1390",
            "1430",
            "1650",
            "720",
            "725",
            "730",
            "750",
            "+hsync",
            "+vsync",
        ])
        .success(),
        "xrandr --newmode failed"
    );
    let restore = restore_screen_mode(before.name.clone(), current_mode_id(&before.name));
    // The automatic RandR monitor of an output carries the output's name.
    assert!(
        xrandr_status(&["--addmode", &before.name, TEST_MODE]).success(),
        "xrandr --addmode failed: {:?} must be the automatic monitor of a RandR output",
        before.name
    );
    assert!(xrandr_status(&["--output", &before.name, "--mode", TEST_MODE]).success());
    let changed = Rect::new(frame.x(), frame.y(), 1280, 720);
    assert!(
        wait_for(common::DEADLINE, || first_output(&session).frame == changed),
        "the snapshot after the RandR change still reports {:?}",
        first_output(&session).frame
    );

    // Restoring the mode is a second change, and it reaches the snapshot too.
    drop(restore);
    assert!(
        wait_for(common::DEADLINE, || first_output(&session).frame
            == before.frame),
        "the snapshot after restoring the mode still reports {:?}",
        first_output(&session).frame
    );
}

// ---- RandR custom monitors reach the cached outputs --------------------------

const CUSTOM_MONITOR: &str = "tessera-custom";

/// Deletes the custom monitor on drop, even when the test fails.
fn delete_custom_monitor() -> DropGuard<(), impl FnOnce(())> {
    DropGuard::new((), |()| {
        xrandr_status(&["--delmonitor", CUSTOM_MONITOR]);
    })
}

fn all_outputs(session: &BackendSession) -> Vec<tessera_backend::OutputInfo> {
    session
        .tick()
        .expect("tick")
        .snapshot
        .expect("a delivered tick has its inventory")
        .outputs
}

/// `--setmonitor` and `--delmonitor` send no RandR event: xserver 21.1
/// `randr/rrmonitor.c:712-714` and `:739-741` call only `RRSendConfigNotify`,
/// a core `ConfigureNotify` on the root window. The cached outputs must still
/// follow, so a long-lived session matches a fresh one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_live_custom_monitor_change_updates_the_cached_outputs() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    let before = all_outputs(&session);
    // The outputs are cached between ticks; a tick without a change keeps them.
    assert_eq!(all_outputs(&session), before);

    let _restore = delete_custom_monitor();
    assert!(
        xrandr_status(&[
            "--setmonitor",
            CUSTOM_MONITOR,
            "640/169x360/95+10+10",
            "none"
        ])
        .success(),
        "xrandr --setmonitor failed"
    );
    assert!(
        wait_for(common::DEADLINE, || all_outputs(&session)
            .iter()
            .any(|output| output.name == CUSTOM_MONITOR)),
        "the long-lived session never saw the custom monitor: {:?}",
        all_outputs(&session)
    );
    let fresh = all_outputs(&select_xfwm4());
    assert_eq!(
        all_outputs(&session),
        fresh,
        "a long-lived session must match a fresh one"
    );

    assert!(
        xrandr_status(&["--delmonitor", CUSTOM_MONITOR]).success(),
        "xrandr --delmonitor failed"
    );
    assert!(
        wait_for(common::DEADLINE, || all_outputs(&session) == before),
        "the long-lived session still reports {:?} after --delmonitor",
        all_outputs(&session)
    );
    assert_eq!(all_outputs(&session), all_outputs(&select_xfwm4()));
}

// ---- Physical monitors and logical tiles ---------------------------------------

/// The monitors as `xrandr --listmonitors` reports them, in server pixels: a
/// source independent of the session's RandR reads.
fn physical_monitors() -> BTreeMap<String, Rect> {
    let listed = Command::new("xrandr")
        .arg("--listmonitors")
        .output()
        .expect("spawn xrandr");
    assert!(listed.status.success(), "xrandr --listmonitors failed");
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .skip(1)
        .map(|line| {
            // ` 0: +*DUMMY0 1920/508x1080/286+0+0  DUMMY0`
            let mut fields = line.split_whitespace().skip(1);
            let name = fields.next().expect("monitor name");
            let geometry = fields.next().expect("monitor geometry");
            let parts: Vec<&str> = geometry.split(['/', 'x', '+']).collect();
            let [width, _, height, _, x, y] = parts[..] else {
                panic!("unexpected monitor geometry {geometry:?}");
            };
            let offset = |text: &str| text.parse::<i32>().expect("monitor offset");
            let size = |text: &str| text.parse::<u32>().expect("monitor size");
            let rect = Rect::new(offset(x), offset(y), size(width), size(height))
                .expect("a listed monitor is not empty");
            (name.trim_start_matches(['+', '*']).to_owned(), rect)
        })
        .collect()
}

const TILE_COLUMNS: u32 = 7;
const TILE_ROWS: u32 = 5;

/// `area` cut into a grid whose cells do not all have the same size.
fn tiles(area: Rect) -> Vec<Rect> {
    let edge = |start: i32, length: u32, index: u32, count: u32| {
        start + i32::try_from(length * index / count).expect("edge fits i32")
    };
    let mut tiles = Vec::new();
    for row in 0..TILE_ROWS {
        for column in 0..TILE_COLUMNS {
            let left = edge(area.x(), area.width(), column, TILE_COLUMNS);
            let right = edge(area.x(), area.width(), column + 1, TILE_COLUMNS);
            let top = edge(area.y(), area.height(), row, TILE_ROWS);
            let bottom = edge(area.y(), area.height(), row + 1, TILE_ROWS);
            tiles.push(
                Rect::new(
                    left,
                    top,
                    u32::try_from(right - left).expect("ordered edges"),
                    u32::try_from(bottom - top).expect("ordered edges"),
                )
                .expect("a tile is not empty"),
            );
        }
    }
    tiles
}

/// Each output's logical frame is its physical monitor, and a grid of logical
/// tiles lands on the monitor's pixels with at most 1 pixel of error per edge.
/// Runs in the `all` profile (one Xvfb output) and in `x11-dummy` (two outputs,
/// the second at a non-zero origin).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn logical_tiles_land_on_the_physical_monitor_within_one_pixel() {
    if !common::require_profile(
        "logical_tiles_land_on_the_physical_monitor_within_one_pixel",
        &["all", "x11-dummy"],
    ) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    let geometry = session
        .output_geometry()
        .expect("Xfwm4Session must expose OutputGeometry");
    let physical = physical_monitors();
    let outputs: Vec<_> = all_outputs(&session)
        .into_iter()
        .filter(|output| output.connected)
        .collect();
    assert_eq!(
        outputs.len(),
        physical.len(),
        "one output per monitor: {outputs:?} against {physical:?}"
    );

    for output in outputs {
        let name = output.connector.as_ref().expect("the port");
        let monitor = physical[name];
        assert_eq!(output.frame, Some(monitor), "{name}: logical frame");
        let work = geometry.work_area(output.output).expect("read work area");
        let space = geometry
            .coordinate_space(output.output)
            .expect("read coordinate space")
            .expect("X11 reports a coordinate space");
        assert_eq!(space.scale(), RationalScale::ONE, "{name}: scale");
        assert_eq!(space.rotation(), Some(Rotation::Normal), "{name}: rotation");
        assert_eq!(space.bounds(), Some(work), "{name}: bounds");

        for tile in tiles(work) {
            let native = space.to_local_rect(tile).expect("to native");
            let origin = space.origin();
            let landed = Rect::new(
                origin.x + native.x(),
                origin.y + native.y(),
                native.width(),
                native.height(),
            )
            .expect("a native tile is not empty");
            let edges = |rect: Rect| {
                [
                    i64::from(rect.x()),
                    i64::from(rect.y()),
                    i64::from(rect.x()) + i64::from(rect.width()),
                    i64::from(rect.y()) + i64::from(rect.height()),
                ]
            };
            for (landed_edge, logical_edge) in edges(landed).into_iter().zip(edges(tile)) {
                assert!(
                    (landed_edge - logical_edge).abs() <= 1,
                    "{name}: tile {tile:?} landed on {landed:?}"
                );
            }
            assert_eq!(
                landed.intersection(monitor),
                Some(landed),
                "{name}: tile {tile:?} left the monitor {monitor:?}"
            );
            assert_eq!(
                space.to_global_rect(native),
                Ok(tile),
                "{name}: the tile drifted on its way back"
            );
        }
    }
}
