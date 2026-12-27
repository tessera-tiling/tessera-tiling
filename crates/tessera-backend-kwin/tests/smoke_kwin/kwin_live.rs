// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers of the tests that run against the headless `kwin_wayland` of the `kwin-wayland`
//! profile (`smoke_kwin/`, `smoke_kwin_restart.rs`).

use std::fs;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tessera_backend::operation::{OperationId, OperationResult};
use tessera_backend_bridge::submit_minimize;
use tessera_backend_kwin::fake_script::transport;
use tessera_backend_kwin::{KWinIpcClient, OwnerProcessOrigin, PeerOrigin, Timeouts};
use tessera_core::layout::WindowId;

pub const DEADLINE: Duration = Duration::from_secs(40);
pub const MIN_WIDTH: u32 = 400;
pub const MIN_HEIGHT: u32 = 300;

#[allow(
    dead_code,
    reason = "only wayland_live opens windows of every kind and start"
)]
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    QtWayland,
    /// A Qt window that asks for no server-side decoration, as a client drawing its own title
    /// bar does.
    QtWaylandFrameless,
    QtXwayland,
    GtkWayland,
    GtkXwayland,
}

#[allow(
    dead_code,
    reason = "only wayland_live opens windows of every kind and start"
)]
#[derive(Clone, Copy, Debug)]
pub enum Start {
    Normal,
    Maximized,
    Fullscreen,
    QuickTiled,
    /// Size hints pin the size (min == max): KWin does not resize it.
    Fixed,
}

const GTK_CLIENT: &str = r#"
import os, sys, gi
try:
    gi.require_version("Gtk", "4.0")
except ValueError:
    gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
title, start = sys.argv[1], sys.argv[2]
def activate(app):
    win = Gtk.ApplicationWindow(application=app, title=title)
    win.set_default_size(500, 400)
    win.set_size_request(400, 300)
    if start == "maximized":
        win.maximize()
    if start == "fullscreen":
        win.fullscreen()
    if start == "fixed":
        win.set_resizable(False)
    win.present()
app = Gtk.Application(application_id="app.tesseratiling.probe%d" % os.getpid())
app.connect("activate", activate)
app.run([])
"#;

/// A client window with a minimum size, so KWin has something to clamp against.
pub struct Client(pub Child, pub std::path::PathBuf);

impl Client {
    /// A window that also clamps itself to the minimum size from QML, as the contracts that do
    /// not probe KWin's own clamp expect.
    pub fn spawn_kind(dir: &std::path::Path, kind: Kind, start: Start, title: &str) -> Self {
        Self::spawn_with(dir, kind, start, title, true)
    }

    /// A window with only the minimum-size hint, so a size below it can only be KWin's clamp.
    #[allow(
        dead_code,
        reason = "only the move_resize matrix probes KWin's own clamp"
    )]
    pub fn spawn_kind_unclamped(
        dir: &std::path::Path,
        kind: Kind,
        start: Start,
        title: &str,
    ) -> Self {
        Self::spawn_with(dir, kind, start, title, false)
    }

    /// A Qt Wayland main window titled `main` and a second, non-modal window titled `child`
    /// whose `transientParent` is the main window: a normal-type transient with a real parent.
    #[allow(dead_code, reason = "only wayland_live opens a transient")]
    pub fn spawn_transient(dir: &std::path::Path, main: &str, child: &str) -> Self {
        let stderr_path = dir.join(format!("{main}.stderr.log"));
        let qml = dir.join(format!("{main}.qml"));
        fs::write(
            &qml,
            format!(
                "import QtQuick\nimport QtQuick.Window\nWindow {{ id: main; visible: true; width: 500; height: 400; \
                 title: \"{main}\"; color: \"white\"\n    Window {{ transientParent: main; visible: true; \
                 width: 300; height: 200; title: \"{child}\"; color: \"white\" }}\n}}\n"
            ),
        )
        .unwrap();
        let process = Command::new("qml6")
            .arg(&qml)
            .env("QT_QPA_PLATFORM", "wayland")
            .env("QT_QUICK_BACKEND", "software")
            .stdout(Stdio::null())
            .stderr(Stdio::from(
                fs::File::create(&stderr_path).expect("stderr log file"),
            ))
            .spawn()
            .expect("qml6 is part of the kwin-session image");
        Self(process, stderr_path)
    }

    fn spawn_with(
        dir: &std::path::Path,
        kind: Kind,
        start: Start,
        title: &str,
        self_clamp: bool,
    ) -> Self {
        let start_name = format!("{start:?}").to_lowercase();
        let stderr_path = dir.join(format!("{title}.stderr.log"));
        let stderr_file = || Stdio::from(fs::File::create(&stderr_path).expect("stderr log file"));
        let child = match kind {
            Kind::QtWayland | Kind::QtWaylandFrameless | Kind::QtXwayland => {
                let visibility = match start {
                    Start::Maximized => "Window.Maximized",
                    Start::Fullscreen => "Window.FullScreen",
                    _ => "Window.Windowed",
                };
                let limits = if matches!(start, Start::Fixed) {
                    "minimumWidth: 500; maximumWidth: 500; minimumHeight: 400; maximumHeight: 400"
                        .to_owned()
                } else {
                    format!("minimumWidth: {MIN_WIDTH}; minimumHeight: {MIN_HEIGHT}")
                };
                let handlers = if self_clamp {
                    format!(
                        "; onWidthChanged: if (width < {MIN_WIDTH}) width = {MIN_WIDTH}; \
                         onHeightChanged: if (height < {MIN_HEIGHT}) height = {MIN_HEIGHT}"
                    )
                } else {
                    String::new()
                };
                let flags = if matches!(kind, Kind::QtWaylandFrameless) {
                    "flags: Qt.FramelessWindowHint; "
                } else {
                    ""
                };
                let qml = dir.join(format!("{title}.qml"));
                fs::write(
                    &qml,
                    format!(
                        "import QtQuick\nimport QtQuick.Window\nWindow {{ visible: true; visibility: {visibility}; width: 500; height: 400; \
                         {flags}{limits}; title: \"{title}\"; color: \"white\"{handlers} }}\n"
                    ),
                )
                .unwrap();
                let platform = if matches!(kind, Kind::QtWayland | Kind::QtWaylandFrameless) {
                    "wayland"
                } else {
                    "xcb"
                };
                Command::new("qml6")
                    .arg(&qml)
                    .env("QT_QPA_PLATFORM", platform)
                    .env("QT_QUICK_BACKEND", "software")
                    .stdout(Stdio::null())
                    .stderr(stderr_file())
                    .spawn()
                    .expect("qml6 is part of the kwin-session image")
            }
            Kind::GtkWayland | Kind::GtkXwayland => {
                let script = dir.join("gtk_client.py");
                fs::write(&script, GTK_CLIENT).unwrap();
                let backend = if matches!(kind, Kind::GtkWayland) {
                    "wayland"
                } else {
                    "x11"
                };
                Command::new("python3")
                    .arg(&script)
                    .arg(title)
                    .arg(&start_name)
                    .env("GDK_BACKEND", backend)
                    .stdout(Stdio::null())
                    .stderr(stderr_file())
                    .spawn()
                    .expect("python-gobject is part of the kwin-session image")
            }
        };
        Self(child, stderr_path)
    }

    #[allow(dead_code, reason = "used by wayland_live open_window")]
    pub fn check_alive(&mut self) -> Result<(), String> {
        if let Ok(Some(status)) = self.0.try_wait() {
            let stderr = fs::read_to_string(&self.1).unwrap_or_default();
            return Err(format!("client exited ({status}): {}", stderr.trim()));
        }
        Ok(())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn wait_for<T>(what: &str, mut probe: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + DEADLINE;
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(200));
    }
}

/// A daemon client with the real executable gate (`OwnerProcessOrigin`, the one the app
/// installs), serving the script endpoint. Keep the connection alive: dropping it releases
/// `app.tesseratiling.Tessera.KWin`.
pub fn serving(timeouts: Timeouts) -> (Arc<KWinIpcClient>, zbus::Connection) {
    let origin = OwnerProcessOrigin::for_session_bus().expect("own uid readable from /proc/self");
    serving_with_origin(timeouts, Arc::new(origin))
}

/// Like [`serving`], with another peer gate: a gate that refuses the real compositor shows how
/// the daemon reports an owner that fails verification.
pub fn serving_with_origin(
    timeouts: Timeouts,
    origin: Arc<dyn PeerOrigin>,
) -> (Arc<KWinIpcClient>, zbus::Connection) {
    serve_client(KWinIpcClient::with_origin(timeouts, origin))
}

/// Opens the real endpoint after starting the pre-gate event capture.
pub fn serving_capturing_sequence(timeouts: Timeouts) -> (Arc<KWinIpcClient>, zbus::Connection) {
    let origin = OwnerProcessOrigin::for_session_bus().expect("own uid readable from /proc/self");
    let client = KWinIpcClient::with_origin(timeouts, Arc::new(origin));
    client.capture_wire_sequence();
    serve_client(client)
}

fn serve_client(client: KWinIpcClient) -> (Arc<KWinIpcClient>, zbus::Connection) {
    let client = Arc::new(client);
    let service = match client.serve(zbus::connection::Builder::session()) {
        Ok(service) => service,
        Err(tessera_backend_kwin::KWinIpcError::NameTaken) => {
            tessera_backend_test_support::live_session::exit_unrun(
                env!("CARGO_CRATE_NAME"),
                "private KWin session",
                "KWin service name already taken",
            )
        }
        Err(error) => panic!("claim app.tesseratiling.Tessera.KWin: {error}"),
    };
    (client, service)
}

/// Waits for the script's `Hello`. The script says it once at load, before the daemon may own
/// the name; a window event retries it (the shortest hello backoff), so windows are opened until the session is
/// up.
pub fn await_hello(client: &KWinIpcClient, dir: &std::path::Path, clients: &mut Vec<Client>) {
    wait_for("the script's Hello", || {
        if let Some(refusal) = client.last_refused_hello() {
            eprintln!("last refused Hello: {refusal:?}");
        }
        if client.is_connected() {
            return Some(());
        }
        clients.push(Client::spawn_kind(
            dir,
            Kind::QtWayland,
            Start::Normal,
            &format!("tessera-acc-{}", clients.len()),
        ));
        thread::sleep(Duration::from_secs(2));
        client.is_connected().then_some(())
    });
}

/// Minimizes every window of the shared VM desktop but `ours`: the desktop keeps windows of its
/// own (a maximized file manager covers every point), so only then does a point outside the
/// test's windows hold no window.
#[allow(dead_code, reason = "smoke_kwin_restart places no pointer")]
pub fn clear_desktop(client: &Arc<KWinIpcClient>, ours: &[WindowId]) {
    let epoch = client.epoch();
    let snapshot = client.fetch_snapshot().expect("a snapshot of the desktop");
    let foreign = snapshot
        .windows
        .iter()
        .filter(|w| !ours.contains(&w.window));
    for (op, info) in (1_000..).map(OperationId).zip(foreign) {
        let result = submit_minimize(&mut transport(client), epoch, op, info.window)
            .expect("the minimize is sent");
        assert!(
            matches!(result, OperationResult::Applied { .. }),
            "a foreign window stays on the desktop: {info:?}: {result:?}"
        );
    }
}
