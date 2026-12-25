// SPDX-License-Identifier: GPL-3.0-or-later
//! A real controller serves the preferences session on its control socket: a window process
//! (here a raw client) reads the model, changes a setting through the real change path, hears
//! another window's change as a push, and loses its connection when the controller exits.
//! Runs under a KWin Wayland session (vm-kde); a watchdog bounds every wait.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::remote::{ClientMessage, ServerMessage, decode_server, encode_client};

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[path = "preferences_session_live/count_live.rs"]
mod count_live;
#[path = "preferences_session_live/undo_input.rs"]
mod undo_input;
#[path = "preferences_session_live/undo_live.rs"]
mod undo_live;

/// How long any single step may take before the test gives up.
const WATCHDOG: Duration = Duration::from_secs(40);

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// One window's connection: request lines out, reply and pushed lines in.
struct Window {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
}

impl Window {
    fn connect(socket: &std::path::Path) -> Self {
        let (reader, writer) = common::preferences_control::connect(socket);
        Self { reader, writer }
    }

    fn line(&mut self, last: &str) -> Option<String> {
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Ok(0) => None,
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {
                panic!("preferences session read timed out, last line: {last}")
            }
            Err(e) => panic!("preferences session read failed: {e}"),
            Ok(_) => Some(line.trim().to_owned()),
        }
    }

    fn require_end(&mut self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        let mut last = String::from("<none>");
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(
                !remaining.is_zero(),
                "preferences session read timed out, last line: {last}"
            );
            self.reader
                .get_ref()
                .set_read_timeout(Some(remaining))
                .expect("bound the final read");
            let Some(line) = self.line(&last) else { return };
            decode_server(&line).expect("a queued server message before EOF");
            last = line;
        }
    }

    fn send(&mut self, message: &ClientMessage) {
        writeln!(self.writer, "{}", encode_client(message)).expect("writes");
    }

    fn server(&mut self) -> ServerMessage {
        let line = self.line("<none>").expect("the controller answers");
        decode_server(&line).expect("a message of this wire version")
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_real_controller_serves_changes_pushes_and_ends_the_session_with_itself() {
    if !common::test_env::require_profile("preferences_session_live", &["kwin-wayland"]) {
        return;
    }
    let dir = tempfile::tempdir().expect("a temporary directory");
    let config_home = dir.path().join("config");
    let config = config_home.join("tessera");
    std::fs::create_dir_all(&config).expect("a config directory");
    let original = "tiling-enabled: false\nnot-a-setting: 1\n";
    std::fs::write(config.join("tessera.yml"), original).expect("a config");
    // An empty plugin directory is the session with no UI provider (the window is a client).
    let plugins = dir.path().join("no-plugins");
    std::fs::create_dir(&plugins).expect("a plugin directory");
    std::fs::set_permissions(&plugins, std::fs::Permissions::from_mode(0o755)).expect("modes");
    let runtime = dir.path().join("runtime");
    std::fs::create_dir(&runtime).expect("a runtime directory");
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).expect("modes");
    let log = std::fs::File::create(dir.path().join("tessera.log")).expect("a log");
    let mut daemon = Daemon(
        Command::new(env!("CARGO_BIN_EXE_tessera"))
            .arg("--autostart")
            .env("TESSERA_UI_PLUGIN_DIR", &plugins)
            .env("XDG_CURRENT_DESKTOP", "KDE")
            .env("XDG_SESSION_TYPE", "wayland")
            .env("HOME", dir.path())
            .env("XDG_STATE_HOME", dir.path().join("state"))
            .env("XDG_CONFIG_HOME", &config_home)
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("RUST_LOG", "debug")
            .stdout(Stdio::from(log.try_clone().expect("a log handle")))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("the controller starts"),
    );
    let logged = || std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default();

    let socket = runtime.join("tessera-control.sock");
    let deadline = Instant::now() + WATCHDOG;
    while !socket.exists() {
        assert!(
            Instant::now() < deadline,
            "the control socket never appeared; log {}",
            logged()
        );
        assert!(
            daemon.0.try_wait().expect("a status").is_none(),
            "the controller ended early; log {}",
            logged()
        );
        std::thread::yield_now();
    }
    let mode = std::fs::metadata(&socket)
        .expect("the socket")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "only the user may connect");

    // A second window subscribes first and listens.
    let mut listener = Window::connect(&socket);
    listener.send(&ClientMessage::Subscribe);
    let ServerMessage::Model(initial) = listener.server() else {
        panic!("a subscription is answered with the model");
    };
    assert!(
        initial
            .debug
            .file_warnings
            .iter()
            .any(|w| w.row.contains("not-a-setting"))
    );
    assert_eq!(
        std::fs::read_to_string(config.join("tessera.yml")).unwrap(),
        original
    );
    let file = config.join("tessera.yml");
    let mut repair = Window::connect(&socket);
    for (text, accepted) in [("layouts: [tall", false), ("tiling-enabled: false\n", true)] {
        std::fs::write(&file, text).unwrap();
        repair.send(&ClientMessage::Apply(
            PreferencesChange::ReloadConfiguration,
        ));
        let ServerMessage::Applied { result, model } = repair.server() else {
            panic!("expected a reload answer")
        };
        assert_eq!(result.is_ok(), accepted);
        assert_eq!(model.debug.file_warnings.is_empty(), accepted);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
    let target = if initial.main_pane_count == 2 { 3 } else { 2 };

    // The first window changes a setting through the real change path.
    let mut window = Window::connect(&socket);
    window.send(&ClientMessage::Snapshot);
    assert!(matches!(window.server(), ServerMessage::Model(_)));
    window.send(&ClientMessage::Apply(PreferencesChange::SetMainPaneCount(
        target,
    )));
    let ServerMessage::Applied { result, model } = window.server() else {
        panic!("a change is answered with its result");
    };
    assert_eq!(result, Ok(()), "log {}", logged());
    assert_eq!(model.main_pane_count, target);
    let wait_for_save = |target| {
        let wanted = format!("main-pane-count: {target}");
        let deadline = Instant::now() + WATCHDOG;
        loop {
            let saved = std::fs::read_to_string(&file).expect("the config");
            if saved.contains(&wanted) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "the change never reached the configuration file: {saved}; log {}",
                logged()
            );
            std::thread::yield_now();
        }
    };
    wait_for_save(target);

    // The other window hears it.
    // (Earlier pushes of the unchanged model may arrive first: the session also pushes when it
    // observes the window system.)
    loop {
        let ServerMessage::Model(pushed) = listener.server() else {
            panic!("the other window is pushed the model");
        };
        if pushed.main_pane_count == target {
            break;
        }
    }

    // Queue another push before shutdown, without consuming it.
    let last = if target == 2 { 3 } else { 2 };
    window.send(&ClientMessage::Apply(PreferencesChange::SetMainPaneCount(
        last,
    )));
    wait_for_save(last);
    assert!(
        !listener
            .reader
            .fill_buf()
            .expect("a pending push")
            .is_empty()
    );

    // The session ends with the controller.
    daemon.0.kill().expect("stop the controller");
    daemon.0.wait().expect("wait for controller exit");
    listener.require_end(WATCHDOG);
}

#[test]
#[should_panic(expected = "preferences session read timed out")]
fn a_silent_open_session_is_not_eof() {
    let (socket, _open_peer) = UnixStream::pair().unwrap();
    let mut listener = Window {
        writer: socket.try_clone().unwrap(),
        reader: BufReader::new(socket),
    };
    listener.require_end(Duration::from_millis(100));
}

fn session_with_two_pushes() -> (Window, UnixStream) {
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::remote::PreferencesService;

    let (socket, mut peer) = UnixStream::pair().unwrap();
    for page in [None, Some(SectionId::Shortcuts)] {
        writeln!(peer, "{}", PreferencesService::activate_line(page)).unwrap();
    }
    let listener = Window {
        writer: socket.try_clone().unwrap(),
        reader: BufReader::new(socket),
    };
    (listener, peer)
}

#[test]
fn a_session_can_close_after_two_pushes() {
    let (mut listener, peer) = session_with_two_pushes();
    drop(peer);
    listener.require_end(WATCHDOG);
}

#[test]
#[should_panic(expected = "Shortcuts")]
fn an_open_session_reports_the_last_push_on_timeout() {
    let (mut listener, _open_peer) = session_with_two_pushes();
    listener.require_end(Duration::from_millis(100));
}
