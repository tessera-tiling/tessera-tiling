// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tessera_backend_test_support::pointer;
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;

use crate::common;
use crate::live_harness::relayouts_while_held;
/// The VM's installed KWin script predates this build; installs the shipped one and reloads it.
pub(crate) fn reload_kwin_script() {
    load_kwin_script(None);
}

/// Installs the shipped script, with the code of another release when `code` holds one, and loads it.
pub(crate) fn load_kwin_script(code: Option<&[u8]>) {
    use tessera_backend::package::CompositorPackage;
    let home = std::env::var("HOME").unwrap();
    let data = std::path::PathBuf::from(
        std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share")),
    );
    tessera_backend_kwin::contracts::KwinCompositorPackage
        .install(&data)
        .unwrap();
    let gdbus = |path: &str, method: &str, args: &[&str]| {
        let out = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                path,
                "--method",
                method,
            ])
            .args(args)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.unloadScript",
        &["tessera-kwin-wayland"],
    );
    let main = data.join("kwin/scripts/tessera-kwin-wayland/contents/code/main.js");
    if let Some(code) = code {
        std::fs::write(&main, code).unwrap();
    }
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.loadScript",
        &[main.to_str().unwrap(), "tessera-kwin-wayland"],
    );
    // Not `Script<id>.run`: KWin numbers a new script by its script count, so after an unload the
    // id can name another loaded script's D-Bus object. `start` runs every loaded script not yet running.
    gdbus("/Scripting", "org.kde.kwin.Scripting.start", &[]);
}

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn near(a: Rect, b: Rect) -> bool {
    (a.x() - b.x()).abs() <= 2
        && (a.y() - b.y()).abs() <= 2
        && a.width().abs_diff(b.width()) <= 2
        && a.height().abs_diff(b.height()) <= 2
}
fn drag(
    pointer: &mut pointer::Pointer,
    from: (i32, i32),
    to: (i32, i32),
    held: impl Fn() -> bool,
) -> Instant {
    pointer.move_to(from.0, from.1);
    pointer.press_at(from.0, from.1);
    for step in 1..=20 {
        pointer.move_to(
            from.0 + (to.0 - from.0) * step / 20,
            from.1 + (to.1 - from.1) * step / 20,
        );
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(held(), "window did not move during held pointer drag");
    let released = Instant::now();
    pointer.release_at(to.0, to.1);
    released
}
/// The container profile exports `DISPLAY`; a real KWin session (vm-kde) does not, so the
/// rootless XWayland is `:0` with the `xauth_*` cookie KWin leaves in the runtime dir.
pub(crate) fn xwayland_display() -> String {
    if let Ok(display) = std::env::var("DISPLAY") {
        return display;
    }
    let runtime = std::env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR");
    let cookie = std::fs::read_dir(runtime)
        .expect("runtime dir")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("xauth_"))
        })
        .expect("KWin's XWayland cookie xauth_*");
    // SAFETY: first statement of the only test in this binary; no other thread runs yet.
    unsafe { std::env::set_var("XAUTHORITY", cookie) };
    ":0".into()
}
use pointer::Pointer;
#[path = "../common/mouse_resize.rs"]
mod mouse_resize;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn drag_returns_to_cell_and_drop_over_window_swaps_cells() {
    exercise(None);
}

fn exercise(resize: Option<mouse_resize::Case>) {
    if !common::test_env::require_profile("kwin_drag_retile_live", &["kwin-wayland"]) {
        return;
    }
    if resize.is_some() {
        mouse_resize::Case::prepare(
            &["python3", "gdbus"],
            "import ctypes; from gi.repository import Gio; ctypes.CDLL('libei.so.1')",
        );
    }
    let display = xwayland_display();
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap_or_else(|err| {
        tessera_backend_test_support::live_session::exit_unrun(
            "kwin_drag_retile_live",
            "XWayland",
            &err.to_string(),
        )
    });
    let root = conn.setup().roots[screen].root;
    let windows: Vec<_> = ["retile-a", "retile-b"]
        .iter()
        .map(|title| {
            common::x11_session::map_titled_window(&display, title)
                .expect("managed XWayland window")
        })
        .collect();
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
    reload_kwin_script();
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config/tessera");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("tessera.yml"),
        resize.map_or_else(
            || {
                "tiling-enabled: true\nmouse-swaps-windows: true\nfloat-small-windows: false\n"
                    .to_owned()
            },
            mouse_resize::Case::config,
        ),
    )
    .unwrap();
    // The VM's system Qt plugin does not load (an installed provider that cannot open is an
    // error, not headless); an empty plugin directory is the session with no provider.
    let plugins = dir.path().join("no-plugins");
    std::fs::create_dir(&plugins).unwrap();
    std::fs::set_permissions(
        &plugins,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let log = std::fs::File::create(dir.path().join("tessera.log")).unwrap();
    let _app = Daemon(
        Command::new(env!("CARGO_BIN_EXE_tessera"))
            .arg("--autostart")
            .env("TESSERA_UI_PLUGIN_DIR", &plugins)
            .env("XDG_CURRENT_DESKTOP", "KDE")
            .env("XDG_SESSION_TYPE", "wayland")
            .env("RUST_LOG", "debug")
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_STATE_HOME", dir.path().join("state"))
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(40);
    let cells = loop {
        let frames = read();
        if frames[0].intersection(frames[1]).is_none() && frames != before {
            break frames;
        }
        assert!(
            Instant::now() < deadline,
            "tiling did not settle: {frames:?}; log {}",
            std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let title = |r: Rect| (r.x() + i32::try_from(r.width() / 2).unwrap(), r.y() + 10);
    let centre = |r: Rect| {
        (
            r.x() + i32::try_from(r.width() / 2).unwrap(),
            r.y() + i32::try_from(r.height() / 2).unwrap(),
        )
    };
    let mut pointer = pointer::Pointer::start();
    if let Some(case) = resize {
        let mut third = None;
        case.check(&mut pointer, &cells, |open| {
            if open {
                third = Some(common::x11_session::map_titled_window(&display, "retile-c").unwrap());
            }
            let mut frames = read();
            if let Some(w) = &third {
                frames.push(common::x11_session::read_visible_frame(&conn, root, w.id()).unwrap());
            }
            frames
        });
        return;
    }
    let a = cells[0];
    let log_path = dir.path().join("tessera.log");
    let started = std::fs::read_to_string(&log_path).unwrap();
    assert!(
        started.contains("cli-debug-info-ui-provider-fallback") && started.contains("headless"),
        "tessera did not start headless; log {started}"
    );
    let mark = std::fs::metadata(&log_path).unwrap().len();
    let released = drag(
        &mut pointer,
        title(a),
        (a.x() + i32::try_from(a.width() / 4).unwrap(), centre(a).1),
        || !near(read()[0], a),
    );
    let relayouts = relayouts_while_held(&log_path, mark);
    assert_eq!(relayouts, 0, "relayouts while the window was held");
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
    let mark = std::fs::metadata(&log_path).unwrap().len();
    drag(&mut pointer, title(cells[0]), centre(cells[1]), || {
        !near(read()[0], cells[0])
    });
    let relayouts = relayouts_while_held(&log_path, mark);
    assert_eq!(relayouts, 0, "relayouts while the window was held");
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
