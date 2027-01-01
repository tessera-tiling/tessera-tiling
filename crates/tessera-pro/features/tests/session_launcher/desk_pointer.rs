// SPDX-License-Identifier: Elastic-2.0
//! macOS, live: the real pointer on a tiled window of the test. A double click on the title bar
//! zooms the window and Tessera puts it back into its tile; the drag of an edge and of a corner
//! changes the layout.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tessera_backend_macos::client::AxClient;
use tessera_core::geometry::Rect;

use super::{Desk, STEP, beside};

/// How long the session waits between two ticks while the pointer works.
const BRIEF: Duration = Duration::from_millis(10);

/// The gestures: `double x y` and `drag x y to-x to-y`, in points of the screen.
const SCRIPT: &str = "function run(argv) {
    ObjC.import('CoreGraphics');
    var [x, y, toX, toY] = argv.slice(1).map(Number);
    function post(type, x, y, clicks) {
        var event = $.CGEventCreateMouseEvent($(), type, { x: x, y: y }, $.kCGMouseButtonLeft);
        $.CGEventSetIntegerValueField(event, $.kCGMouseEventClickState, clicks);
        $.CGEventPost($.kCGHIDEventTap, event);
        delay(0.03);
    }
    post($.kCGEventMouseMoved, x, y, 0);
    if (argv[0] === 'double') {
        [1, 2].forEach(function (click) {
            post($.kCGEventLeftMouseDown, x, y, click);
            post($.kCGEventLeftMouseUp, x, y, click);
        });
        return;
    }
    post($.kCGEventLeftMouseDown, x, y, 1);
    for (var step = 1; step <= 10; step++) {
        post($.kCGEventLeftMouseDragged, x + (toX - x) * step / 10, y + (toY - y) * step / 10, 1);
    }
    post($.kCGEventLeftMouseUp, toX, toY, 1);
}";

/// Posts one gesture from a child, so that the session ticks meanwhile.
fn gesture(name: &str, points: &[i32]) -> Child {
    Command::new("osascript")
        .args(["-l", "JavaScript", "-e", SCRIPT, name])
        .args(points.iter().map(ToString::to_string))
        .stdout(Stdio::null())
        .spawn()
        .expect("the gesture starts")
}

/// Ticks the session until `gesture` is over and `seen` was true for the places of the windows.
fn until_seen(desk: &mut Desk, mut gesture: Child, what: &str, seen: impl Fn(&[Rect]) -> bool) {
    let deadline = Instant::now() + STEP;
    let mut done = false;
    loop {
        crate::window_sessions_live::wait_for_session(&desk.app, BRIEF);
        desk.app
            .handle(tessera_app::wiring::Input::Tick)
            .result
            .expect("a tick");
        done |= seen(&desk.frames());
        if done && let Some(status) = gesture.try_wait().expect("the gesture") {
            assert!(status.success(), "{what}: {status}");
            return;
        }
        assert!(Instant::now() < deadline, "{what}: {:?}", desk.frames());
    }
}

/// Whether a double click on a title bar zooms a window on this Mac.
fn double_click_zooms() -> bool {
    let answer = Command::new("defaults")
        .args(["read", "-g", "AppleActionOnDoubleClick"])
        .output()
        .expect("defaults runs");
    // Without the setting macOS zooms.
    !answer.status.success()
        || matches!(
            String::from_utf8_lossy(&answer.stdout).trim(),
            "Maximize" | "Fill"
        )
}

pub(super) fn run() {
    const CASE: &str = "desk_live::pointer";
    tessera_backend_test_support::live_session::needs_disposable_desktop(CASE);
    if !double_click_zooms() {
        return tessera_ui_test_support::test_support::test_env::unrun(
            CASE,
            "AppleActionOnDoubleClick",
            "a double click on a title bar does not zoom on this Mac",
        );
    }
    let mut desk = Desk::open("layouts: [tall]\n", false);
    let placed = desk.settled("in their places", beside);
    let left = usize::from(placed[1].x() < placed[0].x());
    let right = 1 - left;
    let tile = placed[left];
    let (width, height) = (tile.width() as i32, tile.height() as i32);

    // The windows beside can stand over the tile.
    let id = desk.windows[left];
    desk.client
        .set_focused(id, true)
        .expect("the window comes to the front");
    let deadline = Instant::now() + STEP;
    while desk.client.app_focused_window_is(id) != Ok(true)
        || desk.client.app_frontmost(id) != Ok(true)
    {
        assert!(Instant::now() < deadline, "the window is not in front");
        desk.turn();
    }

    let click = gesture("double", &[tile.x() + width / 2, tile.y() + 10]);
    until_seen(&mut desk, click, "the double click zooms", |now| {
        now[left].width() > tile.width()
    });
    desk.settled("back in its tile, with the same ratio", |now| now == placed);

    let (edge, middle) = (tile.x() + width - 2, tile.y() + height / 2);
    let drag = gesture("drag", &[edge, middle, edge + 120, middle]);
    until_seen(&mut desk, drag, "the edge moves", |now| {
        now[left].width() > tile.width()
    });
    let wide = desk.settled("after the drag of the edge", |now| {
        now[left].width() > tile.width() && now[right].x() > placed[right].x()
    });

    let corner = (
        wide[left].x() + wide[left].width() as i32 - 2,
        wide[left].y() + wide[left].height() as i32 - 2,
    );
    let drag = gesture("drag", &[corner.0, corner.1, corner.0 - 160, corner.1 - 80]);
    until_seen(&mut desk, drag, "the corner moves", |now| {
        now[left].width() < wide[left].width()
    });
    desk.settled("after the drag of the corner", |now| {
        now[left].width() < wide[left].width()
            && now[left].height() == wide[left].height()
            && now[right].x() < wide[right].x()
    });
    desk.end();
}
