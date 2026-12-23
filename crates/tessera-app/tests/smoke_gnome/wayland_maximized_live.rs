// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Live Maximized reconcile-diagnostics smoke for GNOME Wayland (`gnome-wayland`) and
//! KDE Plasma Wayland (`kwin-wayland`).
//!
//! Spawns the real `tessera` binary with `layouts: [maximized]` and
//! `RUST_LOG=tessera_app=debug,tessera_app::wiring::frame_conciliation::trace=trace`, maps a
//! normal resizable Wayland client and a non-obeying/capped Wayland client, and asserts the
//! structured diagnostic fields directly from the daemon log:
//! - relayout cause (`relayout=...`)
//! - per-output frame plan (`frame plan given to output`, `output=`, `planned=`, no `Rect {` or `OutputId(`)
//! - normal window settle (`status=Applied`)
//! - non-obeying/capped window give-up (`exhausted=true`) or clamp explanation (`status=Clamped`)
//!
//! Outside the matching Wayland profile each test prints `UNRUN` and returns.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::common;
use crate::live_harness;

use common::test_env;
use live_harness::Controller;

const CONFIG: &str = "\
tiling-enabled: true
layouts: [maximized]
float-small-windows: false
enables-layout-hud: false
enables-layout-hud-on-space-change: false
restore-layouts-on-launch: false
";

const TRACE_FILTER: &str = "tessera_app=debug,tessera_app::wiring::frame_conciliation::trace=trace";
const DEADLINE: Duration = Duration::from_secs(30);

const GNOME_CLIENTS_PY: &str = r#"
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib

app = Gtk.Application(application_id="org.tessera.reconcile.maximized.smoke")

def on_activate(a):
    normal = Gtk.ApplicationWindow(application=a, title="reconcile-normal")
    normal.set_default_size(500, 400)
    normal.present()

    stubborn = Gtk.ApplicationWindow(application=a, title="reconcile-stubborn")
    stubborn.set_default_size(400, 300)
    stubborn.present()

    def revert():
        stubborn.set_default_size(400, 300)
        return True

    GLib.timeout_add(150, revert)

app.connect("activate", on_activate)
app.run(None)
"#;

const KDE_CLIENTS_PY: &str = r#"
import sys
from PyQt6.QtCore import QTimer
from PyQt6.QtWidgets import QApplication, QWidget

app = QApplication(sys.argv)

normal = QWidget()
normal.setWindowTitle("reconcile-normal")
normal.resize(500, 400)
normal.show()

# No declared size limit: KWin reports a declared one and the daemon plans inside it, so only a
# client that just reverts the size ever refuses the frame.
stubborn = QWidget()
stubborn.setWindowTitle("reconcile-stubborn")
stubborn.resize(360, 260)
stubborn.show()

timer = QTimer()
timer.timeout.connect(lambda: stubborn.resize(360, 260))
timer.start(150)

sys.exit(app.exec())
"#;

fn start_daemon(dir: &Path, desktop: &str) -> (Controller, std::path::PathBuf) {
    let config_dir = dir.join("config/tessera");
    std::fs::create_dir_all(&config_dir).expect("create config dir");
    std::fs::write(config_dir.join("tessera.yml"), CONFIG).expect("write config");

    // Headless UI fallback so the smoke does not depend on system GTK/Qt plugin packages.
    let plugins = dir.join("no-plugins");
    std::fs::create_dir(&plugins).expect("create empty plugin dir");
    std::fs::set_permissions(&plugins, std::fs::Permissions::from_mode(0o755))
        .expect("chmod plugin dir");

    let log_path = dir.join("tessera.log");
    let log = std::fs::File::create(&log_path).expect("create log file");
    let child = Command::new(env!("CARGO_BIN_EXE_tessera"))
        .arg("--autostart")
        .env("NO_COLOR", "1")
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("XDG_CURRENT_DESKTOP", desktop)
        .env("XDG_SESSION_TYPE", "wayland")
        .env("TESSERA_UI_PLUGIN_DIR", &plugins)
        .env("TESSERA_LANG", "en")
        .env("RUST_LOG", TRACE_FILTER)
        .stdout(Stdio::from(log.try_clone().expect("clone log fd")))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("spawn tessera");
    (Controller(child), log_path)
}

fn wait_for_shell_connected(log_path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let log = std::fs::read_to_string(log_path).unwrap_or_default();
        if log.contains("connected=true") {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "tessera never connected to the compositor\n--- tessera log ---\n{log}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn wait_for_diagnostics(log_path: &Path, non_obeying_marker: &str) -> String {
    wait_for_client_diagnostics(log_path, non_obeying_marker, None)
}

fn wait_for_client_diagnostics(
    log_path: &Path,
    non_obeying_marker: &str,
    client_err: Option<&Path>,
) -> String {
    let deadline = Instant::now() + DEADLINE;
    loop {
        let log = std::fs::read_to_string(log_path).unwrap_or_default();
        let has_relayout = log.contains("relayout=");
        let has_plan = log.contains("frame plan given to output")
            && log.contains("output=")
            && log.contains("planned=");
        let has_applied = log.contains("status=Applied");
        let has_non_obeying = log.contains(non_obeying_marker);
        if has_relayout && has_plan && has_applied && has_non_obeying {
            return log;
        }
        if Instant::now() >= deadline {
            let clients = client_err
                .map(std::fs::read_to_string)
                .transpose()
                .unwrap_or_default()
                .unwrap_or_default();
            panic!(
                "missing Maximized reconcile diagnostics (relayout={has_relayout}, plan={has_plan}, applied={has_applied}, {non_obeying_marker}={has_non_obeying})\n--- tessera log ---\n{log}\n--- client stderr ---\n{clients}"
            );
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn assert_no_debug_forms(log: &str) {
    for line in log
        .lines()
        .filter(|line| line.contains("frame plan given to output"))
    {
        assert!(
            !line.contains("Rect {") && !line.contains("OutputId("),
            "plan log line must not contain Debug forms: {line}"
        );
    }
}

/// Ensures the VM's KWin session loads the script shipped by this build.
fn reload_kwin_script() {
    use tessera_backend::package::CompositorPackage;
    let home = std::env::var("HOME").expect("HOME");
    let data = std::path::PathBuf::from(
        std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share")),
    );
    tessera_backend_kwin::contracts::KwinCompositorPackage
        .install(&data)
        .expect("install kwin script");
    let gdbus = |path: &str, method: &str, args: &[&str]| {
        let out = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                path,
                "--method",
                method,
            ])
            .args(args)
            .output()
            .expect("gdbus");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.unloadScript",
        &["tessera-kwin-wayland"],
    );
    let main = data.join("kwin/scripts/tessera-kwin-wayland/contents/code/main.js");
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.loadScript",
        &[main.to_str().expect("utf8 path"), "tessera-kwin-wayland"],
    );
    // Not `Script<id>.run`: KWin numbers a new script by its script count, so after an unload the
    // id can name another loaded script's D-Bus object. `start` runs every loaded script not yet running.
    gdbus("/Scripting", "org.kde.kwin.Scripting.start", &[]);
}

/// Temporarily syncs the GNOME Shell extension with this build (the VM image may hold an older
/// copy) and restores the previous files on drop.
struct GnomeExtensionGuard {
    installed: std::path::PathBuf,
    backup: Option<std::path::PathBuf>,
}

impl GnomeExtensionGuard {
    fn sync(dir: &Path) -> Self {
        let home = std::env::var("HOME").expect("HOME");
        let data = std::path::PathBuf::from(
            std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share")),
        );
        let installed = data.join("gnome-shell/extensions/tessera-integration@tesseratiling.app");
        let backup = if installed.exists() {
            let dst =
                installed.with_file_name(format!(".tessera-ext-backup-{}", std::process::id()));
            std::fs::rename(&installed, &dst).expect("back up gnome extension");
            Some(dst)
        } else {
            None
        };
        let guard = Self { installed, backup };
        let out = Command::new(env!("CARGO_BIN_EXE_tessera"))
            .args(["gnome-extension", "install", "--yes"])
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("TESSERA_LANG", "en")
            .output()
            .expect("run tessera gnome-extension install");
        assert!(
            out.status.success(),
            "tessera gnome-extension install failed: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        guard
    }
}

impl Drop for GnomeExtensionGuard {
    fn drop(&mut self) {
        if let Some(backup) = &self.backup {
            let _ = std::fs::remove_dir_all(&self.installed);
            let _ = std::fs::rename(backup, &self.installed);
        }
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gnome_wayland_maximized_reconcile_diagnostics() {
    if !test_env::require_profile("wayland_maximized_live::gnome", &["gnome-wayland"]) {
        return;
    }
    let dir = tempfile::tempdir().expect("scratch dir");
    let _ext_guard = GnomeExtensionGuard::sync(dir.path());
    let (_daemon, log_path) = start_daemon(dir.path(), "GNOME");
    wait_for_shell_connected(&log_path);
    let client_err_path = dir.path().join("gtk-clients.err");
    let err = std::fs::File::create(&client_err_path).expect("create client err file");
    let _clients = Controller(
        Command::new("python3")
            .args(["-c", GNOME_CLIENTS_PY])
            .stdout(Stdio::null())
            .stderr(Stdio::from(err))
            .spawn()
            .expect("spawn GTK4 clients"),
    );
    // Surface client spawn output instead of discarding it when diagnostics never arrive.
    let log = wait_for_client_diagnostics(&log_path, "exhausted=true", Some(&client_err_path));
    assert_no_debug_forms(&log);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_wayland_maximized_reconcile_diagnostics() {
    if !test_env::require_profile("wayland_maximized_live::kde", &["kwin-wayland"]) {
        return;
    }
    reload_kwin_script();
    let dir = tempfile::tempdir().expect("scratch dir");
    let (_daemon, log_path) = start_daemon(dir.path(), "KDE");
    std::thread::sleep(Duration::from_secs(2));
    let _clients = Controller(
        Command::new("python3")
            .args(["-c", KDE_CLIENTS_PY])
            .env("QT_QPA_PLATFORM", "wayland")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn PyQt6 clients"),
    );
    let log = wait_for_diagnostics(&log_path, "exhausted=true");
    assert_no_debug_forms(&log);
}
