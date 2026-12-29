// SPDX-License-Identifier: GPL-3.0-or-later
//! The whole user flow of the GNOME extension against a REAL GNOME Shell and the real
//! `gnome-extensions` / `gsettings` tools: the `gnome-wayland` live session runs `<this test binary>`.
//! Outside that profile the test reports UNRUN.
//!
//! The container starts its Shell with the extension already copied in; this test replaces that
//! Shell with one that starts from a private, empty data home and a pristine dconf, as the Shell
//! of a user who has never installed the extension. Then, in the order a person does it:
//! `tessera gnome-extension install --yes` while the Shell runs (the Shell has not seen the
//! directory), a Shell restart (the only way GNOME discovers it), `gnome-extensions list/info/enable`,
//! `tessera --autostart` tiling real windows, and `tessera gnome-extension remove --yes` with a check
//! that nothing is left behind. Every observation is printed to stderr.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;

#[allow(unused_imports)]
use crate::common;
use crate::gnome_live;
use crate::live_harness;
use common::test_env;

use gnome_live::{Client, connect_observer, extension_state, observed_frames, shell_answers};
use gnome_live::{socket, wait_for, window_titled};
use live_harness::{Controller, any_overlap};
use tessera_backend_gnome::doubles::shell_process::{is_own_process, start_replacement_shell};
use tessera_backend_gnome::protocol::EXTENSION_UUID;

/// An extension of the user that is not Tessera's.
const SIBLING: &str = "sibling@example.org";

fn say(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
}

/// Leaves the container as `entrypoint.sh` made it for the tests that follow in the same profile:
/// the Shell that was running is replaced by a new one on the same bus (the container's data home
/// and the dconf `enabled-extensions` / `disabled-extensions` it had), so the shipped extension is
/// active again. Runs on a failing test too; it is declared first, so it drops last.
struct RestoreProfile {
    enabled: String,
    disabled: String,
}

impl RestoreProfile {
    fn capture() -> Self {
        Self {
            enabled: setting("enabled-extensions"),
            disabled: setting("disabled-extensions"),
        }
    }
}

impl Drop for RestoreProfile {
    fn drop(&mut self) {
        let unwinding = std::thread::panicking();
        let killed = std::panic::catch_unwind(kill_shells_and_clear);
        for (key, value) in [
            ("enabled-extensions", &self.enabled),
            ("disabled-extensions", &self.disabled),
        ] {
            let (ok, text) =
                capture(Command::new("gsettings").args(["set", "org.gnome.shell", key, value]));
            if !ok {
                say(&format!("restore: gsettings set {key}: {text}"));
            }
        }
        if supervised() {
            let (ok, text) =
                capture(Command::new("systemctl").args(["--user", "start", SUPERVISOR_UNIT]));
            if !ok {
                say(&format!(
                    "restore: systemctl start {SUPERVISOR_UNIT}: {text}"
                ));
            }
        } else {
            start_replacement_shell();
        }
        let back = std::panic::catch_unwind(|| {
            wait_for("the restored Shell on the bus", || {
                shell_answers().then_some(())
            });
            wait_for("the shipped extension active in the restored Shell", || {
                (extension_state() == Some(1.0)).then_some(())
            });
        });
        if !unwinding && (killed.is_err() || back.is_err()) {
            panic!("the profile's Shell could not be restored for the next tests");
        }
    }
}

fn tessera(session: &Session, config: &Path, data: &Path) -> Command {
    let mut command = Command::new(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
    );
    command
        .envs(session.iter().map(|(key, value)| (key, value)))
        .env("XDG_CONFIG_HOME", config)
        .env("XDG_DATA_HOME", data)
        .env("XDG_STATE_HOME", data.join("state"))
        .env("TESSERA_LANG", "en")
        .env_remove("RUST_LOG");
    command
}

/// `gsettings` reads the user's dconf database from `$XDG_CONFIG_HOME/dconf`; the private config
/// home given to `tessera` would show it an empty database, so the real one is linked in. Without
/// it `remove` sees no `disabled-extensions` entry to forget while the Shell's dconf holds it.
fn share_dconf(private_config: &Path) {
    let real = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .expect("HOME or XDG_CONFIG_HOME is set")
        .join("dconf");
    std::os::unix::fs::symlink(real, private_config.join("dconf")).unwrap();
}

/// Runs a command to completion and returns `(success, stdout + stderr)`.
fn capture(command: &mut Command) -> (bool, String) {
    let out = command.output().expect("the tool is part of the image");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text.trim().to_owned())
}

fn gnome_extensions(session: &Session, arguments: &[&str]) -> (bool, String) {
    let result = capture(
        Command::new("gnome-extensions")
            .envs(session.iter().map(|(key, value)| (key, value)))
            .args(arguments),
    );
    say(&format!(
        "$ gnome-extensions {} -> {} | {}",
        arguments.join(" "),
        result.0,
        result.1.replace('\n', " / ")
    ));
    result
}

fn setting(key: &str) -> String {
    let (ok, text) = capture(Command::new("gsettings").args(["get", "org.gnome.shell", key]));
    assert!(ok, "gsettings get {key}: {text}");
    say(&format!("$ gsettings get org.gnome.shell {key} -> {text}"));
    text
}

fn reset_setting(key: &str) {
    let (ok, text) = capture(Command::new("gsettings").args(["reset", "org.gnome.shell", key]));
    assert!(ok, "gsettings reset {key}: {text}");
}

/// The pids of this user's live processes named `comm_prefix…` (zombies do not count). Another
/// user's (the greeter's Shell on a VM) is neither ours to kill nor to wait for.
fn pids_of(comm_prefix: &str) -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let me = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    let mut pids = Vec::new();
    for entry in std::fs::read_dir("/proc")
        .expect("/proc is readable")
        .flatten()
    {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        if !is_own_process(&entry.path()) {
            continue;
        }
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        if std::fs::metadata(entry.path()).map(|m| m.uid()).ok() != me {
            continue;
        }
        // `pid (comm) state ...`: comm may hold spaces and parentheses, so cut at the last `)`.
        let Some((head, tail)) = stat.rsplit_once(')') else {
            continue;
        };
        let alive = tail.trim_start().chars().next().is_some_and(|s| s != 'Z');
        if alive && head.contains(&format!("({comm_prefix}")) {
            pids.push(pid);
        }
    }
    pids
}

/// The systemd user unit that keeps the live session's Shell running on the Linux VM lane
/// (restarting it after a crash). Where it exists it owns the Shell: the test stops it, so a
/// killed Shell is not restarted behind the test's back, and starts it again to restore the
/// profile.
const SUPERVISOR_UNIT: &str = "tessera-live-gnome-shell.service";

fn supervised() -> bool {
    capture(Command::new("systemctl").args(["--user", "cat", SUPERVISOR_UNIT])).0
}

/// Kills every `gnome-shell` (SIGKILL, like a crash), waits for it and its Xwayland, then clears
/// the sockets and locks they leave; all of it belongs to this container alone.
fn kill_shells_and_clear() {
    if supervised() {
        let (ok, text) =
            capture(Command::new("systemctl").args(["--user", "stop", SUPERVISOR_UNIT]));
        assert!(ok, "systemctl stop {SUPERVISOR_UNIT}: {text}");
    }
    for pid in pids_of("gnome-shell") {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    wait_for("the former gnome-shell to exit", || {
        pids_of("gnome-shell").is_empty().then_some(())
    });
    wait_for("Xwayland to exit with it", || {
        pids_of("Xwayland").is_empty().then_some(())
    });
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").expect("the profile sets it"));
    for entry in std::fs::read_dir(&runtime).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("wayland-") || name.starts_with(".mutter-Xwaylandauth.") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    if let Ok(entries) = std::fs::read_dir("/tmp/.X11-unix") {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    for entry in std::fs::read_dir("/tmp").unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(".X") && name.ends_with("-lock") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// A Shell that reads extensions from `data` (and the system directories), headless, two
/// 1920x1080 monitors, as `entrypoint.sh` starts it.
///
/// On about half of the headless starts on vm-gnome the Shell's Xwayland never answers its first
/// client (the Shell and Xwayland idle, measured with a bare `gnome-shell` outside this test), and
/// killing only Xwayland does not help: so an unanswered probe replaces the whole Shell.
fn start_shell(data: &Path, log: &Path) -> Controller {
    for attempt in 1..=8 {
        let (shell, session) = spawn_shell(data, log);
        if xwayland_answers(&session) {
            return finish_start(shell, &session);
        }
        say(&format!(
            "attempt {attempt}: the new Shell's Xwayland did not answer in 10 s; replacing the Shell"
        ));
        drop(shell);
        kill_shells_and_clear();
    }
    panic!("no new Shell had a working Xwayland in 8 attempts");
}

fn spawn_shell(data: &Path, log: &Path) -> (Controller, Session) {
    let log = std::fs::File::create(log).unwrap();
    let child = Command::new("gnome-shell")
        .args(["--headless", "--wayland"])
        .args(["--virtual-monitor", "1920x1080"])
        .args(["--virtual-monitor", "1920x1080"])
        // A Shell takes the session the user manager would give it, not the test harness's: with
        // `GDK_BACKEND`, `QT_QPA_PLATFORM`, a stale `WAYLAND_DISPLAY` or `DISPLAY` of the Shell it
        // replaces inherited, its Xwayland never answered on vm-gnome.
        .env_clear()
        .envs(
            [
                "HOME",
                "PATH",
                "LANG",
                "USER",
                "LOGNAME",
                "XDG_RUNTIME_DIR",
                "DBUS_SESSION_BUS_ADDRESS",
                "DBUS_SYSTEM_BUS_ADDRESS",
            ]
            .iter()
            .filter_map(|k| std::env::var_os(k).map(|v| (*k, v))),
        )
        .env("XDG_DATA_HOME", data)
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("gnome-shell is part of the gnome-session image");
    let shell = Controller(child);
    wait_for("the new Shell to answer on the bus", || {
        shell_answers().then_some(())
    });
    (shell, adopt_session())
}

/// Xwayland starts on demand: until it answers a client, the extension service fails to open the
/// display and the bus does not retry.
fn xwayland_answers(session: &Session) -> bool {
    Command::new("timeout")
        .args(["10", "xprop", "-root", "-len", "1"])
        .envs(session.iter().map(|(k, v)| (*k, v.as_str())))
        .output()
        .is_ok_and(|out| out.status.success())
}

fn finish_start(shell: Controller, session: &Session) -> Controller {
    // `org.gnome.Shell.Extensions` is a separate gjs service that the bus activates, itself or
    // through the user manager, with the environment of the Shell this one replaces. Hand both the
    // new session.
    let assignments: Vec<String> = session.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let (ok, text) = capture(
        Command::new("dbus-update-activation-environment")
            .arg("--systemd")
            .args(&assignments),
    );
    assert!(ok, "dbus-update-activation-environment: {text}");
    // The Shell scans extensions and answers Extensions calls shortly after it owns its name.
    // Every attempt is bounded: a call the service never answers must fail the wait, not hang it.
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let (ok, text) = capture(Command::new("timeout").args(["10", "gnome-extensions", "list"]));
        if ok {
            return shell;
        }
        if Instant::now() >= end {
            let manager = capture(Command::new("systemctl").args(["--user", "show-environment"])).1;
            panic!(
                "timed out waiting for the Shell's extension service; last `gnome-extensions list`: {text}\nuser manager environment: {manager}"
            );
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The variables (name, value) that point a client at the new Shell's session.
type Session = Vec<(&'static str, String)>;

/// The sockets the new Shell created, for every client this test starts to be given.
fn adopt_session() -> Session {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap());
    let in_runtime = |prefix: &str, skip: &str| -> Option<String> {
        std::fs::read_dir(&runtime)
            .ok()?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|n| n.starts_with(prefix) && !n.ends_with(skip))
    };
    let wayland = wait_for("the new Shell's Wayland socket", || {
        in_runtime("wayland-", ".lock")
    });
    let auth = wait_for("the new Xwayland auth file", || {
        in_runtime(".mutter-Xwaylandauth.", ".lock")
    });
    let display = wait_for("the new Xwayland display", || {
        let mut names: Vec<String> = std::fs::read_dir("/tmp/.X11-unix")
            .ok()?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with('X'))
            .collect();
        names.sort();
        names.first().map(|n| format!(":{}", &n[1..]))
    });
    say(&format!("new session: {wayland} {display} {auth}"));
    vec![
        ("WAYLAND_DISPLAY", wayland),
        ("DISPLAY", display),
        ("XAUTHORITY", runtime.join(auth).display().to_string()),
    ]
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn install_enable_tile_and_remove_the_extension_on_a_real_gnome_shell() {
    if !test_env::require_profile("gnome_extension_live", &["gnome-wayland"]) {
        return;
    }
    if !tessera_backend_test_support::live_session::throwaway_shell("gnome_extension_live") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("tessera-gnome-ext-{}", std::process::id()));
    let data = dir.join("data");
    let config = dir.join("config");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    share_dconf(&config);
    let _restore = RestoreProfile::capture();
    let extension_dir = data.join("gnome-shell/extensions").join(EXTENSION_UUID);
    // The Shell below reads this data home, so the test binaries are admitted there.
    gnome_live::admit_in(&data);

    // A user who never installed the extension: pristine settings, a Shell with an empty data home.
    kill_shells_and_clear();
    reset_setting("enabled-extensions");
    reset_setting("disabled-extensions");
    // Another extension the user keeps disabled, and its directory: remove must leave both alone.
    let (ok, text) = capture(Command::new("gsettings").args([
        "set",
        "org.gnome.shell",
        "disabled-extensions",
        &format!("['{SIBLING}']"),
    ]));
    assert!(ok, "gsettings set disabled-extensions: {text}");
    let sibling_dir = data.join("gnome-shell/extensions").join(SIBLING);
    std::fs::create_dir_all(&sibling_dir).unwrap();
    std::fs::write(sibling_dir.join("marker"), "not ours").unwrap();
    let first_shell = start_shell(&data, &dir.join("shell-1.log"));
    let session = adopt_session();
    let (_, listed) = gnome_extensions(&session, &["list"]);
    assert!(
        !listed.contains(EXTENSION_UUID),
        "control: the fresh Shell already lists the extension: {listed}"
    );

    // install --yes while the Shell runs: the files land, the Shell has not seen the directory,
    // so the real `gnome-extensions enable` refuses and the command says what to do instead.
    let (ok, install) =
        capture(tessera(&session, &config, &data).args(["gnome-extension", "install", "--yes"]));
    say(&format!(
        "$ tessera gnome-extension install --yes -> {ok} | {install}"
    ));
    assert!(ok, "install --yes must succeed: {install}");
    assert!(
        install
            .contains(&tessera_i18n::Localizer::with_locale("en").text("cli-gnome-ext-next-login")),
        "{install}"
    );
    assert!(
        extension_dir.join("extension.js").is_file()
            && extension_dir.join("metadata.json").is_file(),
        "install left no files in {extension_dir:?}"
    );
    let (info_ok, _) = gnome_extensions(&session, &["info", EXTENSION_UUID]);
    assert!(
        !info_ok,
        "control: a running Shell cannot know the new directory"
    );
    assert!(setting("enabled-extensions").contains(EXTENSION_UUID));
    assert!(!setting("disabled-extensions").contains(EXTENSION_UUID));
    let (ok, removed) =
        capture(tessera(&session, &config, &data).args(["gnome-extension", "remove", "--yes"]));
    assert!(ok, "{removed}");
    assert!(setting("disabled-extensions").contains(SIBLING));
    assert!(!extension_dir.exists());
    for key in ["enabled-extensions", "disabled-extensions"] {
        assert!(!setting(key).contains(EXTENSION_UUID));
    }
    let (ok, installed) =
        capture(tessera(&session, &config, &data).args(["gnome-extension", "install", "--yes"]));
    assert!(ok, "{installed}");
    // The only way GNOME discovers it: a new Shell.
    drop(first_shell);
    drop(session);
    kill_shells_and_clear();
    let _second_shell = start_shell(&data, &dir.join("shell-2.log"));
    let session = adopt_session();

    let (_, listed) = gnome_extensions(&session, &["list"]);
    assert!(
        listed.contains(EXTENSION_UUID),
        "the new Shell must list the installed extension: {listed}"
    );
    wait_for("the extension ACTIVE in the Shell", || {
        (extension_state() == Some(1.0)).then_some(())
    });
    let (_, info) = gnome_extensions(&session, &["info", EXTENSION_UUID]);
    assert!(
        info.contains("Enabled: Yes") && info.contains("State: ACTIVE"),
        "info must report ENABLED and ACTIVE: {info}"
    );
    // dconf applies the Shell's write asynchronously: a fresh `gsettings get` may still read the
    // old value for a moment, so the key is polled instead of read once.
    wait_for("enabled-extensions to list the extension", || {
        setting("enabled-extensions")
            .contains(EXTENSION_UUID)
            .then_some(())
    });

    // status, as the user's own command reports it
    let (ok, status) =
        capture(tessera(&session, &config, &data).args(["gnome-extension", "status"]));
    assert!(
        ok && status.contains("matches this Tessera build"),
        "status: {status}"
    );

    // tessera --autostart tiling real windows through the extension just enabled
    let titles = ["tessera-ext-a", "tessera-ext-b", "tessera-ext-x"];
    let _windows = [
        Client::spawn(&session, &dir, titles[0]),
        Client::spawn(&session, &dir, titles[1]),
        Client::spawn_x11(&session, &dir, titles[2]),
    ];
    // The observer is read-only and holds no controller slot, so it can read the Shell next to
    // the daemon; the frames afterwards come from a fresh observer, by window id.
    let (mut observer, _epoch) = connect_observer(&socket());
    let ids: Vec<u64> = titles
        .iter()
        .map(|title| window_titled(&mut observer, title).window.raw())
        .collect();
    let frames_of = |observer: &mut tessera_backend_gnome::GnomeIpcClient| -> Vec<Rect> {
        titles
            .iter()
            .map(|title| window_titled(observer, title).frame)
            .collect()
    };
    frames_of(&mut observer);
    std::thread::sleep(Duration::from_millis(2000));
    let before = frames_of(&mut observer);
    assert!(
        any_overlap(&before),
        "control: already apart without Tessera: {before:?}"
    );
    drop(observer);
    std::fs::create_dir_all(config.join("tessera")).unwrap();
    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let mut daemon = tessera(&session, &config, &data);
    common::ui_plugin::provide(&mut daemon, env!("CARGO_TARGET_TMPDIR"));
    let controller = Controller(
        daemon
            .args(["--autostart", "--tiling-enabled", "--log"])
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("the tessera binary starts"),
    );
    let tiled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for("the three windows tiled apart", || {
            let frames = observed_frames(&socket(), &ids)?;
            let moved = frames.iter().zip(&before).filter(|(a, b)| a != b).count();
            (!any_overlap(&frames) && moved >= 2).then_some(frames)
        })
    }));
    let Ok(after) = tiled else {
        let log = std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default();
        panic!(
            "tessera did not tile on the freshly enabled extension\nbefore: {before:?}\n--- log ---\n{log}"
        );
    };
    say(&format!(
        "frames before: {before:?}\nframes after:  {after:?}"
    ));
    drop(controller);
    drop(_windows);

    // The real `gnome-extensions disable`: the Shell stops the extension (state, dconf and socket
    // all say so); then `enable` brings it back for the remove below. Enabling an extension the
    // Shell does not know is refused with a non-zero status, not reported as success.
    let socket_path = socket();
    let (ok, text) = gnome_extensions(&session, &["disable", EXTENSION_UUID]);
    say(&format!("$ gnome-extensions disable -> {ok} | {text}"));
    assert!(ok, "gnome-extensions disable must work: {text}");
    wait_for("the extension's socket to disappear after disable", || {
        (!socket_path.exists()).then_some(())
    });
    let (_, info) = gnome_extensions(&session, &["info", EXTENSION_UUID]);
    say(&format!("info after disable: {info}"));
    assert!(
        info.contains("Enabled: No") && !info.contains("State: ACTIVE"),
        "info must report disabled and not ACTIVE: {info}"
    );
    assert!(!setting("enabled-extensions").contains(EXTENSION_UUID));
    let (ok, text) = gnome_extensions(&session, &["enable", "no-such-extension@example.org"]);
    say(&format!(
        "$ gnome-extensions enable <unknown> -> {ok} | {text}"
    ));
    assert!(!ok, "enabling an unknown extension must fail: {text}");
    let (ok, text) = gnome_extensions(&session, &["enable", EXTENSION_UUID]);
    assert!(ok, "gnome-extensions enable must work again: {text}");
    wait_for("the extension ACTIVE again", || {
        (extension_state() == Some(1.0)).then_some(())
    });

    // remove --yes: files, dconf lists and the socket must all be gone.
    let socket_path = socket();
    assert!(
        socket_path.exists(),
        "control: the extension's socket exists while active"
    );
    let (ok, removal) =
        capture(tessera(&session, &config, &data).args(["gnome-extension", "remove", "--yes"]));
    say(&format!(
        "$ tessera gnome-extension remove --yes -> {ok} | {removal}"
    ));
    assert!(ok, "remove --yes must succeed: {removal}");
    assert!(
        !extension_dir.exists(),
        "the extension directory is still there"
    );
    let enabled = setting("enabled-extensions");
    let disabled = setting("disabled-extensions");
    assert!(
        !enabled.contains(EXTENSION_UUID) && !disabled.contains(EXTENSION_UUID),
        "dconf still names the extension: enabled {enabled} disabled {disabled}"
    );
    wait_for("the extension's socket to disappear", || {
        (!socket_path.exists()).then_some(())
    });
    let (_, status) =
        capture(tessera(&session, &config, &data).args(["gnome-extension", "status"]));
    say(&format!("status after remove: {status}"));
    let (_, shell_view) = gnome_extensions(&session, &["list"]);
    say(&format!(
        "the running Shell still lists after remove: {}",
        shell_view.contains(EXTENSION_UUID)
    ));
    assert!(
        !data
            .join("gnome-shell")
            .join("extensions")
            .join(EXTENSION_UUID)
            .exists(),
        "residue in the data home"
    );
    assert!(
        disabled.contains(SIBLING),
        "remove dropped another extension from disabled-extensions: {disabled}"
    );
    assert_eq!(
        std::fs::read_to_string(sibling_dir.join("marker")).unwrap(),
        "not ours",
        "remove touched the sibling extension directory"
    );
}
