// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: with two outputs, the layout command acts on the output under the pointer, not on the
//! output of the focused window. The KDE Plasma session has two outputs side by side; KWin places a
//! new window on the output under the pointer.

use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};
use tessera_backend_test_support::pointer;
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xproto::{ClientMessageEvent, EventMask};

use crate::common;
use crate::kwin_drag_retile_live::{reload_kwin_script, xwayland_display};

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn side_by_side(pair: &[Rect]) -> bool {
    (pair[0].y() - pair[1].y()).abs() <= 2 && (pair[0].x() - pair[1].x()).abs() > 2
}

fn stacked(pair: &[Rect]) -> bool {
    (pair[0].x() - pair[1].x()).abs() <= 2 && (pair[0].y() - pair[1].y()).abs() > 2
}

fn settle<T>(what: &str, log: &std::path::Path, mut probe: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}; log {}",
            std::fs::read_to_string(log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn multi_output_layout_command_acts_on_the_pointer_output() {
    if !common::test_env::require_profile("kwin_multi_output_live", &["kwin-wayland"]) {
        return;
    }
    let display = xwayland_display();
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
    let root = &conn.setup().roots[screen];
    let (root_id, width) = (root.root, i32::from(root.width_in_pixels));
    let mut pointer = pointer::Pointer::start();
    // Second output (the right one) first, so the last window mapped (the focused one) is on the first.
    pointer.move_to(width - 200, 300);
    let mut windows: Vec<_> = ["mo-2a", "mo-2b"]
        .iter()
        .map(|title| common::x11_session::map_titled_window(&display, title).expect("window"))
        .collect();
    let no_log = std::path::Path::new("");
    // KWin takes the output of the window that became active last or the one the pointer moved to,
    // whichever came later: an activation after the move sends the next windows to the right again.
    settle(
        "the second window on the right to be active",
        no_log,
        || {
            let focus = conn.get_input_focus().ok()?.reply().ok()?.focus;
            (focus == windows[1].id()).then_some(())
        },
    );
    pointer.move_to(200, 300);
    windows.extend(
        ["mo-1a", "mo-1b"]
            .iter()
            .map(|title| common::x11_session::map_titled_window(&display, title).expect("window")),
    );
    // Placement policy is not the behavior under test. Send the same standard X11 move a
    // pager would send, then keep the independent pre-start frame check below.
    let moveresize = conn
        .intern_atom(false, b"_NET_MOVERESIZE_WINDOW")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    for (index, window) in windows.iter().enumerate() {
        let origin = if index < 2 { width / 2 } else { 0 };
        let x = origin + 80 + (index % 2) as i32 * 80;
        let event = ClientMessageEvent::new(
            32,
            window.id(),
            moveresize,
            [1 | (3 << 8) | (2 << 12), x as u32, 180, 0, 0],
        );
        conn.send_event(
            false,
            root_id,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )
        .unwrap()
        .check()
        .unwrap();
    }
    let read = || -> Option<(Vec<Rect>, Vec<Rect>)> {
        let frames = windows
            .iter()
            .map(|window| common::x11_session::read_visible_frame(&conn, root_id, window.id()))
            .collect::<Option<Vec<Rect>>>()?;
        Some((frames[2..].to_vec(), frames[..2].to_vec()))
    };
    settle("two windows on each output", no_log, || {
        let (first, second) = read()?;
        let right = |frame: &Rect| frame.x() >= width / 2;
        (!first.iter().any(right) && second.iter().all(right)).then_some(())
    });
    reload_kwin_script();
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config/tessera");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("tessera.yml"),
        "tiling-enabled: true\nfloat-small-windows: false\nfocus-follows-mouse: true\nlayouts:\n  - tall\n  - wide\n",
    )
    .unwrap();
    // An empty plugin directory is the session with no UI provider (the VM's system Qt plugin does not load).
    let plugins = dir.path().join("no-plugins");
    std::fs::create_dir(&plugins).unwrap();
    let log_path = dir.path().join("tessera.log");
    let command = || {
        let mut command = Command::new(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
        );
        command
            .env("TESSERA_UI_PLUGIN_DIR", &plugins)
            .env("XDG_CURRENT_DESKTOP", "KDE")
            .env("XDG_SESSION_TYPE", "wayland")
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_STATE_HOME", dir.path().join("state"));
        command
    };
    let log = std::fs::File::create(&log_path).unwrap();
    let _app = Daemon(
        command()
            .arg("--autostart")
            .env("RUST_LOG", "debug")
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap(),
    );
    let tessera_do = |action: &str| {
        settle(&format!("tessera do {action}"), &log_path, || {
            let out: Output = command().args(["do", action]).output().ok()?;
            out.status.success().then_some(())
        });
    };
    tessera_do("arrangement-independent-per-output");

    let (first, second) = settle("each output tiled side by side", &log_path, || {
        let (first, second) = read()?;
        let right_of = first
            .iter()
            .map(|f| f.x() + i32::try_from(f.width()).unwrap())
            .max()?;
        let placed = second.iter().all(|f| f.x() >= right_of - 2);
        (placed && side_by_side(&first) && side_by_side(&second)).then_some((first, second))
    });
    eprintln!("tiled: first {first:?}, second {second:?}");

    pointer.move_to(width - 200, 300);
    tessera_do("cycle-layout");
    let after = settle("the second output stacked", &log_path, || {
        let (_, second) = read()?;
        stacked(&second).then_some(second)
    });
    std::thread::sleep(Duration::from_secs(1));
    let (first_after, _) = read().expect("visible frames");
    eprintln!("after: first {first_after:?}, second {after:?}");
    assert_eq!(
        first_after, first,
        "the layout command changed the output that holds the focused window"
    );
}
