// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers shared by the live GNOME Shell tests (`wayland_live`,
//! `wayland_restart`): GTK client windows, polling, a typed connection to the shipped extension,
//! a raw frame peer (the wire wording the typed client folds away) and the Shell's D-Bus controls.
//! Each of those tests is its own binary, hence its own container run, because some of them
//! disable the extension or replace the Shell.

#![allow(
    dead_code,
    reason = "each live test binary uses its own part of the shared helpers"
)]

use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::GnomeIpcClient;
use crate::connector::{ConnectorState, GnomeConnector};
use crate::protocol::EXTENSION_UUID;
use crate::transport::DefaultPeerVerifier;
use serde_json::{Value, json};
use tessera_backend::facets::WindowInfo;
use tessera_backend::operation::OperationResult;

use super::shell_process::session_xwayland;

pub use tessera_core::timing::LIVE_SESSION_DEADLINE as DEADLINE;
const GNOME_SHELL: &str = "org.gnome.Shell";

/// A GTK4 client with a minimum size, so Mutter has something to clamp against. Under
/// `GDK_BACKEND=x11` it is an XWayland window.
fn window_script() -> String {
    format!(
        r#"
import sys, gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
Gtk.init()
w = Gtk.Window(title=sys.argv[1])
w.set_default_size(500, 400)
w.set_size_request({}, {})
w.present()
GLib.MainLoop().run()
"#,
        MIN_WIDTH, MIN_HEIGHT
    )
}

pub const MIN_WIDTH: u32 = 400;
pub const MIN_HEIGHT: u32 = 300;

/// A GTK4 main window, a modal dialog transient for it (the documented way to ask for a modal) and,
/// as a control, a transient window that is not modal.
const MODAL_PY: &str = r#"
import sys, gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
Gtk.init()
main = Gtk.Window(title=sys.argv[1])
main.set_default_size(500, 400)
main.present()
dialog = Gtk.Window(title=sys.argv[2], modal=True, transient_for=main)
dialog.set_default_size(300, 200)
dialog.present()
plain = Gtk.Window(title=sys.argv[3], transient_for=main)
plain.set_default_size(300, 200)
plain.present()
GLib.MainLoop().run()
"#;

/// `session` with the X11 display and authority of the Shell's own Xwayland where neither it nor this
/// process names them: its command line names the display and the authority file it was started with.
fn with_x11_display<'a>(session: &[(&'a str, String)]) -> Vec<(&'a str, String)> {
    let mut session = session.to_vec();
    let named = |session: &[(&str, String)], key: &str| {
        session.iter().any(|(name, _)| *name == key) || std::env::var_os(key).is_some()
    };
    if !named(&session, "DISPLAY") || !named(&session, "XAUTHORITY") {
        let (display, auth) = session_xwayland()
            .expect("no Xwayland of this user's session is running, so the X11 display is unknown");
        if !named(&session, "DISPLAY") {
            session.push(("DISPLAY", display));
        }
        if !named(&session, "XAUTHORITY") {
            session.push(("XAUTHORITY", auth));
        }
    }
    session
}

/// A client process, killed and reaped on drop.
pub struct Client(Child);

impl Client {
    /// A GTK4 Wayland window titled `title`. `session` names the variables (name, value)
    /// that point the client at its Shell's sockets; empty, the client inherits this process's.
    pub fn spawn(session: &[(&str, String)], dir: &Path, title: &str) -> Self {
        Self::run(
            session,
            dir,
            "window.py",
            &window_script(),
            "wayland",
            &[title],
        )
    }

    /// A GTK4 window on the Shell's XWayland server. The session names the Shell's sockets; where
    /// it names no `DISPLAY` or `XAUTHORITY` (a real session, the GNOME VM) they come from the
    /// running Xwayland of this user.
    pub fn spawn_x11(session: &[(&str, String)], dir: &Path, title: &str) -> Self {
        Self::run(
            &with_x11_display(session),
            dir,
            "window.py",
            &window_script(),
            "x11",
            &[title],
        )
    }

    /// An installed program, with the Shell's XWayland server in reach.
    pub fn spawn_program(program: &str, args: &[&str]) -> Self {
        let child = Command::new(program)
            .args(args)
            .envs(with_x11_display(&[]))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|error| panic!("{program} does not start: {error}"));
        Self(child)
    }

    /// A GTK4 Wayland main window, a modal dialog transient for it, and a non-modal transient window.
    pub fn spawn_modal(
        session: &[(&str, String)],
        dir: &Path,
        main: &str,
        dialog: &str,
        plain: &str,
    ) -> Self {
        Self::run(
            session,
            dir,
            "modal.py",
            MODAL_PY,
            "wayland",
            &[main, dialog, plain],
        )
    }

    fn run(
        session: &[(&str, String)],
        dir: &Path,
        name: &str,
        source: &str,
        backend: &str,
        args: &[&str],
    ) -> Self {
        let script = dir.join(name);
        fs::write(&script, source).unwrap();
        let child = Command::new("python3")
            .arg(&script)
            .args(args)
            .env("GDK_BACKEND", backend)
            .envs(session.iter().map(|(key, value)| (key, value)))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("python3 with GTK4 is part of the gnome-session image");
        Self(child)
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

/// The window titled `title` as the extension lists it, once it appears.
pub fn window_titled(client: &mut GnomeIpcClient, title: &str) -> WindowInfo {
    wait_for(&format!("{title:?} in the snapshot"), || {
        let snapshot = client.fetch_snapshot().ok()?;
        let found = snapshot.windows.iter().find(|info| {
            client
                .window_metadata(info.window)
                .is_some_and(|m| m.title == title)
        });
        found.cloned()
    })
}

/// The window titled `title` as the Shell's inspection lists it, once it appears. Unlike the
/// snapshot, the inspection also lists the windows the tiler leaves alone (dialogs, modals).
pub fn inspected_titled(
    client: &mut GnomeIpcClient,
    title: &str,
) -> crate::protocol::GnomeInspectedWindowDto {
    wait_for(&format!("{title:?} in the inspection"), || {
        client
            .fetch_inspection()
            .ok()?
            .windows
            .into_iter()
            .find(|window| window.title.as_deref() == Some(title))
    })
}

pub fn applied<T: std::fmt::Debug>(result: OperationResult<T>) -> T {
    match result {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("expected an observed Applied, got {other:?}"),
    }
}

/// The extension's socket in the profile's runtime directory.
pub fn socket() -> PathBuf {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").expect("the profile sets it"));
    crate::connector::socket_path(&runtime)
}

pub fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// One dial of the production connector: a single attempt, so no retry hides an absent peer.
pub fn dial(path: &Path, client: &mut GnomeIpcClient) -> ConnectorState {
    admit_once();
    GnomeConnector::new(path.to_path_buf(), uid()).connect(client, &DefaultPeerVerifier)
}

/// The data home of a Shell the test started itself, set at run time by that test.
static ADMIT_IN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Names the data home of a Shell this test started itself, before the first dial: that Shell
/// reads `peers.json` from there, not from the profile's `XDG_DATA_HOME`.
pub fn admit_in(data_home: &Path) {
    ADMIT_IN
        .set(data_home.to_path_buf())
        .expect("the data home is named once, before the first dial");
}

/// The profile's data home: `XDG_DATA_HOME` in the container, `~/.local/share` in a real session
/// (the GNOME VM), which exports none.
pub fn profile_data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME is set")).join(".local/share")
        })
}

/// Keeps this process on the extension's peer list. The extension reads `peers.json` once, when it
/// is enabled, so a missing path is written and the extension reloaded before the handshake.
struct PeersGuard {
    path: PathBuf,
    previous: Option<Vec<u8>>,
}

fn reload_extension() {
    converge_extension(
        "DisableExtension",
        "the extension to read as inactive",
        |state| state == Some(2.0),
    );
    converge_extension(
        "EnableExtension",
        "the extension to be active again",
        |state| state == Some(1.0) && socket().exists(),
    );
}

/// Re-issues one Shell extension call about every 2s until `ready` holds or `DEADLINE` expires.
/// A single `DisableExtension` can be lost on a busy Shell, so one call plus a passive wait burns
/// the deadline; converging retries the command instead. A timeout names the last observed state.
fn converge_extension(method: &str, what: &str, ready: impl Fn(Option<f64>) -> bool) {
    let end = Instant::now() + DEADLINE;
    let mut last_state: Option<f64>;
    let mut last_call = Instant::now() - Duration::from_secs(10);
    let mut calls = 0;
    loop {
        last_state = extension_state();
        if ready(last_state) {
            return;
        }
        if last_call.elapsed() >= Duration::from_secs(2) {
            assert!(extension_call(method), "the Shell refused {method}");
            calls += 1;
            last_call = Instant::now();
        }
        assert!(
            Instant::now() < end,
            "timed out waiting for {what} after {calls} {method} calls (last extension state: {last_state:?})"
        );
        thread::sleep(Duration::from_millis(200));
    }
}

impl PeersGuard {
    fn admit_test_binaries() -> Option<Self> {
        let data_home = ADMIT_IN.get().cloned().unwrap_or_else(profile_data_home);
        let path = data_home.join(format!(
            "gnome-shell/extensions/{EXTENSION_UUID}/peers.json"
        ));
        let previous = fs::read(&path).ok();
        let mut peers: Vec<String> = previous
            .as_deref()
            .and_then(|bytes| serde_json::from_slice(bytes).ok())
            .unwrap_or_default();
        let test_exe = std::env::current_exe()
            .expect("current test executable")
            .canonicalize()
            .expect("canonical test executable");
        // This library is built once for every test crate, so Cargo hands it no
        // `CARGO_BIN_EXE_tessera`: the controller is the `tessera` binary of the profile directory
        // the test binary was built below, when that build has one.
        let controller = test_exe
            .ancestors()
            .skip(1)
            .map(|dir| dir.join("tessera"))
            .find(|path| path.is_file());
        let needed: Vec<String> = std::iter::once(test_exe)
            .chain(controller)
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        // A path already listed may have been written by an earlier run (a headless one shares the
        // home) after this Shell read the file, so the extension is reloaded either way.
        for path in needed {
            if !peers.contains(&path) {
                peers.push(path);
            }
        }
        fs::write(
            &path,
            serde_json::to_vec(&peers).expect("serialize peers.json"),
        )
        .expect("write temporary peers.json");
        reload_extension();
        Some(Self { path, previous })
    }
}

impl Drop for PeersGuard {
    fn drop(&mut self) {
        if let Some(bytes) = &self.previous {
            let _ = fs::write(&self.path, bytes);
        } else {
            let _ = fs::remove_file(&self.path);
        }
        reload_extension();
    }
}

/// Puts this test binary on the extension's peer list for the rest of the process.
pub fn admit_once() {
    // A failed admission is kept as its message: a panicking initializer would poison the lock,
    // and every later test would report the poison instead of the cause.
    static GUARD: std::sync::LazyLock<Result<Option<PeersGuard>, String>> =
        std::sync::LazyLock::new(|| {
            std::panic::catch_unwind(PeersGuard::admit_test_binaries).map_err(|payload| {
                payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                    .unwrap_or_default()
            })
        });
    if let Err(cause) = &*GUARD {
        panic!("admitting the test binaries to the extension failed: {cause}");
    }
}

/// A client handshaken with the shipped extension, and the epoch it was given.
pub fn connect(path: &Path) -> (GnomeIpcClient, u64) {
    let mut client = GnomeIpcClient::new();
    match dial(path, &mut client) {
        ConnectorState::Connected { epoch, .. } => (client, epoch),
        other => panic!("could not connect to the shipped extension: {other:?}"),
    }
}

/// A READ-ONLY observer handshaken with the shipped extension: it holds no controller slot, so it
/// reads the Shell next to a running daemon (a controller `connect` would refuse the daemon).
pub fn connect_observer(path: &Path) -> (GnomeIpcClient, u64) {
    let mut client = GnomeIpcClient::observer();
    match dial(path, &mut client) {
        ConnectorState::Connected { epoch, .. } => (client, epoch),
        other => panic!("could not observe the shipped extension: {other:?}"),
    }
}

/// A peer that speaks the extension's wire format directly (4-byte big-endian length, JSON), so a
/// test sees the exact frames, wording included, that `GnomeIpcClient` turns into typed results.
pub struct RawPeer {
    path: std::path::PathBuf,
    stream: UnixStream,
    /// The session token of the ack; every later frame carries it.
    token: Option<String>,
}

impl RawPeer {
    pub fn connect(path: &Path) -> Self {
        let stream = UnixStream::connect(path).expect("the extension's socket accepts us");
        stream.set_read_timeout(Some(DEADLINE)).unwrap();
        Self {
            path: path.to_path_buf(),
            stream,
            token: None,
        }
    }

    pub fn send(&mut self, op: &str, payload: Value) {
        let mut frame = json!({ "op": op, "payload": payload });
        if let Some(token) = &self.token {
            frame["token"] = Value::from(token.as_str());
        }
        let body = serde_json::to_vec(&frame).unwrap();
        let mut frame = u32::try_from(body.len()).unwrap().to_be_bytes().to_vec();
        frame.extend_from_slice(&body);
        self.stream
            .write_all(&frame)
            .expect("a frame to the extension");
    }

    /// The next frame, or the I/O error that ended the connection (EOF included).
    pub fn recv(&mut self) -> std::io::Result<Value> {
        let mut header = [0_u8; 4];
        self.stream.read_exact(&mut header)?;
        let mut body = vec![0_u8; u32::from_be_bytes(header) as usize];
        self.stream.read_exact(&mut body)?;
        Ok(serde_json::from_slice(&body).expect("the extension sends JSON"))
    }

    /// Reads frames until one has `"type": kind`; events in between are skipped. A `refused` frame
    /// is the extension turning the request down (a version mismatch closes the socket right
    /// after it), so it fails here with the extension's reason and the version it expects, rather
    /// than surfacing later as an `UnexpectedEof`. Any other type is skipped, as before.
    pub fn recv_type(&mut self, kind: &str) -> std::io::Result<Value> {
        loop {
            let frame = self.recv()?;
            if frame["type"] == kind {
                return Ok(frame);
            }
            if frame["type"] == "refused" {
                let payload = &frame["payload"];
                let reason = payload["reason"].as_str().unwrap_or("no reason given");
                let expects = payload
                    .get("protocol_version")
                    .map_or_else(String::new, |v| {
                        format!(" (the extension expects protocol_version {v})")
                    });
                panic!(
                    "the extension refused the request while {kind} was awaited: {reason}{expects}"
                );
            }
        }
    }

    /// Handshakes and returns the epoch the extension assigned.
    ///
    /// Speaks the crate's own `PROTOCOL_VERSION`, never a literal: the extension answers a
    /// mismatched version with `refused` and closes the socket, and `recv_type` fails on that
    /// frame with the extension's reason, so a stale version is named rather than surfacing as an
    /// `UnexpectedEof` on the next read.
    ///
    /// A controller that just went away frees its slot when the Shell sees its socket close; a
    /// `Controller already attached` refusal in that window is retried on a new connection.
    pub fn handshake(&mut self) -> u64 {
        let session_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros();
        let session_epoch = u64::try_from(session_epoch).unwrap_or(u64::MAX);
        let give_up = std::time::Instant::now() + DEADLINE;
        loop {
            self.send(
                "handshake",
                json!({
                    "protocol_version": crate::protocol::PROTOCOL_VERSION,
                    "extension_uuid": EXTENSION_UUID,
                    "session_epoch": session_epoch,
                    "supported_operations": [],
                }),
            );
            let frame = loop {
                let frame = self.recv().expect("a handshake answer");
                if frame["type"] == "handshake_ack" || frame["type"] == "refused" {
                    break frame;
                }
            };
            if frame["type"] == "refused"
                && frame["payload"]["reason"] == crate::protocol::REASON_CONTROLLER_BUSY
                && std::time::Instant::now() < give_up
            {
                thread::sleep(std::time::Duration::from_millis(50));
                *self = Self::connect(&self.path.clone());
                continue;
            }
            assert_eq!(frame["type"], "handshake_ack", "handshake refused: {frame}");
            self.token = frame["payload"]["session_token"]
                .as_str()
                .map(str::to_owned);
            assert!(self.token.is_some(), "a v4 ack carries a session token");
            return frame["payload"]["session_epoch"]
                .as_u64()
                .expect("an epoch");
        }
    }
}

/// `gdbus call` on the session bus, with the Shell as the destination.
fn gdbus(object: &str, method: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            GNOME_SHELL,
            "--object-path",
            object,
        ])
        .args(["--method", method])
        .args(args)
        .output()
}

/// Capture the input grab before a test acts and again if it unwinds. Eval is available
/// on the headless test Shell only. A refused probe must preserve the original failure.
pub struct ShellState;

impl ShellState {
    #[must_use]
    pub fn observe() -> Self {
        Self::record("before input");
        Self
    }

    pub fn record(phase: &str) {
        let query = r"(() => {
            const [x, y] = global.get_pointer();
            const monitor = Main.layoutManager.monitors.findIndex(m =>
                x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height);
            return {actionMode: Main.actionMode, modalCount: Main.modalCount, monitor, x, y};
        })()";
        match gdbus("/org/gnome/Shell", "org.gnome.Shell.Eval", &[query]) {
            Ok(out) => eprintln!(
                "Shell {phase}: {}{}",
                String::from_utf8_lossy(&out.stdout).trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            Err(error) => eprintln!("Shell {phase}: {error}"),
        }
    }
}

impl Drop for ShellState {
    fn drop(&mut self) {
        if thread::panicking() {
            Self::record("on failure");
        }
    }
}

/// Whether the Shell answers a Ping on the session bus.
pub fn shell_answers() -> bool {
    gdbus("/org/gnome/Shell", "org.freedesktop.DBus.Peer.Ping", &[])
        .is_ok_and(|out| out.status.success())
}

/// `org.gnome.Shell.Extensions.<method>` for the shipped extension; the reply is `(true,)` when
/// the Shell did what was asked.
pub fn extension_call(method: &str) -> bool {
    let method = format!("org.gnome.Shell.Extensions.{method}");
    let out = gdbus("/org/gnome/Shell", &method, &[EXTENSION_UUID]).expect("gdbus is in the image");
    String::from_utf8_lossy(&out.stdout).contains("true")
}

/// The extension's state number as `GetExtensionInfo` reports it (1 = ACTIVE, 2 = INACTIVE).
pub fn extension_state() -> Option<f64> {
    let out = gdbus(
        "/org/gnome/Shell",
        "org.gnome.Shell.Extensions.GetExtensionInfo",
        &[EXTENSION_UUID],
    )
    .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let tail = text.split("'state': <").nth(1)?;
    tail.split('>').next()?.parse().ok()
}

/// Every window the Shell lists with its frame, as `(id, frame)`, read by a fresh read-only
/// observer; `None` while the extension does not answer (absent, restarting, not admitting us).
/// A new connection per call keeps the poll valid across an extension going away and back.
pub fn observed_windows(path: &Path) -> Option<Vec<(u64, tessera_core::geometry::Rect)>> {
    let mut observer = GnomeIpcClient::observer();
    match dial(path, &mut observer) {
        ConnectorState::Connected { .. } => {}
        _ => return None,
    }
    let snapshot = observer.fetch_snapshot().ok()?;
    Some(
        snapshot
            .windows
            .iter()
            .map(|info| (info.window.raw(), info.frame))
            .collect(),
    )
}

/// The frames of the windows `ids`, in that order, as `observed_windows` reads them; `None` until
/// the Shell lists all of them.
pub fn observed_frames(path: &Path, ids: &[u64]) -> Option<Vec<tessera_core::geometry::Rect>> {
    let windows = observed_windows(path)?;
    ids.iter()
        .map(|wanted| windows.iter().find(|(id, _)| id == wanted).map(|(_, f)| *f))
        .collect()
}
