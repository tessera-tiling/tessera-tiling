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
    protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, PropMode},
    wrapper::ConnectionExt as _,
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
/// KWin tells X clients of one desktop only, so its desktops are read and set on its own port.
fn kwin(object: &str, method: &str, args: &[&str]) -> String {
    let out = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.kde.KWin"])
        .args(["--object-path", object, "--method", method])
        .args(args)
        .output()
        .expect("gdbus");
    String::from_utf8_lossy(&out.stdout).into_owned()
}
/// The part of `text` between `start` and `end`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    text.split_once(start)?
        .1
        .split_once(end)
        .map(|(part, _)| part)
}
/// The desktops of the window titled `title`, as KWin names them.
fn kwin_desktop(title: &str) -> Option<String> {
    let found = kwin("/WindowsRunner", "org.kde.krunner1.Match", &[title]);
    let id = format!("{{{}}}", between(&found, "'0_{", "}'")?);
    let info = kwin("/KWin", "org.kde.KWin.getWindowInfo", &[&id]);
    between(&info, "'desktops': <", ">").map(str::to_owned)
}
fn kwin_to_second_desktop(title: &str) {
    let script = tempfile::NamedTempFile::new().unwrap();
    let code = format!(
        "workspace.windowList().filter(w => w.caption === '{title}')\
         .forEach(w => {{ w.desktops = [workspace.desktops[1]]; }});"
    );
    std::fs::write(script.path(), code).unwrap();
    let path = script.path().to_str().unwrap();
    let load = "org.kde.kwin.Scripting.loadScript";
    kwin("/Scripting", load, &[path, title]);
    kwin("/Scripting", "org.kde.kwin.Scripting.start", &[]);
    until(|| kwin_desktop(title).is_some_and(|now| now.contains(&kwin_second())));
    kwin(
        "/Scripting",
        "org.kde.kwin.Scripting.unloadScript",
        &[title],
    );
}
/// The id of the second desktop; empty when there is one desktop only.
fn kwin_second() -> String {
    let all = kwin(
        "/VirtualDesktopManager",
        "org.freedesktop.DBus.Properties.Get",
        &["org.kde.KWin.VirtualDesktopManager", "desktops"],
    );
    between(&all, "), (1, '", "'")
        .unwrap_or_default()
        .to_owned()
}
struct KwinWorkspace(String);

impl KwinWorkspace {
    fn ensure_two() -> Option<Self> {
        if !kwin_second().is_empty() {
            return None;
        }
        kwin(
            "/VirtualDesktopManager",
            "org.kde.KWin.VirtualDesktopManager.createDesktop",
            &["1", "Tessera test"],
        );
        let id = kwin_second();
        assert!(!id.is_empty(), "KWin did not create a second workspace");
        Some(Self(id))
    }
}

impl Drop for KwinWorkspace {
    fn drop(&mut self) {
        kwin(
            "/VirtualDesktopManager",
            "org.kde.KWin.VirtualDesktopManager.removeDesktop",
            &[&self.0],
        );
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join(".config")
            })
            .join("kwinrc");
        let content = std::fs::read_to_string(&config).expect("read kwinrc");
        let prefix = format!("[Tiling][{}][", self.0);
        let mut output = None;
        for line in content.lines() {
            if line.starts_with('[') {
                output = line
                    .strip_prefix(&prefix)
                    .and_then(|part| part.strip_suffix(']'));
            } else if let (Some(output), Some((key, _))) = (output, line.split_once('=')) {
                let status = Command::new("kwriteconfig6")
                    .arg("--file")
                    .arg(&config)
                    .args([
                        "--group", "Tiling", "--group", &self.0, "--group", output, "--key", key,
                        "--delete",
                    ])
                    .status()
                    .expect("kwriteconfig6");
                assert!(status.success(), "remove temporary workspace setting");
            }
        }
    }
}

#[test]
#[ignore = "requires a private KDE desktop"]
fn kwin_workspace_is_restored_after_panic() {
    if !test_env::require_profile("kwin_workspace_is_restored_after_panic", &["kwin-wayland"]) {
        return;
    }
    assert!(kwin_second().is_empty(), "test requires one workspace");
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join(".config")
        })
        .join("kwinrc");
    let before = std::fs::read(&config).unwrap();
    tessera_backend_test_support::expected_panic::expect_refusal(
        "exercise workspace cleanup",
        || {
            let _workspace = KwinWorkspace::ensure_two().expect("temporary workspace");
            panic!("exercise workspace cleanup");
        },
    );
    assert!(kwin_second().is_empty());
    assert_eq!(std::fs::read(config).unwrap(), before);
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
    let titles = [0, 1].map(|i| format!("{class}-{i}"));
    for (&id, title) in ids.iter().zip(&titles) {
        let (name, utf8) = (x.atom(b"_NET_WM_NAME"), x.atom(b"UTF8_STRING"));
        x.conn
            .change_property8(PropMode::REPLACE, id, name, utf8, title.as_bytes())
            .unwrap();
    }
    x.conn.flush().unwrap();
    let kde = desktop == "KDE";
    let _workspace = kde.then(KwinWorkspace::ensure_two).flatten();
    let workspace = |i: usize| {
        if kde {
            return kwin_desktop(&titles[i]);
        }
        let desktop = x.values(ids[i], b"_NET_WM_DESKTOP", AtomEnum::CARDINAL);
        desktop.first().map(u32::to_string)
    };
    let second = desktop != "GNOME" || side == 0;
    if second {
        let desktops = x.values(root, b"_NET_NUMBER_OF_DESKTOPS", AtomEnum::CARDINAL);
        let one = if kde {
            kwin_second().is_empty()
        } else {
            desktops.first() < Some(&2)
        };
        if one {
            drop(switch);
            test_env::unrun("windows_return", "desktop", "need two workspaces");
            return;
        }
    }
    if second && kde {
        kwin_to_second_desktop(&titles[1]);
    } else if second {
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
        until(|| workspace(1).as_deref() == Some("1"));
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
    let mut cmd = Command::new(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
    );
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
    let spaces = [0, 1].map(workspace);
    assert!(spaces.iter().all(Option::is_some), "{spaces:?}");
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
    assert_eq!([0, 1].map(workspace), spaces);
}
