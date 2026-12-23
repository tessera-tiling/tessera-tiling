// SPDX-License-Identifier: Elastic-2.0
use super::Launcher;
use std::{path::Path, process::Command, rc::Rc};

pub(super) const PROFILES: &[&str] = &["x11", "gnome-wayland", "kwin-wayland"];

fn profile() -> String {
    std::env::var("TESSERA_TEST_ENV")
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .into()
}

// Embed the same Mutter helper even when the test binary runs away from its build tree.
const MUTTER: &str =
    include_str!("../../../../../.github/workflows/containers/gnome-session/keypress.py");

/// Holds the keysyms of its arguments down in their order through XTEST. `xdotool` adds Alt to a
/// function key where the keymap has a console switch on it, so it cannot press this chord.
const XTEST: &str = r#"import ctypes, sys
x, xtst = ctypes.CDLL('libX11.so.6'), ctypes.CDLL('libXtst.so.6')
x.XOpenDisplay.restype = ctypes.c_void_p
display = ctypes.c_void_p(x.XOpenDisplay(None))
if not display:
    sys.exit('no X display')
codes = [x.XKeysymToKeycode(display, ctypes.c_ulong(int(key, 16))) for key in sys.argv[1:]]
for code in codes:
    xtst.XTestFakeKeyEvent(display, code, 1, ctypes.c_ulong(0))
for code in reversed(codes):
    xtst.XTestFakeKeyEvent(display, code, 0, ctypes.c_ulong(0))
x.XSync(display, 0)
"#;

pub(super) fn press(key: u8) -> Result<(), String> {
    let mut command = match profile().as_str() {
        kind @ ("x11" | "gnome-wayland") => {
            let mut cmd = Command::new("python3");
            cmd.args([
                "-c",
                if kind == "x11" { XTEST } else { MUTTER },
                "0xffe3",
                "0xffe1",
                &format!("{:#x}", 0xffbd + u32::from(key)),
            ]);
            cmd
        }
        "kwin-wayland" => {
            // evdev KEY_LEFTCTRL, KEY_LEFTSHIFT, KEY_F1..KEY_F10.
            let code = 58 + key;
            let mut cmd = Command::new("ydotool");
            cmd.args([
                "key",
                "29:1",
                "42:1",
                &format!("{code}:1"),
                &format!("{code}:0"),
                "42:0",
                "29:0",
            ]);
            cmd
        }
        _ => return Err("unknown keyboard profile".into()),
    };
    let tool = command.get_program().to_string_lossy().into_owned();
    let output = command.output().map_err(|e| format!("{tool}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{} keyboard injection via {tool} unavailable: {} {}",
            profile(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

// Both clients watch the private script. Removing the temporary directory on
// return or unwind closes only these windows, including a late second launch.
const EDITOR: &str = r#"import os, sys, gi
gi.require_version('Gtk', '4.0')
from gi.repository import GLib, Gtk
identity = sys.argv[1]
GLib.set_prgname(identity)
app = Gtk.Application(application_id=identity)
def activate(app):
    window = Gtk.ApplicationWindow(application=app, title=identity)
    window.set_default_size(480, 320)
    window.present()
    def alive():
        if os.path.exists(__file__):
            return True
        app.quit()
        return False
    GLib.timeout_add(100, alive)
app.connect('activate', activate)
app.run([])
"#;

pub(super) fn fixtures(dir: &Path) -> Result<(Rc<dyn Launcher>, [String; 2]), String> {
    let gnome = profile() == "gnome-wayland";
    let path: Vec<_> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let program = if gnome { "python3" } else { "xterm" };
    if !path.iter().any(|base| base.join(program).is_file()) {
        return Err(format!("{program} is not installed"));
    }
    if gnome
        && !Command::new(program)
            .args([
                "-c",
                "import gi; gi.require_version('Gtk','4.0'); from gi.repository import Gtk",
            ])
            .status()
            .is_ok_and(|s| s.success())
    {
        return Err("GNOME fixture needs Python GTK 4 bindings".into());
    }
    if !gnome && std::env::var_os("DISPLAY").is_none() {
        return Err("xterm needs an X display".into());
    }
    let script = dir.join("client");
    std::fs::write(
        &script,
        if gnome {
            EDITOR
        } else {
            "while test -f \"$0\"; do sleep 0.1; done\n"
        },
    )
    .unwrap();
    let apps = dir.join("applications");
    std::fs::create_dir(&apps).unwrap();
    let names = ["first", "second"].map(|name| format!("org.tessera.{name}{}", std::process::id()));
    for name in &names {
        let exec = if gnome {
            format!("python3 \"{}\" {name}", script.display())
        } else {
            format!("xterm -class {name} -e sh \"{}\"", script.display())
        };
        std::fs::write(apps.join(format!("{name}.desktop")), format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nStartupWMClass={name}\n"
        )).unwrap();
    }
    Ok((
        Rc::new(tessera_pro::launcher::DesktopEntryLauncher::new(
            vec![apps],
            path,
        )),
        names,
    ))
}
