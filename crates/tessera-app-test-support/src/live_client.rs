// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows that a live test opens for itself, one implementation for each system.

#[cfg(any(target_os = "linux", windows))]
use std::process::{Child, Command, Stdio};

/// The process of one window. Dropping it closes the window.
#[cfg(any(target_os = "linux", windows))]
pub struct Client(pub Child);

#[cfg(any(target_os = "linux", windows))]
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Opens a GTK window; with `fullscreen` it asks for full screen, as F11 of an application does.
/// `title` is a title, or a title, a minimum width and a minimum height with tabs between them, as
/// for the windows of a test on macOS.
#[cfg(target_os = "linux")]
pub fn spawn(dir: &std::path::Path, title: &str, fullscreen: bool) -> std::io::Result<Client> {
    let name = title.split('\t').next().unwrap_or(title);
    let script = dir.join(format!("{name}.py"));
    std::fs::write(
        &script,
        r#"import sys, gi
try:
    gi.require_version("Gtk", "4.0")
except ValueError:
    gi.require_version("Gtk", "3.0")
from gi.repository import Gio, Gtk
def activate(app):
    title, *minimum = sys.argv[1].split("\t")
    win = Gtk.ApplicationWindow(application=app, title=title)
    win.set_default_size(680, 560)
    if minimum:
        win.set_size_request(*map(int, minimum))
    if sys.argv[2] == "full":
        win.fullscreen()
    win.present()
app = Gtk.Application(application_id="app.tesseratiling.WindowProbe",
                      flags=Gio.ApplicationFlags.NON_UNIQUE)
app.connect("activate", activate)
app.run([])
"#,
    )?;
    Command::new("python3")
        .arg(&script)
        .arg(title)
        .arg(if fullscreen { "full" } else { "normal" })
        // The GL renderer may never map a window on a VM's virtual GPU.
        .env("GSK_RENDERER", "cairo")
        .stdout(Stdio::null())
        .stderr(Stdio::from(std::fs::File::create(
            dir.join("client.stderr.log"),
        )?))
        .spawn()
        .map(Client)
}

/// Opens a window; with `fullscreen` it is borderless and covers its monitor.
#[cfg(windows)]
pub fn spawn(_dir: &std::path::Path, title: &str, fullscreen: bool) -> std::io::Result<Client> {
    let style = if fullscreen {
        "$f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized'"
    } else {
        "$f.Width = 680; $f.Height = 560"
    };
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; \
         $f.Text = '{title}'; {style}; \
         [System.Windows.Forms.Application]::Run($f)"
    );
    Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &script])
        .stdout(Stdio::null())
        .spawn()
        .map(Client)
}

/// Opens one window for each of `titles`. Dropping the answer closes them.
#[cfg(any(target_os = "linux", windows))]
pub fn open(dir: &std::path::Path, titles: &[&str]) -> std::io::Result<Vec<Client>> {
    titles
        .iter()
        .map(|title| spawn(dir, title, false))
        .collect()
}

/// Opens one window for each of `titles`. Dropping the answer closes them.
#[cfg(target_os = "macos")]
pub fn open(
    _dir: &std::path::Path,
    titles: &[&str],
) -> std::io::Result<tessera_backend_test_support::own_windows::OwnWindows> {
    let mut windows = tessera_backend_test_support::own_windows::OwnWindows::default();
    windows.open(titles);
    Ok(windows)
}
