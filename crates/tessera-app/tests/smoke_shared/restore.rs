// SPDX-License-Identifier: GPL-3.0-or-later
//! A private controller, its own windows and an independent geometry reader.
use std::{
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};
struct Controller(Child);
impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn until(mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(25);
    while !check() {
        assert!(Instant::now() < deadline, "desktop did not settle");
        sleep(Duration::from_millis(100));
    }
}

pub fn exercise<T: Eq>(
    mut command: impl FnMut() -> Command,
    read: impl Fn() -> T,
    prepare: impl Fn(),
) {
    sleep(Duration::from_secs(1));
    let before = read();
    let action =
        |cmd: &mut Command, name: &str| assert!(cmd.args(["do", name]).status().unwrap().success());
    for crash in [false, true] {
        prepare();
        let controller = Controller(
            command()
                .args(["--autostart", "--tiling-enabled"])
                .spawn()
                .unwrap(),
        );
        until(|| read() != before);
        sleep(Duration::from_secs(2));
        if !crash {
            action(&mut command(), "restore-window-positions");
            until(|| read() == before);
            action(&mut command(), "enable-tiling");
            until(|| read() != before);
            sleep(Duration::from_secs(2));
        } else {
            action(&mut command(), "restore-window-positions");
            until(|| read() == before);
        }
        drop(controller);
    }
}

#[cfg(target_os = "linux")]
pub fn linux(display: &str, desktop: &str, prepare: impl Fn()) {
    use crate::common::x11::Display;
    use x11rb::connection::Connection;
    let (conn, index) = x11rb::connect(Some(display)).unwrap();
    let root = conn.setup().roots[index].root;
    let x = Display { conn, root };
    let class = format!("putback{}", std::process::id());
    let windows = [x.map(&class, 80), x.map(&class, 250)];
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config/tessera");
    std::fs::create_dir_all(&config).unwrap();
    let mut yaml = tessera_backend_test_support::own_windows::tiles_only(&class);
    yaml.push_str("float-small-windows: false\n");
    if desktop == "XFCE" {
        yaml.push_str("window-decorations: hide-tiled\n");
    }
    std::fs::write(config.join("tessera.yml"), yaml).unwrap();
    let plugins = dir.path().join("plugins");
    std::fs::create_dir(&plugins).unwrap();
    exercise(
        || {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_tessera"));
            cmd.env("DISPLAY", display)
                .env("XDG_CURRENT_DESKTOP", desktop)
                .env("XDG_CONFIG_HOME", dir.path().join("config"))
                .env("XDG_STATE_HOME", dir.path().join("state"))
                .env("TESSERA_UI_PLUGIN_DIR", &plugins);
            if desktop == "XFCE" {
                cmd.env("XDG_SESSION_TYPE", "x11")
                    .env_remove("WAYLAND_DISPLAY");
            } else {
                cmd.env("XDG_SESSION_TYPE", "wayland");
            }
            cmd
        },
        || {
            windows.map(|w| {
                (
                    x.area(w),
                    crate::common::x11_session::read_visible_frame(&x.conn, x.root, w),
                )
            })
        },
        prepare,
    );
}
