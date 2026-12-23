// SPDX-License-Identifier: GPL-3.0-or-later
use std::process::{Child, Command, Stdio};
pub(super) struct Client(pub(super) Child);
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(target_os = "linux")]
pub(super) fn spawn(dir: &std::path::Path, title: &str, fullscreen: bool) -> Client {
    let script = dir.join(format!("{title}.py"));
    std::fs::write(
        &script,
        r#"import sys, gi
try:
    gi.require_version("Gtk", "4.0")
except ValueError:
    gi.require_version("Gtk", "3.0")
from gi.repository import Gio, Gtk
def activate(app):
    win = Gtk.ApplicationWindow(application=app, title=sys.argv[1])
    win.set_default_size(680, 560)
    if sys.argv[2] == "full":
        win.fullscreen()
    win.present()
app = Gtk.Application(application_id="app.tesseratiling.WindowProbe",
                      flags=Gio.ApplicationFlags.NON_UNIQUE)
app.connect("activate", activate)
app.run([])
"#,
    )
    .expect("client script");
    Client(
        Command::new("python3")
            .arg(&script)
            .arg(title)
            .arg(if fullscreen { "full" } else { "normal" })
            // The GL renderer may never map a window on a VM's virtual GPU.
            .env("GSK_RENDERER", "cairo")
            .stdout(Stdio::null())
            .stderr(Stdio::from(
                std::fs::File::create(dir.join("client.stderr.log")).expect("stderr log"),
            ))
            .spawn()
            .expect("UNRUN: python3 with GObject introspection"),
    )
}

#[cfg(windows)]
pub(super) fn spawn(_dir: &std::path::Path, title: &str, fullscreen: bool) -> Client {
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
    Client(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .stdout(Stdio::null())
            .spawn()
            .expect("UNRUN: powershell.exe"),
    )
}
