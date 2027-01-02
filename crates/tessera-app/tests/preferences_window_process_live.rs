// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced layer-shell daemon opens its preferences window as its own process: an open spawns
//! it (the daemon's own executable), a second open while it lives spawns nothing, a closed
//! window is respawned, and the daemon's exit takes the window with it. Runs under a KWin
//! Wayland session (vm-kde); a watchdog bounds every wait.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::remote::{ClientMessage, ServerMessage, decode_server, encode_client};

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

const WATCHDOG: Duration = Duration::from_secs(40);

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The pids of the daemon's children that are preferences window processes.
fn windows_of(daemon: u32) -> Vec<u32> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").expect("proc").flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        // "pid (comm) S ppid ...": the parent follows the last ')'.
        let ppid = stat
            .rsplit(')')
            .next()
            .and_then(|rest| rest.split_whitespace().nth(1))
            .and_then(|p| p.parse::<u32>().ok());
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        if ppid == Some(daemon)
            && cmdline
                .split(|byte| *byte == 0)
                .any(|arg| arg == b"--preferences-window")
        {
            found.push(pid);
        }
    }
    found
}

fn until<T>(what: &str, log: &dyn Fn() -> String, mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + WATCHDOG;
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(
            Instant::now() < deadline,
            "timed out: {what}; log {}",
            log()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A second preferences session beside the window's: it subscribes, so it hears every push the
/// daemon sends the window (the model, the activation), and it changes a setting the way the
/// window's own `RemoteSession` does.
struct Probe {
    writer: UnixStream,
    lines: std::io::Lines<BufReader<UnixStream>>,
}

impl Probe {
    fn connect(socket: &std::path::Path) -> Self {
        let stream = UnixStream::connect(socket).expect("the control socket accepts");
        stream.set_read_timeout(Some(WATCHDOG)).expect("timeout");
        let mut writer = stream.try_clone().expect("handle");
        writeln!(writer, r#"{{"op":"preferences_session"}}"#).expect("writes");
        let mut lines = BufReader::new(stream).lines();
        let ack = lines.next().expect("an ack").expect("reads");
        assert!(ack.contains(r#""ok":true"#), "{ack}");
        Self { writer, lines }
    }

    fn send(&mut self, message: &ClientMessage) {
        writeln!(self.writer, "{}", encode_client(message)).expect("writes");
    }

    fn next(&mut self) -> ServerMessage {
        let line = self.lines.next().expect("a line").expect("reads");
        decode_server(&line).expect("a server message")
    }
}

fn open(socket: &std::path::Path, log: &dyn Fn() -> String) {
    let stream = UnixStream::connect(socket).expect("the control socket accepts");
    stream.set_read_timeout(Some(WATCHDOG)).expect("timeout");
    let mut writer = stream.try_clone().expect("handle");
    writeln!(writer, r#"{{"op":"open_preferences"}}"#).expect("writes");
    let mut ack = String::new();
    let read = BufReader::new(stream).read_line(&mut ack);
    assert!(read.is_ok(), "no answer: {read:?}; log {}", log());
    assert!(ack.contains(r#""ok":true"#), "{ack}");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_iced_daemon_spawns_reuses_respawns_and_reaps_its_preferences_window() {
    if !common::test_env::require_profile("preferences_window_process_live", &["kwin-wayland"]) {
        return;
    }
    let dir = tempfile::tempdir().expect("a temporary directory");
    let config_home = dir.path().join("config");
    std::fs::create_dir_all(config_home.join("tessera")).expect("a config directory");
    std::fs::write(
        config_home.join("tessera/tessera.yml"),
        "tiling-enabled: false\n",
    )
    .expect("a config");
    let runtime = dir.path().join("runtime");
    std::fs::create_dir(&runtime).expect("a runtime directory");
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).expect("modes");
    let log = std::fs::File::create(dir.path().join("tessera.log")).expect("a log");
    let daemon_pid = std::cell::Cell::new(0u32);
    let logged = || {
        let log = std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default();
        let ps = Command::new("ps")
            .args(["-eo", "pid,ppid,stat,args"])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();
        let lines: Vec<&str> = ps.lines().filter(|l| l.contains("tessera")).collect();
        let mut tasks = String::new();
        let procs: Vec<u32> = std::iter::once(daemon_pid.get())
            .chain(windows_of(daemon_pid.get()))
            .collect();
        for proc in procs {
            if let Ok(entries) = std::fs::read_dir(format!("/proc/{proc}/task")) {
                for entry in entries.flatten() {
                    let read = |name: &str| {
                        std::fs::read_to_string(entry.path().join(name))
                            .unwrap_or_default()
                            .trim()
                            .to_owned()
                    };
                    tasks += &format!(
                        "task {proc}/{} {} wchan={} syscall={}\n",
                        entry.file_name().to_string_lossy(),
                        read("comm"),
                        read("wchan"),
                        read("syscall").split(' ').next().unwrap_or("")
                    );
                }
            }
        }
        format!(
            "{}\n{tasks}--- daemon {} processes:\n{}",
            log.lines()
                .filter(|l| !l.contains("i18n_embed"))
                .collect::<Vec<_>>()
                .join("\n"),
            daemon_pid.get(),
            lines.join("\n")
        )
    };
    // The private runtime directory holds the control socket; the compositor stays reachable
    // through its absolute socket path.
    let wayland = std::path::Path::new(&std::env::var_os("XDG_RUNTIME_DIR").expect("a session"))
        .join(std::env::var_os("WAYLAND_DISPLAY").expect("a Wayland session"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_tessera"));
    command
        .arg("--autostart")
        .env("TESSERA_UI", "iced")
        .env(
            "TESSERA_UI_PLUGIN_DIR",
            ui_plugin::iced_dir(env!("CARGO_TARGET_TMPDIR")),
        )
        .env("XDG_CURRENT_DESKTOP", "KDE")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_STATE_HOME", config_home.join("state"))
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("WAYLAND_DISPLAY", &wayland)
        .env("RUST_LOG", "debug")
        .env("WAYLAND_DEBUG", "1")
        .stdout(Stdio::from(log.try_clone().expect("a log handle")))
        .stderr(Stdio::from(log));
    let mut daemon = Daemon(command.spawn().expect("the daemon starts"));
    let pid = daemon.0.id();
    daemon_pid.set(pid);

    let socket = runtime.join("tessera-control.sock");
    until("the control socket", &logged, || {
        assert!(
            daemon.0.try_wait().expect("a status").is_none(),
            "the daemon ended early; log {}",
            logged()
        );
        socket.exists().then_some(())
    });

    open(&socket, &logged);
    let first = until("the window process", &logged, || {
        windows_of(pid).first().copied()
    });
    // The window is really mapped: the compositor configured an xdg toplevel (only the window
    // process makes one; the daemon draws layer surfaces).
    until("the window to appear", &logged, || {
        let log = std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default();
        let toplevel = log.find("get_toplevel")?;
        log[toplevel..]
            .lines()
            .any(|line| line.contains("xdg_toplevel#") && line.contains(".configure("))
            .then_some(())
    });

    let mut probe = Probe::connect(&socket);
    probe.send(&ClientMessage::Subscribe);
    assert!(matches!(probe.next(), ServerMessage::Model(_)));
    // A setting changed through a session reaches the daemon and its model.
    probe.send(&ClientMessage::Apply(PreferencesChange::SetMainPaneCount(
        3,
    )));
    match probe.next() {
        ServerMessage::Applied { result, model } => {
            assert_eq!(result, Ok(()), "the daemon refused the change");
            assert_eq!(
                model.main_pane_count, 3,
                "the daemon's model did not change"
            );
        }
        other => panic!("expected Applied, got {other:?}; log {}", logged()),
    }
    // A second open activates the live window: the push reaches every subscriber.
    open(&socket, &logged);
    until("the activation push", &logged, || {
        matches!(probe.next(), ServerMessage::Activate(_)).then_some(())
    });
    // The probe is a subscriber: while it lives the daemon sees a window and would activate it
    // instead of respawning the killed one.
    drop(probe);
    open(&socket, &logged);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        windows_of(pid),
        [first],
        "a second open spawns nothing; log {}",
        logged()
    );

    // Closing the window (its process exits): the next open starts a fresh one.
    let _ = Command::new("kill").arg(first.to_string()).status();
    until("the window to exit", &logged, || {
        windows_of(pid).is_empty().then_some(())
    });
    // The daemon notices the dead window's socket asynchronously: an open that races it
    // activates the dead window, so open until a fresh process appears.
    let mut last_open = Instant::now() - Duration::from_secs(5);
    let second = until("the respawned window", &logged, || {
        if last_open.elapsed() >= Duration::from_secs(1) {
            open(&socket, &logged);
            last_open = Instant::now();
        }
        windows_of(pid).first().copied()
    });
    assert_ne!(first, second);

    // The daemon's exit takes the window with it.
    let _ = Command::new("kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .status();
    until("the daemon to exit", &logged, || {
        daemon.0.try_wait().expect("a status")
    });
    until("the window to be reaped", &logged, || {
        std::path::Path::new(&format!("/proc/{second}"))
            .exists()
            .not_then()
    });
}

trait NotThen {
    fn not_then(self) -> Option<()>;
}

impl NotThen for bool {
    fn not_then(self) -> Option<()> {
        (!self).then_some(())
    }
}
