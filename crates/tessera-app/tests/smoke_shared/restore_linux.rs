// SPDX-License-Identifier: GPL-3.0-or-later
//! [`crate::restore`] with two X11 windows, for the Linux desktops.
use std::process::Command;

use crate::restore::exercise;

pub fn run(display: &str, desktop: &str, prepare: impl Fn()) {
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
            let mut cmd = Command::new(
                tessera_app_test_support::harness::cli::cli_test_binary()
                    .to_str()
                    .expect("UTF-8 executable path"),
            );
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
