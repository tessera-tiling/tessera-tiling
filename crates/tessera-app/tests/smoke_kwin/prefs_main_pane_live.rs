// SPDX-License-Identifier: GPL-3.0-or-later
//! A main pane count set in the preferences retiles the real windows once and survives a
//! controller restart, in the `kwin-wayland` live session (three XWayland windows).

#![cfg(target_os = "linux")]

use std::process::{Child, Command, Stdio};

use tessera_core::geometry::Rect;
use x11rb::connection::Connection;

use crate::common;
use crate::kwin_drag_retile_live::{reload_kwin_script, xwayland_display};

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_main_pane_count_set_in_the_preferences_retiles_once_and_survives_a_restart_live() {
    if !common::test_env::require_profile("kwin_prefs_main_pane_live", &["kwin-wayland"]) {
        return;
    }
    let display = xwayland_display();
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let windows: Vec<_> = ["pane-a", "pane-b", "pane-c"]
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
    reload_kwin_script();
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config/tessera");
    std::fs::create_dir_all(&config).unwrap();
    // The session keeps windows of its own (a file manager, crash or polkit dialogs) that would
    // tile ahead of these three and take the main column: only the test's windows may tile.
    std::fs::write(
        config.join("tessera.yml"),
        "tiling-enabled: true\nfloat-small-windows: false\nlayouts:\n  - tall\n\
         floating-is-blacklist: false\nfloating:\n  - id: \"*\"\n    window-titles: [\"^pane-[abc]$\"]\n",
    )
    .unwrap();
    let plugins = dir.path().join("no-plugins");
    std::fs::create_dir(&plugins).unwrap();
    std::fs::set_permissions(
        &plugins,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let runtime = std::env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR");
    let socket = std::path::Path::new(&runtime).join("tessera-control.sock");
    let start = || {
        let log = std::fs::File::create(dir.path().join("tessera.log")).unwrap();
        Daemon(
            Command::new(
                tessera_app_test_support::harness::cli::cli_test_binary()
                    .to_str()
                    .expect("UTF-8 executable path"),
            )
            .arg("--autostart")
            .env("TESSERA_UI_PLUGIN_DIR", &plugins)
            .env("XDG_CURRENT_DESKTOP", "KDE")
            .env("XDG_SESSION_TYPE", "wayland")
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_STATE_HOME", dir.path().join("state"))
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap(),
        )
    };
    common::preferences_control::main_pane_change_retiles_once_and_survives_a_restart(
        &socket, read, start,
    );
}
