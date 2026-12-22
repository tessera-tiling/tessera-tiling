// SPDX-License-Identifier: GPL-3.0-or-later
//! A window the system puts in full screen is listed with the "Full screen" state, not as
//! floating, by `open_windows_model` over the session's real backend: KWin (KDE Plasma) and
//! Mutter (GNOME) through their compositor bridge, Win32 on Windows. The X11 case lives in
//! `smoke_xfwm4/open_windows_x11_live.rs`.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, open_windows_model};
use tessera_ui::preferences::{OpenWindows, PlacementState};

const DEADLINE: Duration = Duration::from_secs(30);
const TITLE: &str = "tessera-fullscreen-probe";

struct Client(Child);
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// On a GNOME Shell session the extension serves only listed executables: list this test binary.
#[cfg(target_os = "linux")]
fn admit_live_peer() {
    use tessera_backend_gnome::doubles::gnome_live;
    if gnome_live::shell_answers() {
        gnome_live::admit_once();
    }
}

/// Waits on the backend's wake descriptor for at most `wait`.
#[cfg(unix)]
fn wait_for_session(app: &App, wait: Duration) {
    let timeout = rustix::event::Timespec::try_from(wait).expect("timeout");
    match app.wake_fd() {
        Some(fd) => {
            let _ = rustix::event::poll(
                &mut [rustix::event::PollFd::new(
                    &fd,
                    rustix::event::PollFlags::IN,
                )],
                Some(&timeout),
            );
        }
        None => {
            let _ = rustix::event::poll(&mut [], Some(&timeout));
        }
    }
}

/// Win32 has no wake descriptor: park the thread for at most `wait`.
#[cfg(windows)]
fn wait_for_session(_app: &App, wait: Duration) {
    std::thread::park_timeout(wait);
}

/// A GTK window that asks the compositor for full screen, as F11 of an application does.
#[cfg(target_os = "linux")]
fn spawn_fullscreen(dir: &std::path::Path) -> Client {
    let script = dir.join("fullscreen.py");
    std::fs::write(
        &script,
        r#"import sys, gi
try:
    gi.require_version("Gtk", "4.0")
except ValueError:
    gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
def activate(app):
    win = Gtk.ApplicationWindow(application=app, title=sys.argv[1])
    win.set_default_size(500, 400)
    win.fullscreen()
    win.present()
app = Gtk.Application(application_id="app.tesseratiling.FullscreenProbe")
app.connect("activate", activate)
app.run([])
"#,
    )
    .expect("client script");
    Client(
        Command::new("python3")
            .arg(&script)
            .arg(TITLE)
            // The GL renderer may never map a window on a VM's virtual GPU.
            .env("GSK_RENDERER", "cairo")
            .stdout(Stdio::null())
            .stderr(Stdio::from(
                std::fs::File::create(dir.join("client.stderr.log")).expect("stderr log"),
            ))
            .spawn()
            .expect("python3 with GObject introspection"),
    )
}

/// A borderless window that covers its monitor, as a Win32 application's full screen is.
#[cfg(windows)]
fn spawn_fullscreen(_dir: &std::path::Path) -> Client {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; \
         $f.Text = '{TITLE}'; $f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized'; \
         [System.Windows.Forms.Application]::Run($f)"
    );
    Client(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .stdout(Stdio::null())
            .spawn()
            .expect("powershell.exe"),
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_in_system_full_screen_is_listed_full_screen_live() {
    #[cfg(target_os = "linux")]
    admit_live_peer();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .expect("the session integrations");
    tessera_app::platform::wait_for_integrations();
    let registry = tessera_app::platform::backend_registry().expect("a backend for this session");
    let dir = tempfile::tempdir().expect("temporary directory");
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").expect("config");
    let (mut session, _) =
        App::load_with_registry(config, "en", &registry).expect("the live session loads");

    let mut client = spawn_fullscreen(dir.path());

    let deadline = Instant::now() + DEADLINE;
    let (state, rows) = loop {
        session.handle(Input::Tick).result.expect("tick");
        let OpenWindows::Listed(rows) = open_windows_model(&session, false) else {
            panic!("the session backend must list its windows");
        };
        let state = rows
            .iter()
            .find(|row| row.title.as_deref() == Some(TITLE))
            .and_then(|row| row.placement.as_ref())
            .map(|placement| placement.state);
        if state == Some(PlacementState::FullScreen) {
            return;
        }
        if let Ok(Some(status)) = client.0.try_wait() {
            let stderr = std::fs::read_to_string(dir.path().join("client.stderr.log"));
            panic!("the full-screen client exited ({status}): {stderr:?}");
        }
        if Instant::now() >= deadline {
            break (state, rows);
        }
        wait_for_session(&session, Duration::from_millis(100));
    };
    // A session loaded now reads the window from its snapshot instead of from events.
    drop(session);
    let (mut fresh, _) = App::load_with_registry(dir.path().join("tessera.yml"), "en", &registry)
        .expect("a second live session loads");
    fresh.handle(Input::Tick).result.expect("tick");
    let snapshot = match open_windows_model(&fresh, false) {
        OpenWindows::Listed(rows) => rows
            .into_iter()
            .find(|row| row.title.as_deref() == Some(TITLE))
            .map(|row| row.placement),
        _ => None,
    };
    let stderr = std::fs::read_to_string(dir.path().join("client.stderr.log"));
    panic!(
        "the full-screen window never reached the list as full screen: {state:?} in {rows:#?}; \
         a session loaded after it lists it as {snapshot:?}; client stderr: {stderr:?}"
    );
}
