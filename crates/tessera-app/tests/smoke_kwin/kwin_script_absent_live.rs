// SPDX-License-Identifier: GPL-3.0-or-later
//! Against the real compositor: the `tessera` daemon starts in the headless `kwin_wayland`
//! session with the KWin script not enabled, is held there for five minutes and must still be
//! running, with the degraded cause in its log; when the script is loaded again the daemon
//! reports the operations it announces. A second test restarts the daemon while the script is
//! gone and looks at the windows once it is back. The `kwin-wayland` live session runs `<this test
//! binary>`; outside that profile it reports UNRUN.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tessera_backend_kwin::protocol::{BUS_NAME, OBJECT_PATH};

#[allow(unused_imports)]
use crate::common;
use crate::integration_restart::{Desktop, Placed, exercise};
use crate::kwin_drag_retile_live::{reload_kwin_script, xwayland_display};
use crate::live_harness::{Controller, tessera};
use common::test_env;

const SCRIPT: &str = "tessera-kwin-wayland";
const HOLD: Duration = Duration::from_secs(300);

/// One `gdbus call` to KWin; its stdout.
pub(super) fn kwin(path: &str, method: &str, args: &[&str]) -> String {
    let out = try_kwin(path, method, args).expect("gdbus runs");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub(super) fn try_kwin(
    path: &str,
    method: &str,
    args: &[&str],
) -> std::io::Result<std::process::Output> {
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
        ])
        .arg(path)
        .args(["--method", method])
        .args(args)
        .output()
}

/// What the daemon says its connected script announces, through its read-only
/// `InspectOperations`; `None` while no daemon serves the endpoint.
pub(super) fn announced(connection: &zbus::Connection) -> Option<Vec<String>> {
    let reply = futures_lite::future::block_on(connection.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some("app.tesseratiling.Tessera.KWin1"),
        "InspectOperations",
        &(),
    ))
    .ok()?;
    let frame: String = reply.body().deserialize().ok()?;
    serde_json::from_str(&frame).ok()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_daemon_holds_without_the_kwin_script_and_reports_what_a_reloaded_script_announces() {
    if !test_env::require_profile("kwin_script_absent_live", &["kwin-wayland"]) {
        return;
    }
    let data = std::path::PathBuf::from(std::env::var("XDG_DATA_HOME").expect("the profile"));
    let config = std::path::PathBuf::from(std::env::var("XDG_CONFIG_HOME").expect("the profile"));
    // Not enabled in `kwinrc` any more (as for a user who never installed it), so KWin does not
    // load it again by itself; then removed from the running KWin.
    let setting = tessera_backend_test_support::kwin_settings::ScriptSetting::live(&config);
    setting.set(false);
    kwin("/KWin", "org.kde.KWin.reconfigure", &[]);
    kwin(
        "/Scripting",
        "org.kde.kwin.Scripting.unloadScript",
        &[SCRIPT],
    );
    // Whatever the removed script still had queued is silent after this.
    std::thread::sleep(Duration::from_secs(10));
    assert!(
        kwin(
            "/Scripting",
            "org.kde.kwin.Scripting.isScriptLoaded",
            &[SCRIPT]
        )
        .contains("false"),
        "KWin still has the script loaded"
    );

    let dir = tempfile::tempdir().expect("a scratch directory");
    let log_path = dir.path().join("tessera.log");
    let log = std::fs::File::create(&log_path).expect("the log file");
    let mut daemon = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &dir.path().join("config"),
        )
        .args(["--autostart", "--tiling-enabled"])
        .env("XDG_CURRENT_DESKTOP", "KDE")
        .stdout(Stdio::from(log.try_clone().expect("the log handle")))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );
    let written = || std::fs::read_to_string(&log_path).unwrap_or_default();

    // The premise: the daemon serves the endpoint and no script is connected to it.
    let client = futures_lite::future::block_on(zbus::connection::Builder::session().build())
        .expect("a bus connection");
    let serving = Instant::now() + Duration::from_secs(60);
    let at_start = loop {
        if let Some(operations) = announced(&client) {
            break operations;
        }
        assert!(
            daemon.alive() && Instant::now() < serving,
            "the daemon never served the KWin endpoint\n--- tessera log ---\n{}",
            written()
        );
        std::thread::sleep(Duration::from_millis(500));
    };
    assert!(
        at_start.is_empty(),
        "a script is connected at the start: {at_start:?}\n--- tessera log ---\n{}",
        written()
    );

    let start = Instant::now();
    while start.elapsed() < HOLD {
        if let Some(status) = daemon.exited_within(Duration::from_secs(1)) {
            panic!(
                "the daemon exited ({status}) after {:?} without the KWin script\n--- tessera log ---\n{}",
                start.elapsed(),
                written()
            );
        }
    }
    eprintln!("--- tessera log ---\n{}", written());
    let degraded =
        tessera_i18n::Localizer::with_locale("en").text("error-app-unavailable-kwin-script");
    assert!(
        written().contains(&degraded),
        "the log must carry {degraded:?}\n--- tessera log ---\n{}",
        written()
    );

    // The script comes back: the daemon, still running, sees what it announces.
    setting.set(true);
    kwin("/KWin", "org.kde.KWin.reconfigure", &[]);
    let script = data
        .join("kwin/scripts")
        .join(SCRIPT)
        .join("contents/code/main.js");
    if !kwin(
        "/Scripting",
        "org.kde.kwin.Scripting.isScriptLoaded",
        &[SCRIPT],
    )
    .contains("true")
    {
        kwin(
            "/Scripting",
            "org.kde.kwin.Scripting.loadScript",
            &[script.to_str().expect("utf-8 path"), SCRIPT],
        );
    } else {
        eprintln!("KWin loaded the script on reconfigure");
    }
    // Not `Script<id>.run`: KWin numbers a new script by its script count, so after an unload the
    // id can name another loaded script's D-Bus object. `start` runs every loaded script not yet running.
    kwin("/Scripting", "org.kde.kwin.Scripting.start", &[]);
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        assert!(
            daemon.alive(),
            "the daemon exited\n--- tessera log ---\n{}",
            written()
        );
        if announced(&client).is_some_and(|operations| !operations.is_empty()) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the reloaded script never connected\n--- tessera log ---\n{}",
            written()
        );
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// The session with XWayland windows, whose frames can be read also while the script is gone.
struct Plasma {
    display: String,
    conn: x11rb::rust_connection::RustConnection,
    root: u32,
    windows: Vec<common::x11_session::TitledWindow>,
}

impl Desktop for Plasma {
    fn open(&mut self, title: &str) {
        let window = common::x11_session::map_titled_window(&self.display, title);
        self.windows
            .push(window.expect("a managed XWayland window"));
    }

    fn windows(&mut self) -> Option<Vec<Placed>> {
        let frame = |id| common::x11_session::read_visible_frame(&self.conn, self.root, id);
        self.windows
            .iter()
            .map(|window| Some((window.id().into(), frame(window.id())?)))
            .collect()
    }

    fn integration_off(&mut self) {
        kwin(
            "/Scripting",
            "org.kde.kwin.Scripting.unloadScript",
            &[SCRIPT],
        );
        let loaded = kwin(
            "/Scripting",
            "org.kde.kwin.Scripting.isScriptLoaded",
            &[SCRIPT],
        );
        assert!(loaded.contains("false"), "KWin keeps the script: {loaded}");
    }

    fn integration_on(&mut self) {
        reload_kwin_script();
    }
}

impl Drop for Plasma {
    fn drop(&mut self) {
        reload_kwin_script();
    }
}

/// Red when the restart is dropped while the script is gone, and when the restarted Tessera
/// leaves the windows as they are.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tessera_restarted_without_the_script_arranges_the_windows_again() {
    use x11rb::connection::Connection;
    if !test_env::require_profile("kwin_script_absent_live", &["kwin-wayland"]) {
        return;
    }
    let display = xwayland_display();
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap_or_else(|error| {
        tessera_backend_test_support::live_session::exit_unrun(
            "kwin_script_absent_live",
            "XWayland",
            &error.to_string(),
        )
    });
    let root = conn.setup().roots[screen].root;
    reload_kwin_script();
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut desktop = Plasma {
        display,
        conn,
        root,
        windows: Vec::new(),
    };
    exercise(&mut desktop, dir.path(), |config| {
        let binary = common::cli::cli_test_binary();
        let binary = binary.to_str().expect("UTF-8 executable path");
        let mut command = tessera(binary, env!("CARGO_TARGET_TMPDIR"), config);
        command.env("XDG_CURRENT_DESKTOP", "KDE");
        command
    });
}
