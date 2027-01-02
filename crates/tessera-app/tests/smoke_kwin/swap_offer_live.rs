// SPDX-License-Identifier: GPL-3.0-or-later
//! Drives the actual Plasma notification and reads the fixture windows from KWin.

use crate::common;
use crate::kwin_drag_retile_live::{reload_kwin_script, xwayland_display};
use crate::swap_offer::{self, Desktop};
use std::process::{Child, Command, Stdio};
use tessera_backend_test_support::pointer::{Keyboard, Pointer};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask};
use x11rb::rust_connection::RustConnection;

#[path = "../smoke_shared/swap_offer_acceptance.rs"]
mod acceptance;

/// What every reader below starts with. Plasma gives the body of a notice as the text of its
/// node, not as its name.
const SAID: &str = r#"
import gi
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
Atspi.init()
def said(node):
    text = node.get_text_iface()
    return (node.get_name() or '') + '\n' + (Atspi.Text.get_text(text, 0, -1) if text else '')
"#;

const ACCESSIBLE: &str = r#"
import sys, time
def words(node):
    if node is None: return []
    return [said(node)] + [word for i in range(node.get_child_count()) for word in words(node.get_child_at_index(i))]
def button(node, label):
    if node is None: return None
    if node.get_role_name() == 'button' and node.get_name() == label and node.get_state_set().contains(Atspi.StateType.SHOWING): return node
    for i in range(node.get_child_count()):
        found = button(node.get_child_at_index(i), label)
        if found: return found
def body(node, text):
    if node is None: return None
    for i in range(node.get_child_count()):
        found = body(node.get_child_at_index(i), text)
        if found: return found
    if text in said(node) and node.get_state_set().contains(Atspi.StateType.SHOWING): return node
def walk(node):
    if node.get_role_name() == 'notification' and node.get_state_set().contains(Atspi.StateType.SHOWING):
        text = words(node)
        if any('Tessera' in s for s in text) and ((any('This swap does not fit here' in s for s in text) and any('Suggested layout:' in s or 'No other layout has room' in s for s in text)) or any('swapped places' in s for s in text)):
            yield node
            return
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child: yield from walk(child)
end = time.monotonic() + (0 if len(sys.argv) > 2 and sys.argv[2] == 'probe' else 12)
saw_plasma = False
while True:
    root = Atspi.get_desktop(0)
    for i in range(root.get_child_count()):
        app = root.get_child_at_index(i)
        if app and app.get_name() == 'plasmashell':
            saw_plasma = True
            notices = list(walk(app))
            if len(notices) > 1: raise SystemExit(4)
            pick = body if len(sys.argv) > 2 and sys.argv[2] == 'body' else button
            node = pick(notices[0], sys.argv[1]) if len(notices) == 1 else None
            if node:
                if len(sys.argv) > 2 and sys.argv[2] in ('press', 'body'):
                    rect = node.get_component_iface().get_extents(Atspi.CoordType.SCREEN)
                    if rect.width <= 0 or rect.height <= 0: raise SystemExit('button has no screen extent')
                    print(rect.x + rect.width // 2, rect.y + rect.height // 2)
                raise SystemExit(0)
    if time.monotonic() >= end: break
    time.sleep(.1)
if not saw_plasma: raise SystemExit('plasmashell accessibility tree not found')
print('visible Plasma button not found: ' + sys.argv[1], file=sys.stderr)
raise SystemExit(3)
"#;

const NOTICE_TEXT: &str = r#"
import time
def words(node):
    if node is None: return []
    result = [said(node)]
    for i in range(node.get_child_count()): result.extend(words(node.get_child_at_index(i)))
    return result
def walk(node):
    if node is None: return None
    if node.get_role_name() == 'notification' and node.get_state_set().contains(Atspi.StateType.SHOWING):
        text = words(node)
        if any('Tessera' in word for word in text) and any('This swap does not fit here' in word for word in text) and any('Suggested layout:' in word or 'No other layout has room' in word for word in text): return text
    for i in range(node.get_child_count()):
        found = walk(node.get_child_at_index(i))
        if found: return found
end = time.monotonic() + 12
while time.monotonic() < end:
    root = Atspi.get_desktop(0)
    for i in range(root.get_child_count()):
        app = root.get_child_at_index(i)
        if app and app.get_name() == 'plasmashell':
            text = walk(app)
            if text:
                print('\n'.join(text))
                raise SystemExit(0)
    time.sleep(.1)
raise SystemExit('visible Plasma swap notice not found')
"#;

fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program)
        .args(args)
        .output()
        .expect("start desktop command");
    assert!(
        out.status.success(),
        "{program} {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("desktop command output")
}
fn swap_notice_count() -> usize {
    let script = r#"def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c: yield from walk(c)
root=Atspi.get_desktop(0)
apps=[root.get_child_at_index(i) for i in range(root.get_child_count())]
apps=[a for a in apps if a and a.get_name()=='plasmashell']
if not apps: raise SystemExit('plasmashell accessibility tree not found')
count=0
for app in apps:
 for n in walk(app):
  if n.get_role_name()!='notification' or not n.get_state_set().contains(Atspi.StateType.SHOWING): continue
  names=[said(x) for x in walk(n)]
  if any('Tessera' in s for s in names) and ((any('This swap does not fit here' in s for s in names) and any('Suggested layout:' in s or 'No other layout has room' in s for s in names)) or any('swapped places' in s for s in names)): count+=1
print(count)"#;
    run("/usr/bin/python3", &["-c", &format!("{SAID}{script}")])
        .trim()
        .parse()
        .expect("Plasma notice count")
}

fn require_unambiguous_notice(before: bool) {
    let count = swap_notice_count();
    if count > (if before { 0 } else { 1 }) {
        tessera_backend_test_support::live_session::exit_unrun(
            "kde_swap_offer",
            "notification",
            "aviso igual já presente",
        );
    }
}
struct KwinScript(String);
impl Drop for KwinScript {
    fn drop(&mut self) {
        let _ = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                "/Scripting",
                "--method",
                "org.kde.kwin.Scripting.unloadScript",
                &self.0,
            ])
            .output();
    }
}

/// The value of `expression` in a KWin script, which is written to `dir`.
fn kwin(dir: &std::path::Path, expression: &str) -> String {
    let marker = format!(
        "TESSERA_PROBE_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock")
            .as_nanos()
    );
    let script = dir.join("probe.js");
    std::fs::write(
        &script,
        format!("console.log({marker:?} + ':' + ({expression}));\n"),
    )
    .expect("write the KWin probe");
    let cursor = run(
        "journalctl",
        &["--user", "-n", "0", "--show-cursor", "--no-pager"],
    );
    let cursor = cursor
        .lines()
        .find_map(|line| line.strip_prefix("-- cursor: "))
        .expect("journal cursor");
    let name = format!("tessera-probe-{}", std::process::id());
    let call = |method: &str, args: &[&str]| {
        Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                "/Scripting",
                "--method",
                method,
            ])
            .args(args)
            .output()
            .expect("KWin scripting call")
    };
    let loaded = call(
        "org.kde.kwin.Scripting.loadScript",
        &[script.to_str().expect("probe path"), &name],
    );
    assert!(loaded.status.success(), "KWin probe load failed");
    let _guard = KwinScript(name);
    let started = call("org.kde.kwin.Scripting.start", &[]);
    assert!(started.status.success(), "KWin probe failed");
    let prefix = format!("js: {marker}:");
    // The journal can be behind the script.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let journal = run(
            "journalctl",
            &[
                "--user",
                "--after-cursor",
                cursor,
                "--no-pager",
                "-o",
                "cat",
            ],
        );
        if let Some(value) = journal.lines().find_map(|line| line.strip_prefix(&prefix)) {
            return value.to_owned();
        }
        assert!(
            std::time::Instant::now() < deadline,
            "KWin never answered {expression}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The frames of the windows of `pid`, as KWin tells them; empty without a window.
fn window_rects(dir: &std::path::Path, pid: u32) -> String {
    kwin(
        dir,
        &format!(
            "workspace.windowList().filter(w => w.pid === {pid}).map(w => [w.frameGeometry.x, w.frameGeometry.y, w.frameGeometry.width, w.frameGeometry.height].map(Math.round).join(' ')).join(';')"
        ),
    )
}

struct Accessibility {
    original_enabled: bool,
    original_qt: Option<String>,
}

impl Accessibility {
    fn start() -> Self {
        let status = run(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.a11y.Bus",
                "--object-path",
                "/org/a11y/bus",
                "--method",
                "org.freedesktop.DBus.Properties.Get",
                "org.a11y.Status",
                "IsEnabled",
            ],
        );
        let environment = run("systemctl", &["--user", "show-environment"]);
        let guard = Self {
            original_enabled: status.contains("true"),
            original_qt: environment
                .lines()
                .find(|line| line.starts_with("QT_LINUX_ACCESSIBILITY_ALWAYS_ON="))
                .map(str::to_owned),
        };
        run(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.a11y.Bus",
                "--object-path",
                "/org/a11y/bus",
                "--method",
                "org.freedesktop.DBus.Properties.Set",
                "org.a11y.Status",
                "IsEnabled",
                "<true>",
            ],
        );
        run(
            "systemctl",
            &[
                "--user",
                "set-environment",
                "QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1",
            ],
        );
        run(
            "systemctl",
            &["--user", "reset-failed", "plasma-plasmashell.service"],
        );
        run(
            "systemctl",
            &["--user", "restart", "plasma-plasmashell.service"],
        );
        guard
    }
}
impl Drop for Accessibility {
    fn drop(&mut self) {
        if let Some(value) = &self.original_qt {
            let _ = Command::new("systemctl")
                .args(["--user", "set-environment", value])
                .status();
        } else {
            let _ = Command::new("systemctl")
                .args([
                    "--user",
                    "unset-environment",
                    "QT_LINUX_ACCESSIBILITY_ALWAYS_ON",
                ])
                .status();
        }
        let _ = Command::new("systemctl")
            .args(["--user", "reset-failed", "plasma-plasmashell.service"])
            .status();
        let _ = Command::new("systemctl")
            .args(["--user", "restart", "plasma-plasmashell.service"])
            .status();
        let value = if self.original_enabled {
            "<true>"
        } else {
            "<false>"
        };
        let _ = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.a11y.Bus",
                "--object-path",
                "/org/a11y/bus",
                "--method",
                "org.freedesktop.DBus.Properties.Set",
                "org.a11y.Status",
                "IsEnabled",
                value,
            ])
            .status();
    }
}

/// The X display of the session, which has the monitor that the cases work on.
fn second_monitor() -> (String, RustConnection, u32) {
    let display = xwayland_display();
    let (conn, screen) = x11rb::connect(Some(&display)).expect("XWayland display");
    let root = conn.setup().roots[screen].root;
    common::x11::require_monitor(&conn, root, "kde_swap_offer", plasma_work());
    (display, conn, root)
}

struct Plasma {
    _accessibility: Accessibility,
    dir: tempfile::TempDir,
    display: String,
    conn: RustConnection,
    root: u32,
    pointer: Pointer,
    keyboard: Keyboard,
    windows: Vec<common::x11_session::TitledWindow>,
    app: Option<Child>,
    hud_plugin: Option<std::path::PathBuf>,
    /// The animation speed Plasma keeps in `kdeglobals`, written to the private folder only.
    animations: Option<bool>,
}
impl Plasma {
    fn new() -> Self {
        let (display, conn, root) = second_monitor();
        Self {
            _accessibility: Accessibility::start(),
            dir: tempfile::tempdir().unwrap(),
            display,
            conn,
            root,
            pointer: Pointer::start(),
            keyboard: Keyboard::start(),
            windows: Vec::new(),
            app: None,
            hud_plugin: None,
            animations: None,
        }
    }
    /// The fixture with the Qt plugin that matches the application.
    fn with_qt() -> Self {
        let mut desktop = Self::new();
        let plugins = std::path::PathBuf::from(
            std::env::var_os("TESSERA_UI_PLUGIN_DIR").expect("matching Qt plugin directory"),
        );
        assert!(
            plugins.join("libtessera_ui_plugin_qt.so").is_file(),
            "missing matching Qt plugin"
        );
        desktop.hud_plugin = Some(plugins);
        desktop
    }
    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("tessera.log")).unwrap_or_default()
    }
    /// Presses the button `named` (`press`) or the text that contains it (`body`).
    fn press_in_notice(&mut self, named: &str, mode: &str) {
        require_unambiguous_notice(false);
        let output = Command::new("/usr/bin/python3")
            .args(["-c", &format!("{SAID}{ACCESSIBLE}"), named, mode])
            .output()
            .expect("Plasma accessibility probe");
        if output.status.code() == Some(4) {
            tessera_backend_test_support::live_session::exit_unrun(
                "kde_swap_offer",
                "notification",
                "aviso igual já presente",
            );
        }
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let coordinates = String::from_utf8(output.stdout).expect("coordinates");
        let mut coordinates = coordinates.split_whitespace();
        let x = coordinates
            .next()
            .expect("x coordinate")
            .parse()
            .expect("numeric x");
        let y = coordinates
            .next()
            .expect("y coordinate")
            .parse()
            .expect("numeric y");
        self.pointer.click_at(x, y);
    }
}
impl Desktop for Plasma {
    fn start(&mut self, config: &str) {
        reload_kwin_script();
        let config_dir = self.dir.path().join("config/tessera");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(config_dir.join("tessera.yml"), config).unwrap();
        if let Some(enabled) = self.animations {
            std::fs::write(
                self.dir.path().join("config/kdeglobals"),
                format!("[KDE]\nAnimationDurationFactor={}\n", u8::from(enabled)),
            )
            .unwrap();
        }
        let plugins = self
            .hud_plugin
            .clone()
            .unwrap_or_else(|| self.dir.path().join("no-plugins"));
        std::fs::create_dir_all(&plugins).unwrap();
        let log = std::fs::File::create(self.dir.path().join("tessera.log")).unwrap();
        self.app = Some(
            // `UNRUN` ends this process with no drop: the application ends with it, or it would
            // manage the windows of the next case.
            Command::new("setpriv")
                .args(["--pdeathsig", "KILL"])
                .arg(common::cli::cli_test_binary())
                .args(["--autostart", "--tiling-enabled", "--log"])
                .env("TESSERA_UI_PLUGIN_DIR", plugins)
                .env("XDG_CURRENT_DESKTOP", "KDE")
                .env("XDG_SESSION_TYPE", "wayland")
                .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
                .env("XDG_STATE_HOME", self.dir.path().join("state"))
                .env("TESSERA_LANG", "en")
                .env("RUST_LOG", "debug")
                .stdout(Stdio::from(log.try_clone().unwrap()))
                .stderr(Stdio::from(log))
                .spawn()
                .expect("start Tessera"),
        );
        eprintln!("starting Tessera with config:\n{config}");
    }
    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]) -> Vec<tessera_backend::FrameExtents> {
        self.pointer.move_to(2200, 300);
        self.windows = minimum_sizes
            .iter()
            .enumerate()
            .map(|(i, &(w, h))| {
                let title = format!("swap-kde-{}", i + 1);
                common::x11_session::map_window_with_minimum_size(&self.display, &title, (w, h))
                    .expect("map disposable window")
            })
            .collect();
        let moveresize = self
            .conn
            .intern_atom(false, b"_NET_MOVERESIZE_WINDOW")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        for (index, window) in self.windows.iter().enumerate() {
            let event = ClientMessageEvent::new(
                32,
                window.id(),
                moveresize,
                [
                    1 | (3 << 8) | (2 << 12),
                    2000 + index as u32 * 80,
                    180,
                    0,
                    0,
                ],
            );
            self.conn
                .send_event(
                    false,
                    self.root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    event,
                )
                .unwrap()
                .check()
                .unwrap();
        }
        self.conn.flush().unwrap();
        assert!(
            self.app.as_mut().unwrap().try_wait().unwrap().is_none(),
            "Tessera exited; log {}",
            self.log()
        );
        eprintln!(
            "Tessera running; {} fixture windows opened",
            self.windows.len()
        );
        let atom = self
            .conn
            .intern_atom(false, b"_NET_FRAME_EXTENTS")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        let extents: Vec<_> = self
            .windows
            .iter()
            .map(|window| {
                let reply = self
                    .conn
                    .get_property(false, window.id(), atom, AtomEnum::CARDINAL, 0, 4)
                    .unwrap()
                    .reply()
                    .unwrap();
                let values: Vec<u32> = reply.value32().expect("frame extent cardinals").collect();
                assert_eq!(values.len(), 4, "KWin did not report four frame extents");
                tessera_backend::FrameExtents::new(values[0], values[1], values[2], values[3])
            })
            .collect();
        eprintln!("fixture frame extents: {extents:?}");
        extents
    }
    fn frames(&mut self) -> Vec<Rect> {
        self.windows
            .iter()
            .map(|w| {
                common::x11_session::read_visible_frame(&self.conn, self.root, w.id())
                    .expect("KWin window frame")
            })
            .collect()
    }
    fn focus_window(&mut self, index: usize) {
        let frame = self.frames()[index];
        self.pointer
            .click_at(frame.x() + (frame.width() / 2) as i32, frame.y() + 10);
    }
    fn focused_window(&mut self) -> Option<usize> {
        let title = kwin(
            self.dir.path(),
            "workspace.activeWindow ? workspace.activeWindow.caption : ''",
        );
        (0..self.windows.len()).find(|index| title == format!("swap-kde-{}", index + 1))
    }
    fn press_shortcut(&mut self, name: &str) {
        assert_eq!(name, "swap-main");
        require_unambiguous_notice(true);
        self.keyboard.chord(&[56, 42, 28]);
    }
    fn press_button(&mut self, label: &str) {
        self.press_in_notice(label, "press");
    }
    fn press_body(&mut self) {
        self.press_in_notice("This swap does not fit here", "body");
    }
    fn button_visible(&mut self, label: &str) -> bool {
        require_unambiguous_notice(false);
        let result = Command::new("/usr/bin/python3")
            .args(["-c", &format!("{SAID}{ACCESSIBLE}"), label, "probe"])
            .output()
            .expect("start Plasma accessibility probe");
        match result.status.code() {
            Some(0) => true,
            Some(3) => false,
            Some(4) => tessera_backend_test_support::live_session::exit_unrun(
                "kde_swap_offer",
                "notification",
                "aviso igual já presente",
            ),
            _ => panic!(
                "Plasma accessibility probe failed: {}",
                String::from_utf8_lossy(&result.stderr)
            ),
        }
    }
    fn capture(&mut self, case: &str) {
        eprintln!("visible notice: {}", self.notice_text());
        let path = format!("/tmp/tessera-swap-kde-{case}.png");
        run("spectacle", &["-b", "-n", "-o", &path]);
        eprintln!("capture {path}");
    }
    fn notice_text(&mut self) -> String {
        let text = run("/usr/bin/python3", &["-c", &format!("{SAID}{NOTICE_TEXT}")]);
        require_unambiguous_notice(false);
        text
    }
    fn stop(&mut self) {
        if std::thread::panicking() {
            eprintln!("Tessera log at failure:\n{}", self.log());
        }
        if let Some(mut child) = self.app.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.windows.clear();
    }
}
impl Drop for Plasma {
    fn drop(&mut self) {
        self.stop();
    }
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_offer_uses_qt_hud() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let mut desktop = Plasma::with_qt();
    let config = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: hud\nswap-main:\n  mod: mod1\n  key: enter\n";
    let work = Rect::new(1920, 0, 1600, 900).unwrap();
    let sizes = [(711, 650), (0, 0), (711, 250), (0, 0)];
    let setup = swap_offer::setup(&mut desktop, config, &sizes, work);
    let expected = swap_offer::prove_offer(
        work,
        &setup.frame_minima,
        &[
            tessera_core::layout::LayoutId::Tall,
            tessera_core::layout::LayoutId::Wide,
        ],
    );
    assert!(
        desktop
            .log()
            .contains("the user interface uses the qt provider"),
        "Qt was not selected: {}",
        desktop.log()
    );
    let pid = desktop.app.as_ref().unwrap().id();
    swap_offer::hud_offer(&mut desktop, pid, &expected, || {
        run(
            "spectacle",
            &["-b", "-n", "-o", "/tmp/tessera-swap-kde-qt-hud.png"],
        );
    });
}

#[test]
#[ignore = "requires the disposable KDE Plasma session"]
fn real_swap_offer_apply_and_undo() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let mut desktop = Plasma::new();
    let config = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nswap-main:\n  mod: mod1\n  key: enter\n";
    let work = Rect::new(1920, 0, 1600, 900).unwrap();
    let sizes = [(711, 650), (0, 0), (711, 250), (0, 0)];
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let _ = swap_offer::prove_offer(work, &sizes, &cycle);
    swap_offer::setup(&mut desktop, config, &[(0, 0); 4], work);
    swap_offer::shortcut_control(&mut desktop, 1920);
    desktop.stop();
    let setup = swap_offer::setup(&mut desktop, config, &sizes, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &cycle);
    assert!(expected.outside_cycle, "this fixture proves the cycle note");
    let before = swap_offer::exercise(
        &mut desktop,
        "apply",
        swap_offer::Decision::Apply,
        1920,
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    swap_offer::undo(&mut desktop, &before);
    desktop.stop();
    let setup = swap_offer::setup(&mut desktop, config, &sizes, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &cycle);
    swap_offer::exercise(
        &mut desktop,
        "dismiss",
        swap_offer::Decision::Dismiss,
        1920,
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    desktop.stop();
    swap_offer::setup(&mut desktop, config, &sizes, work);
    let before = desktop.frames();
    desktop.focus_window(3);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while desktop.focused_window() != Some(3) {
        assert!(
            std::time::Instant::now() < deadline,
            "window 4 did not gain focus"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    desktop.press_shortcut("swap-main");
    desktop.capture("expiry");
    assert_eq!(
        desktop.frames(),
        before,
        "offer moved windows before expiry"
    );
    let observation = swap_offer::expiry(&mut desktop, std::time::Duration::from_secs(12));
    eprintln!("expiry observation: {observation:?}");
    assert_eq!(desktop.frames(), before, "offer expiry moved windows");
}

#[test]
#[ignore = "requires the disposable KDE Plasma session"]
fn decorated_minimum_frames_remain_disjoint_after_five_seconds() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let mut desktop = Plasma::new();
    let config = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nrestore-layouts-on-launch: true\nper-workspace-layouts: false\nnotification-style: system\ntessera-output-layouts:\n  '*': { layout: tall, main-pane-ratio: 0.751 }\nswap-main:\n  mod: mod1\n  key: enter\n";
    let work = Rect::new(1920, 0, 1600, 900).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = swap_offer::scaled_offer_minima(work, &cycle);
    desktop.start(config);
    let extents = desktop.open_windows(&sizes);
    std::thread::sleep(std::time::Duration::from_secs(10));
    let first = desktop.frames();
    std::thread::sleep(std::time::Duration::from_secs(5));
    let last = desktop.frames();
    eprintln!("decorated minimums {sizes:?}; frames at 10s {first:?}; frames at 15s {last:?}");
    run(
        "spectacle",
        &["-b", "-n", "-o", "/tmp/tessera-swap-kde-overlap.png"],
    );
    assert_eq!(first, last, "the fixture did not settle");
    let minima = swap_offer::frame_minima(&sizes, &extents);
    for (index, a) in last.iter().enumerate() {
        assert!(
            a.width() >= minima[index].0 && a.height() >= minima[index].1,
            "{a:?} has no room for the client minimum and its decoration {:?}",
            minima[index]
        );
        for b in last.iter().skip(index + 1) {
            assert!(
                a.intersection(*b).is_none(),
                "settled frames overlap: {a:?}, {b:?}"
            );
        }
    }
}

struct ColorScheme(String);

impl ColorScheme {
    fn current() -> String {
        run("plasma-apply-colorscheme", &["--list-schemes"])
            .lines()
            .find_map(|line| {
                line.trim()
                    .strip_prefix("* ")?
                    .strip_suffix(" (current color scheme)")
            })
            .expect("Plasma did not report its current color scheme")
            .to_owned()
    }

    fn set(name: &str) -> Self {
        let guard = Self(Self::current());
        run("plasma-apply-colorscheme", &[name]);
        assert_eq!(Self::current(), name);
        guard
    }
}

impl Drop for ColorScheme {
    fn drop(&mut self) {
        let _ = Command::new("plasma-apply-colorscheme")
            .arg(&self.0)
            .status();
    }
}

fn show_offer(case: &str) -> Plasma {
    let mut desktop = Plasma::new();
    let config = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nswap-main:\n  mod: mod1\n  key: enter\n";
    let work = Rect::new(1920, 0, 1600, 900).unwrap();
    let sizes = [(711, 650), (0, 0), (711, 250), (0, 0)];
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    swap_offer::theme(&mut desktop, case, config, &sizes, work, &cycle);
    desktop
}

fn capture_theme(scheme: &str, case: &str) {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    // `UNRUN` drops nothing, so look for the monitor before the scheme changes.
    second_monitor();
    let _scheme = ColorScheme::set(scheme);
    show_offer(case);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session"]
fn real_swap_offer_body_press_keeps_frames() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let mut desktop = show_offer("body");
    swap_offer::body_press(&mut desktop);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session"]
fn real_swap_offer_light_theme() {
    capture_theme("BreezeLight", "light");
}

#[test]
#[ignore = "requires the disposable KDE Plasma session"]
fn real_swap_offer_dark_theme() {
    capture_theme("BreezeDark", "dark");
}

#[test]
#[ignore = "requires the disposable KDE Plasma session"]
fn real_swap_without_a_fitting_layout() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let mut desktop = Plasma::new();
    let config = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nswap-main:\n  mod: mod1\n  key: enter\n";
    let work = Rect::new(1920, 0, 1600, 900).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = swap_offer::scaled_no_fit_minima(work, &cycle);
    let setup = swap_offer::setup(&mut desktop, config, &sizes, work);
    swap_offer::prove_no_fit(work, &setup.frame_minima, &cycle, 3);
    swap_offer::no_fit(&mut desktop, "no-fit", 3, "No other layout has room");
}

impl acceptance::Application for Plasma {
    fn pid(&self) -> u32 {
        self.app.as_ref().expect("a running application").id()
    }

    fn has_window(&mut self) -> bool {
        !window_rects(self.dir.path(), acceptance::Application::pid(self)).is_empty()
    }
}

/// Cuts `[x, y, width, height]` out of an uncompressed BMP picture of the screen.
fn cut(bmp: &[u8], [x, y, width, height]: [usize; 4]) -> Vec<u8> {
    let number = |at: usize| i32::from_le_bytes(bmp[at..at + 4].try_into().unwrap());
    assert_eq!(&bmp[..2], b"BM", "spectacle wrote no BMP picture");
    let (columns, rows) = (number(18) as usize, number(22));
    let pixel = usize::from(u16::from_le_bytes([bmp[28], bmp[29]])) / 8;
    let stride = (columns * pixel).next_multiple_of(4);
    let total = rows.unsigned_abs() as usize;
    assert!(
        x + width <= columns && y + height <= total,
        "the card leaves the picture of {columns}x{total}"
    );
    (y..y + height)
        .flat_map(|row| {
            // A positive height counts the rows from the bottom.
            let row = if rows > 0 { total - 1 - row } else { row };
            let from = number(10) as usize + row * stride + x * pixel;
            &bmp[from..from + width * pixel]
        })
        .copied()
        .collect()
}

#[test]
fn a_card_is_cut_out_of_a_picture_stored_from_either_end() {
    let picture = |height: i32, rows: [[u8; 8]; 2]| {
        let mut bmp = vec![0; 54];
        bmp[..2].copy_from_slice(b"BM");
        bmp[10] = 54;
        bmp[18] = 2;
        bmp[22..26].copy_from_slice(&height.to_le_bytes());
        bmp[28] = 24;
        bmp.extend(rows.concat());
        bmp
    };
    let (top, bottom) = ([1, 1, 1, 2, 2, 2, 0, 0], [3, 3, 3, 4, 4, 4, 0, 0]);
    for bmp in [picture(2, [bottom, top]), picture(-2, [top, bottom])] {
        assert_eq!(cut(&bmp, [1, 0, 1, 1]), [2, 2, 2]);
        assert_eq!(cut(&bmp, [0, 1, 2, 1]), [3, 3, 3, 4, 4, 4]);
    }
}

const LIFETIME: std::time::Duration = std::time::Duration::from_secs(8);
const CYCLE: [tessera_core::layout::LayoutId; 2] = [
    tessera_core::layout::LayoutId::Tall,
    tessera_core::layout::LayoutId::Wide,
];
const SIZES: [(u32, u32); 4] = [(711, 650), (0, 0), (711, 250), (0, 0)];

fn plasma_work() -> Rect {
    Rect::new(1920, 0, 1600, 900).unwrap()
}

fn config(style: &str) -> String {
    format!(
        "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: {style}\nswap-main:\n  mod: mod1\n  key: enter\n"
    )
}

/// Starts the application on the `style` channel with an offer ready to be asked for. Under the
/// decorations of KWin the layout that fits these windows is outside the cycle.
fn ready(style: &str) -> (Plasma, swap_offer::ExpectedOffer) {
    let mut desktop = Plasma::with_qt();
    let setup = swap_offer::setup(&mut desktop, &config(style), &SIZES, plasma_work());
    let expected = swap_offer::prove_offer(plasma_work(), &setup.frame_minima, &CYCLE);
    assert!(
        expected.outside_cycle,
        "{:?} is in the cycle",
        expected.layout
    );
    (desktop, expected)
}

fn hud_motion_case(reduced: bool) {
    let mut desktop = Plasma::with_qt();
    desktop.animations = Some(!reduced);
    swap_offer::setup(&mut desktop, &config("hud"), &SIZES, plasma_work());
    let pid = acceptance::Application::pid(&desktop);
    // The card is placed after it is mapped: its frame counts once two reads agree.
    let mut last = String::new();
    let mut frame = None;
    let dir = desktop.dir.path().to_owned();
    acceptance::hud_motion(&mut desktop, pid, reduced, || {
        if frame.is_none() {
            let now = window_rects(&dir, pid);
            if now.is_empty() || now != last {
                last = now;
                return None;
            }
            let sides: Vec<usize> = now
                .split_whitespace()
                .map(|side| {
                    side.parse()
                        .unwrap_or_else(|_| panic!("one HUD window: {now:?}"))
                })
                .collect();
            frame = Some(<[usize; 4]>::try_from(sides).expect("one HUD window"));
        }
        let path = format!("/tmp/tessera-swap-kde-motion-{pid}.bmp");
        run("spectacle", &["-b", "-n", "-f", "-o", &path]);
        Some(cut(&std::fs::read(&path).unwrap(), frame?))
    });
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_hud_moves_with_motion_enabled() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    hud_motion_case(false);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_hud_stands_still_under_reduce_motion() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    hud_motion_case(true);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_stale_offer_is_refused_before_expiry() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let (mut desktop, _) = ready("system");
    acceptance::stale(&mut desktop, LIFETIME, |desktop| {
        drop(desktop.windows.remove(1));
    });
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_hud_dismiss_keeps_frames() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let (mut desktop, expected) = ready("hud");
    acceptance::hud_dismiss(&mut desktop, LIFETIME, &expected);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_hud_without_a_fitting_layout_only_explains() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let mut desktop = Plasma::with_qt();
    let minima = swap_offer::scaled_no_fit_minima(plasma_work(), &CYCLE);
    let setup = swap_offer::setup(&mut desktop, &config("hud"), &minima, plasma_work());
    swap_offer::prove_no_fit(plasma_work(), &setup.frame_minima, &CYCLE, 3);
    acceptance::hud_no_fit(&mut desktop);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_hud_offer_outside_the_cycle() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let (mut desktop, expected) = ready("hud");
    acceptance::hud_outside(&mut desktop, &expected);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_hud_refuses_a_stale_offer() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let (mut desktop, _) = ready("hud");
    acceptance::hud_stale(&mut desktop, LIFETIME, |desktop| {
        drop(desktop.windows.remove(1));
    });
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_system_notice_shows_no_hud() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let (mut desktop, _) = ready("system");
    acceptance::system_channel_alone(&mut desktop);
}

#[test]
#[ignore = "requires the disposable KDE Plasma session and the matching Qt plugin"]
fn real_swap_offer_accepted_from_layouts_after_a_body_press() {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let (mut desktop, expected) = ready("system");
    acceptance::press_the_text(&mut desktop);
    acceptance::accept_from_layouts(&mut desktop, &expected);
}
