// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use tessera_app::wiring::{App, Input};
use tessera_backend::{
    BackendError, BackendRegistry, BackendSession, OutputId, Snapshot, WindowInfo,
};
use tessera_core::geometry::Rect;

use super::{DEADLINE, NEIGHBORS, POLL, QUIET};
use crate::live_client::Client;

pub(super) fn open_live(config: &Path, registry: &BackendRegistry) -> App {
    let started = Instant::now();
    loop {
        let (app, diagnostics) =
            App::load_with_registry(config.to_owned(), "en", registry).unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        match app.backend().snapshot() {
            Ok(_) => return app,
            Err(BackendError::NoInventory) if started.elapsed() < DEADLINE => {
                std::thread::sleep(POLL)
            }
            Err(error) => panic!(
                "{} never supplied the live inventory: {error}",
                app.backend().id()
            ),
        }
    }
}

pub(super) fn sample(app: &App) -> Snapshot {
    app.backend().snapshot().expect("live backend snapshot")
}

pub(super) fn named<'a>(
    backend: &BackendSession,
    snapshot: &'a Snapshot,
    title: &str,
) -> Option<&'a WindowInfo> {
    snapshot.windows.iter().find(|window| {
        backend
            .window_metadata(window.window)
            .ok()
            .flatten()
            .is_some_and(|metadata| metadata.title == title)
    })
}

pub(super) fn tick(app: &mut App) {
    app.handle(Input::Tick).result.expect("live rule tick");
}

pub(super) fn assert_empty(app: &App) {
    let inventory = sample(app);
    let mut titles = Vec::new();
    for window in &inventory.windows {
        if window.state.iconic.is_known_true() || window.state.off_space.is_known_true() {
            continue;
        }
        let metadata = app
            .backend()
            .window_metadata(window.window)
            .expect("window metadata");
        if let Some(metadata) = metadata {
            if !tessera_core::rules::is_desktop_part(&metadata.window_types, &metadata.class) {
                titles.push(format!("{}: {}", metadata.class, metadata.title));
            }
        } else {
            titles.push(format!("unnamed window {:?}", window.window));
        }
    }
    assert!(
        titles.is_empty(),
        "test desktop has visible windows before launch: {titles:?}"
    );
}

pub(super) fn neighbors(app: &App, snapshot: &Snapshot, source: OutputId) -> Option<[Rect; 2]> {
    let mut frames = Vec::with_capacity(2);
    for title in NEIGHBORS {
        let window = named(app.backend(), snapshot, title)?;
        (window.output == Some(source)).then_some(())?;
        frames.push(window.frame);
    }
    frames.try_into().ok()
}

pub(super) fn wait_neighbors(app: &mut App, output: OutputId) -> [Rect; 2] {
    let start = Instant::now();
    let mut previous = None;
    let mut changed = Instant::now();
    while start.elapsed() < DEADLINE {
        tick(app);
        let current = neighbors(app, &sample(app), output);
        if current != previous {
            previous = current;
            changed = Instant::now();
        } else if let Some(current) = current
            && changed.elapsed() >= QUIET
        {
            return current;
        }
        std::thread::sleep(POLL);
    }
    panic!("neighbors never settled on the source monitor");
}

pub(super) fn launch(title: &str, source: Rect, maximized: bool) -> Client {
    let x = source.x() + 35;
    let y = source.y() + 70;
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut command = Command::new("xterm");
        command.args([
            "-T",
            title,
            "-geometry",
            &format!("42x12{x:+}{y:+}"),
            "-e",
            "sleep",
            "900",
        ]);
        let _ = maximized; // EWMH maximizes the mapped client before the controller's first tick.
        command
    };
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("powershell.exe");
        let state = if maximized {
            "$f.WindowState='Maximized';"
        } else {
            ""
        };
        command.args(["-NoProfile", "-Command", &format!("Add-Type -AssemblyName System.Windows.Forms; $f=New-Object System.Windows.Forms.Form; $f.Text='{title}'; $f.StartPosition='Manual'; $f.SetBounds({x},{y},420,260); {state} [System.Windows.Forms.Application]::Run($f)")]);
        command
    };
    Client(
        command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("test window starts"),
    )
}

pub(super) fn wait_for_first_observation(app: &App, title: &str, maximized: bool) -> WindowInfo {
    let start = Instant::now();
    #[cfg(target_os = "linux")]
    let mut requested_maximize = false;
    while start.elapsed() < DEADLINE {
        if let Some(window) = named(app.backend(), &sample(app), title) {
            if !maximized || window.state.maximized.is_known_true() {
                return window.clone();
            }
            #[cfg(target_os = "linux")]
            if !requested_maximize {
                let status = Command::new("wmctrl")
                    .args(["-r", title, "-b", "add,maximized_vert,maximized_horz"])
                    .status()
                    .expect("wmctrl");
                assert!(status.success(), "request a maximized test window");
                requested_maximize = true;
            }
        }
        std::thread::sleep(POLL);
    }
    panic!("the window manager did not observe {title} with the requested state");
}
