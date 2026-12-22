// SPDX-License-Identifier: GPL-3.0-or-later
//! Each test desktop has two adjacent outputs. Only our X clients are eligible.
use crate::common::{test_env, x11::Display};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask},
};

struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Switch(Child);
impl Drop for Switch {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}
#[track_caller]
fn until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !condition() {
        assert!(Instant::now() < deadline, "monitor transition timed out");
        std::thread::yield_now();
    }
}
pub fn exercise(display: &str, desktop: &str, side: usize, prepare: impl FnOnce()) {
    let mut switch = Switch(
        Command::new("python3")
            .args([
                "-c",
                include_str!("monitor_toggle.py"),
                desktop,
                &side.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("desktop helper"),
    );
    let mut lines = BufReader::new(switch.0.stdout.take().unwrap()).lines();
    if lines.next().and_then(Result::ok).as_deref() != Some("ready") {
        drop(switch);
        test_env::unrun(
            "windows_return",
            "desktop tools",
            "need two horizontal outputs",
        );
        return;
    }
    let (conn, index) = x11rb::connect(Some(display)).unwrap();
    let screen = &conn.setup().roots[index];
    let half = i32::from(screen.width_in_pixels) / 2;
    let root = screen.root;
    let x = Display { conn, root };
    let class = format!("monitorreturn{}", std::process::id());
    let offset = if side == 0 { 0 } else { half };
    let ids = [x.map(&class, offset + 60), x.map(&class, offset + 300)];
    let workspace = |w| {
        x.values(w, b"_NET_WM_DESKTOP", AtomEnum::CARDINAL)
            .first()
            .copied()
    };
    let second = desktop != "GNOME" || side == 0;
    if second {
        let desktops = x.values(root, b"_NET_NUMBER_OF_DESKTOPS", AtomEnum::CARDINAL);
        if desktops.first() < Some(&2) {
            drop(switch);
            test_env::unrun("windows_return", "desktop", "need two workspaces");
            return;
        }
        let event =
            ClientMessageEvent::new(32, ids[1], x.atom(b"_NET_WM_DESKTOP"), [1, 1, 0, 0, 0]);
        x.conn
            .send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .unwrap();
        x.conn.flush().unwrap();
        until(|| workspace(ids[1]) == Some(1));
    }
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config/tessera");
    std::fs::create_dir_all(&config).unwrap();
    let yaml = tessera_backend_test_support::own_windows::tiles_only(&class);
    std::fs::write(
        config.join("tessera.yml"),
        format!("{yaml}float-small-windows: false\n"),
    )
    .unwrap();
    prepare();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tessera"));
    cmd.env("DISPLAY", display)
        .env("XDG_CURRENT_DESKTOP", desktop)
        .env("XDG_CONFIG_HOME", dir.path().join("config"))
        .env("XDG_STATE_HOME", dir.path().join("state"))
        .env("TESSERA_UI_PLUGIN_DIR", dir.path().join("plugins"));
    if desktop == "XFCE" {
        cmd.env("XDG_SESSION_TYPE", "x11")
            .env_remove("WAYLAND_DISPLAY");
    } else {
        cmd.env("XDG_SESSION_TYPE", "wayland");
    }
    let _daemon = Guard(
        cmd.args(["--autostart", "--tiling-enabled"])
            .spawn()
            .unwrap(),
    );
    let state = dir.path().join("state/tessera/monitor-arrangements.json");
    let read = || {
        std::fs::read(&state)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    };
    until(|| {
        read().is_some_and(|a| {
            a["store"][0][0]
                .as_array()
                .is_some_and(|set| set.len() == 2)
        }) && x.area(ids[0]).2 > 400
    });
    let before = ids.map(|w| x.area(w));
    assert_eq!(before[0].0 >= half, side == 1);
    let spaces = ids.map(workspace);
    writeln!(switch.0.stdin.as_mut().unwrap(), "remove").unwrap();
    assert_eq!(lines.next().unwrap().unwrap(), "removed");
    until(|| {
        read().is_some_and(|a| {
            a["store"][0][0]
                .as_array()
                .is_some_and(|set| set.len() == 1)
        })
    });
    drop(switch);
    until(|| {
        read().is_some_and(|a| {
            a["store"][0][0]
                .as_array()
                .is_some_and(|set| set.len() == 2)
        }) && ids.map(|w| x.area(w)) == before
    });
    assert_eq!(ids.map(workspace), spaces);
}
