// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;

use crate::common;
use crate::ui_plugin;

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn pointer(args: &[&str]) {
    let status = Command::new("xdotool")
        .args(args)
        .status()
        .expect("xdotool");
    assert!(status.success(), "xdotool {args:?}: {status}");
}

fn near(a: Rect, b: Rect) -> bool {
    (a.x() - b.x()).abs() <= 2
        && (a.y() - b.y()).abs() <= 2
        && a.width().abs_diff(b.width()) <= 2
        && a.height().abs_diff(b.height()) <= 2
}

fn drag(display: &str, from: (i32, i32), to: (i32, i32), held: impl Fn() -> bool) -> Instant {
    pointer(&["mousemove", &from.0.to_string(), &from.1.to_string()]);
    std::thread::sleep(Duration::from_millis(300));
    let mut button = common::x11_session::PointerButton::press(display);
    for step in 1..=20 {
        let x = from.0 + (to.0 - from.0) * step / 20;
        let y = from.1 + (to.1 - from.1) * step / 20;
        pointer(&["mousemove", &x.to_string(), &y.to_string()]);
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(held(), "window did not move during the held pointer drag");
    let released = Instant::now();
    button.release();
    released
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn drag_returns_to_cell_and_drop_over_window_swaps_cells() {
    if !common::test_env::require_profile("xfwm4_drag_retile_live", &["x11", "x11-dummy", "all"]) {
        return;
    }
    let display = std::env::var("DISPLAY").expect("test display");
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let windows: Vec<_> = ["retile-a", "retile-b"]
        .iter()
        .map(|title| {
            common::x11_session::map_titled_window(&display, title).expect("managed window")
        })
        .collect();
    common::x11_session::assert_only_windows(&conn, root, windows.iter().map(|w| w.id()));
    let read = || -> Vec<Rect> {
        windows
            .iter()
            .map(|window| {
                common::x11_session::read_visible_frame(&conn, root, window.id())
                    .expect("visible frame")
            })
            .collect()
    };
    let before = read();
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config/tessera");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("tessera.yml"),
        "tiling-enabled: true\nmouse-swaps-windows: true\nfloat-small-windows: false\n",
    )
    .unwrap();
    let log = std::fs::File::create(dir.path().join("tessera.log")).unwrap();
    let notify = std::os::unix::net::UnixDatagram::bind(dir.path().join("notify.sock")).unwrap();
    notify
        .set_read_timeout(Some(Duration::from_secs(120)))
        .unwrap();
    let _app = Daemon(
        Command::new(tessera_app_test_support::harness::cli::cli_test_binary().to_str().expect("UTF-8 executable path"))
            .arg("--autostart")
            .env("NOTIFY_SOCKET", dir.path().join("notify.sock"))
            .env(
                "TESSERA_UI_PLUGIN_DIR",
                ui_plugin::dir(env!("CARGO_TARGET_TMPDIR")),
            )
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("XDG_STATE_HOME", dir.path().join("state"))
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .env("WAYLAND_DISPLAY", "")
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap(),
    );
    let mut ready = [0u8; 256];
    loop {
        let got = notify.recv(&mut ready).expect("READY=1 from the daemon");
        if String::from_utf8_lossy(&ready[..got]).contains("READY=1") {
            break;
        }
    }
    let cells = common::x11_session::settle(
        before.clone(),
        true,
        &read,
        |frames| frames[0].intersection(frames[1]).is_none(),
        |_, _| {},
        || {},
    );
    assert!(
        cells != before && cells[0].intersection(cells[1]).is_none(),
        "tiling did not settle: {cells:?}"
    );
    let title = |r: Rect| (r.x() + i32::try_from(r.width() / 2).unwrap(), r.y() + 10);
    let centre = |r: Rect| {
        (
            r.x() + i32::try_from(r.width() / 2).unwrap(),
            r.y() + i32::try_from(r.height() / 2).unwrap(),
        )
    };
    let a = cells[0];
    let drop_empty = (a.x() + i32::try_from(a.width() / 4).unwrap(), centre(a).1);
    let released = drag(&display, title(a), drop_empty, || !near(read()[0], a));
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let frames = read();
        if frames.iter().zip(&cells).all(|(a, b)| near(*a, *b)) {
            eprintln!("return after {:?}: {frames:?}", released.elapsed());
            assert!(
                released.elapsed() <= Duration::from_secs(1),
                "retile exceeded one second"
            );
            break;
        }
        assert!(
            Instant::now() < until,
            "retile failed: expected {cells:?}, got {frames:?}; log {}",
            std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let _released = drag(&display, title(cells[0]), centre(cells[1]), || {
        !near(read()[0], cells[0])
    });
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let frames = read();
        if near(frames[0], cells[1]) && near(frames[1], cells[0]) {
            eprintln!("swap: {frames:?}");
            break;
        }
        assert!(
            Instant::now() < until,
            "swap failed: expected {:?}, got {frames:?}; log {}",
            [cells[1], cells[0]],
            std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
