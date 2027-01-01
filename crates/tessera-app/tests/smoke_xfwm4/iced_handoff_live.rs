// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_app_test_support::harness::{test_env, ui_plugin, x11_session::ProgramWindow};

const WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(50);
const ACTIONS: [&str; 7] = [
    "cycle-layout",
    "focus-ccw",
    "swap-cw",
    "expand-main",
    "shrink-main",
    "increase-main",
    "decrease-main",
];

struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Session {
    dir: tempfile::TempDir,
    display: String,
}

impl Session {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("private Tessera directories");
        let runtime = dir.path().join("runtime");
        fs::create_dir(&runtime).expect("runtime directory");
        fs::set_permissions(runtime, fs::Permissions::from_mode(0o700)).expect("private runtime");
        let config = dir.path().join("config/tessera");
        fs::create_dir_all(&config).expect("configuration directory");
        fs::write(
            config.join("tessera.yml"),
            "tiling-enabled: true\nfloat-small-windows: false\nenables-layout-hud: false\n",
        )
        .expect("configuration");
        Self {
            dir,
            display: std::env::var("TESSERA_TEST_DISPLAY").expect("private X11 display"),
        }
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
        );
        cmd.env("DISPLAY", &self.display)
            .env_remove("WAYLAND_DISPLAY")
            .env("XDG_CURRENT_DESKTOP", "XFCE")
            .env("XDG_SESSION_TYPE", "x11")
            .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("XDG_RUNTIME_DIR", self.dir.path().join("runtime"))
            .env("TESSERA_LANG", "en")
            .env("TESSERA_UI", "iced")
            .env(
                "TESSERA_UI_PLUGIN_DIR",
                ui_plugin::iced_dir(env!("CARGO_TARGET_TMPDIR")),
            )
            .env("RUST_LOG", "info");
        cmd
    }

    fn spawn(&self, arg: &str, log: &str) -> Process {
        self.launch(self.command().arg(arg), log)
    }

    fn launch(&self, command: &mut Command, log: &str) -> Process {
        let log = File::create(self.dir.path().join(log)).expect("process log");
        Process(
            command
                .stdout(Stdio::from(log.try_clone().expect("stdout log")))
                .stderr(Stdio::from(log))
                .spawn()
                .expect("Tessera starts"),
        )
    }

    fn socket(&self) -> PathBuf {
        self.dir.path().join("runtime/tessera-control.sock")
    }

    fn lock(&self) -> PathBuf {
        self.dir.path().join("runtime/tessera-controller.lock")
    }

    fn ready(&self) -> u64 {
        until(|| {
            self.action("cycle-layout")
                .status
                .success()
                .then(|| fs::metadata(self.socket()).expect("ready listener").ino())
        })
        .expect("controller answers a command")
    }

    fn action(&self, action: &str) -> Output {
        self.command()
            .args(["do", action])
            .output()
            .expect("window command")
    }

    fn log(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    fn windows(&self, pid: u32) -> Vec<String> {
        let output = Command::new("xdotool")
            .env("DISPLAY", &self.display)
            .args([
                "search",
                "--all",
                "--onlyvisible",
                "--pid",
                &pid.to_string(),
                "--name",
                "^Tessera$",
            ])
            .output()
            .expect("xdotool window search");
        String::from_utf8(output.stdout)
            .expect("X11 window IDs")
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn until<T>(mut read: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(value) = read() {
            return Some(value);
        }
        if Instant::now() >= deadline {
            return None;
        }
        sleep(POLL);
    }
}

fn exited(process: &mut Process) -> Option<ExitStatus> {
    process.0.try_wait().expect("process status")
}

#[test]
#[ignore = "live Xfce session"]
fn iced_preferences_reuses_the_ready_controller() {
    if !test_env::require_profile("iced_preferences_reuses_the_ready_controller", &["x11"]) {
        return;
    }
    let session = Session::new();
    let mut controller = session.spawn("--autostart", "controller.log");
    let fixtures: Vec<_> = (0..20)
        .map(|i| ProgramWindow::open(&session.display, &format!("iced handoff xterm {i}")))
        .collect::<Option<_>>()
        .expect("20 managed xterms");
    let mut ids: Vec<_> = fixtures.iter().map(ProgramWindow::id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 20);
    assert!(
        until(|| session
            .action("cycle-layout")
            .status
            .success()
            .then_some(()))
        .is_some(),
        "controller never became ready: {}",
        session.log("controller.log")
    );
    let pid = controller.0.id();
    let inode = || {
        fs::metadata(session.socket())
            .ok()
            .map(|metadata| metadata.ino())
    };
    let original = inode().expect("ready controller's socket");
    for _ in 0..2 {
        let mut launch = session.spawn("--preferences", "launch.log");
        let status = until(|| exited(&mut launch));
        let serving_during = inode();
        let replacement_windows = session.windows(launch.0.id());
        if status.is_none() {
            let launched_pid = launch.0.id().to_string();
            assert!(
                Command::new("kill")
                    .args(["-TERM", &launched_pid])
                    .status()
                    .expect("terminate the timed-out launch")
                    .success()
            );
            until(|| exited(&mut launch)).expect("timed-out launch stops");
        }
        let serving_after = inode();
        let visible = if status.is_some_and(|status| status.success()) {
            until(|| {
                let windows = session.windows(pid);
                (!windows.is_empty()).then_some(windows)
            })
        } else {
            None
        };
        // The window commands act on a tiled window, not on Preferences.
        assert!(
            Command::new("xdotool")
                .env("DISPLAY", &session.display)
                .args(["windowactivate", "--sync", &ids[0].to_string()])
                .status()
                .expect("focus a managed fixture window")
                .success()
        );
        let actions = ACTIONS.map(|action| (action, session.action(action)));
        let failures: Vec<_> = actions
            .iter()
            .filter(|(_, out)| !out.status.success())
            .map(|(action, out)| (*action, String::from_utf8_lossy(&out.stderr)))
            .collect();
        assert!(
            status.is_some_and(|status| status.success())
                && serving_during == Some(original)
                && serving_after == Some(original)
                && failures.is_empty(),
            "handoff status {status:?}; listener inode before={original}, during={serving_during:?}, after={serving_after:?}; original pid={pid}; launch pid={}; failed commands={failures:?}; launch windows={replacement_windows:?}\ncontroller log:\n{}\nlaunch log:\n{}",
            launch.0.id(),
            session.log("controller.log"),
            session.log("launch.log")
        );
        assert!(
            exited(&mut controller).is_none(),
            "original controller exited"
        );
        let visible = visible.expect("the controller's Preferences window is visible");
        assert_eq!(visible.len(), 1);
        assert!(replacement_windows.is_empty());
    }
}

#[test]
#[ignore = "live Xfce session"]
fn iced_preferences_cold_start_opens_the_window() {
    if !test_env::require_profile("iced_preferences_cold_start_opens_the_window", &["x11"]) {
        return;
    }
    let session = Session::new();
    let mut controller = session.spawn("--preferences", "controller.log");
    assert!(
        until(|| {
            (session.windows(controller.0.id()).len() == 1 && session.socket().exists())
                .then_some(())
        })
        .is_some(),
        "cold start did not open Preferences: {}",
        session.log("controller.log")
    );
    assert!(
        exited(&mut controller).is_none(),
        "cold start did not keep the controller running"
    );
}

/// Red when the program crashes on its way out, with its window open or without one.
#[test]
#[ignore = "live Xfce session"]
fn iced_program_quits_with_exit_code_zero() {
    if !test_env::require_profile("iced_program_quits_with_exit_code_zero", &["x11", "all"]) {
        return;
    }
    for (start, windows) in [("--preferences", 1), ("--autostart", 0)] {
        let session = Session::new();
        let mut program = session.spawn(start, "program.log");
        session.ready();
        let pid = program.0.id();
        assert!(
            until(|| (session.windows(pid).len() == windows).then_some(())).is_some(),
            "{start} does not show {windows} windows: {}",
            session.log("program.log")
        );
        let asked = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
        assert!(asked.expect("ask the program to quit").success());
        let status = until(|| exited(&mut program)).expect("the program ends");
        assert_eq!(
            status.code(),
            Some(0),
            "{start} ends with {status}: {}",
            session.log("program.log")
        );
    }
}

#[test]
#[ignore = "live Xfce session"]
fn iced_preferences_refused_handoff_does_not_start_a_controller() {
    if !test_env::require_profile(
        "iced_preferences_refused_handoff_does_not_start_a_controller",
        &["x11"],
    ) {
        return;
    }
    let session = Session::new();
    let owner = File::create(session.lock()).expect("owner lock file");
    owner
        .try_lock()
        .expect("the refusing owner holds the claim");
    let socket = session.socket();
    let listener = UnixListener::bind(&socket).expect("live control listener");
    listener.set_nonblocking(true).expect("nonblocking accept");
    let original = fs::metadata(&socket).expect("listener metadata").ino();
    let mut launch = session.spawn("--preferences", "launch.log");
    let stream = until(|| listener.accept().ok().map(|(stream, _)| stream));
    if let Some(mut stream) = stream {
        stream.set_read_timeout(Some(WAIT)).expect("bounded read");
        let mut request = String::new();
        BufReader::new(&stream)
            .read_line(&mut request)
            .expect("handoff request");
        let request: serde_json::Value = serde_json::from_str(&request).expect("JSON request");
        assert_eq!(request["op"], "open_preferences");
        writeln!(stream, r#"{{"ok":false,"error":"refused by test owner"}}"#)
            .expect("refusal reply");
    }
    let log = session.log("launch.log");
    assert!(
        until(|| exited(&mut launch)).is_some_and(|status| !status.success()),
        "refused handoff must exit with failure, not run a controller: {log}"
    );
    assert_eq!(
        fs::metadata(socket)
            .expect("owner keeps its listener")
            .ino(),
        original
    );
    assert!(session.windows(launch.0.id()).is_empty());
}

#[test]
#[ignore = "live Xfce session"]
fn iced_duplicate_autostart_keeps_the_controller() {
    if !test_env::require_profile("iced_duplicate_autostart_keeps_the_controller", &["x11"]) {
        return;
    }
    let session = Session::new();
    let mut owner = session.spawn("--autostart", "owner.log");
    let original = session.ready();
    let mut duplicate = session.spawn("--autostart", "duplicate.log");
    let exit = until(|| exited(&mut duplicate));
    let current = fs::metadata(session.socket()).expect("listener").ino();
    assert!(
        exit.is_some_and(|exit| exit.success()) && current == original,
        "duplicate exit={exit:?}; original listener={original}; current listener={current}"
    );
    assert!(exited(&mut owner).is_none());
    assert!(session.action("cycle-layout").status.success());
}

#[test]
#[ignore = "live Xfce session"]
fn iced_simultaneous_preferences_starts_share_one_controller() {
    if !test_env::require_profile(
        "iced_simultaneous_preferences_starts_share_one_controller",
        &["x11"],
    ) {
        return;
    }
    let session = Session::new();
    let mut first = session.spawn("--preferences", "first.log");
    let mut second = session.spawn("--preferences", "second.log");
    let (exit, winner, loser) = until(|| {
        if let Some(exit) = exited(&mut first) {
            Some((exit, second.0.id(), first.0.id()))
        } else {
            exited(&mut second).map(|exit| (exit, first.0.id(), second.0.id()))
        }
    })
    .expect("one launch acknowledges instead of becoming a controller");
    assert!(exit.success());
    assert!(until(|| (session.windows(winner).len() == 1).then_some(())).is_some());
    assert!(session.windows(loser).is_empty());
    session.ready();
}

#[test]
#[ignore = "live Xfce session"]
fn iced_cold_start_reclaims_a_dead_controllers_lock() {
    if !test_env::require_profile("iced_cold_start_reclaims_a_dead_controllers_lock", &["x11"]) {
        return;
    }
    let session = Session::new();
    let mut first = session.spawn("--autostart", "first.log");
    let original = session.ready();
    first.0.kill().expect("kill the fixture controller");
    first.0.wait().expect("reap the fixture controller");
    assert!(
        session.lock().exists(),
        "a killed controller leaves its lock file"
    );
    let mut replacement = session.spawn("--preferences", "replacement.log");
    assert_ne!(session.ready(), original);
    assert!(until(|| (session.windows(replacement.0.id()).len() == 1).then_some(())).is_some());
    assert!(exited(&mut replacement).is_none());
}

#[test]
#[ignore = "live Xfce session"]
fn iced_relaunch_waits_for_the_predecessor_claim() {
    if !test_env::require_profile("iced_relaunch_waits_for_the_predecessor_claim", &["x11"]) {
        return;
    }
    let session = Session::new();
    let mut first = session.spawn("--autostart", "first.log");
    let original = session.ready();
    let mut replacement = session.launch(
        session
            .command()
            .arg("--autostart")
            .env("TESSERA_RELAUNCH", "1"),
        "replacement.log",
    );
    assert!(
        until(|| session
            .log("replacement.log")
            .contains("uses the iced provider")
            .then_some(()))
        .is_some()
    );
    sleep(Duration::from_millis(500));
    assert_eq!(
        fs::metadata(session.socket())
            .expect("predecessor listener")
            .ino(),
        original
    );
    assert!(
        exited(&mut replacement).is_none(),
        "the relaunch must wait for the predecessor"
    );
    first.0.kill().expect("end the fixture predecessor");
    first.0.wait().expect("reap the fixture predecessor");
    assert_ne!(session.ready(), original);
    assert!(exited(&mut replacement).is_none());
}

#[rstest::rstest]
#[case::autostart("--autostart")]
#[case::preferences("--preferences")]
#[ignore = "live Xfce session"]
fn iced_start_waits_for_an_unreachable_predecessor(#[case] arg: &str) {
    if !test_env::require_profile("iced_start_waits_for_an_unreachable_predecessor", &["x11"]) {
        return;
    }
    let session = Session::new();
    let predecessor = File::create(session.lock()).expect("predecessor lock file");
    predecessor.try_lock().expect("predecessor holds the claim");
    let mut replacement = session.spawn(arg, "replacement.log");
    assert!(
        until(|| session
            .log("replacement.log")
            .contains("uses the iced provider")
            .then_some(()))
        .is_some()
    );
    sleep(Duration::from_millis(500));
    assert!(
        !session.socket().exists(),
        "the predecessor still holds the claim"
    );
    drop(predecessor);
    let found = until(|| {
        if let Some(status) = exited(&mut replacement) {
            panic!(
                "{arg} exited instead of taking over: {status}; {}",
                session.log("replacement.log")
            );
        }
        (session.socket().exists() && session.action("cycle-layout").status.success()).then_some(())
    });
    assert!(
        found.is_some(),
        "{arg} never took over: {}",
        session.log("replacement.log")
    );
    if arg == "--preferences" {
        assert!(until(|| (session.windows(replacement.0.id()).len() == 1).then_some(())).is_some());
    }
}
