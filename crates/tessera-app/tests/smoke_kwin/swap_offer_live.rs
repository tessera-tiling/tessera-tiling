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

const ACCESSIBLE: &str = r#"
import gi, sys, time
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
Atspi.init()
def walk(node, label):
    if node.get_role_name() == 'button' and node.get_name() == label:
        state = node.get_state_set()
        if state.contains(Atspi.StateType.SHOWING):
            return node
    for i in range(node.get_child_count()):
        found = walk(node.get_child_at_index(i), label)
        if found: return found
    return None
end = time.monotonic() + (0 if len(sys.argv) > 2 and sys.argv[2] == 'probe' else 12)
saw_plasma = False
while True:
    root = Atspi.get_desktop(0)
    for i in range(root.get_child_count()):
        app = root.get_child_at_index(i)
        if app.get_name() == 'plasmashell':
            saw_plasma = True
            node = walk(app, sys.argv[1])
            if node:
                if len(sys.argv) > 2 and sys.argv[2] == 'press':
                    action = node.get_action_iface()
                    if not action or not action.do_action(0): raise SystemExit('button press failed')
                raise SystemExit(0)
    if time.monotonic() >= end: break
    time.sleep(.1)
if not saw_plasma: raise SystemExit('plasmashell accessibility tree not found')
print('visible Plasma button not found: ' + sys.argv[1], file=sys.stderr)
raise SystemExit(3)
"#;

const NOTICE_TEXT: &str = r#"
import gi, time
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
Atspi.init()
def words(node):
    result = [node.get_name() or '']
    for i in range(node.get_child_count()): result.extend(words(node.get_child_at_index(i)))
    return result
def walk(node):
    if node.get_role_name() == 'notification' and node.get_state_set().contains(Atspi.StateType.SHOWING):
        text = words(node)
        if any('This swap does not fit here' in word for word in text): return text
    for i in range(node.get_child_count()):
        found = walk(node.get_child_at_index(i))
        if found: return found
end = time.monotonic() + 12
while time.monotonic() < end:
    root = Atspi.get_desktop(0)
    for i in range(root.get_child_count()):
        app = root.get_child_at_index(i)
        if app.get_name() == 'plasmashell':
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
}
impl Plasma {
    fn new() -> Self {
        let accessibility = Accessibility::start();
        let display = xwayland_display();
        let (conn, screen) = x11rb::connect(Some(&display)).expect("XWayland display");
        let root = conn.setup().roots[screen].root;
        Self {
            _accessibility: accessibility,
            dir: tempfile::tempdir().unwrap(),
            display,
            conn,
            root,
            pointer: Pointer::start(),
            keyboard: Keyboard::start(),
            windows: Vec::new(),
            app: None,
        }
    }
    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("tessera.log")).unwrap_or_default()
    }
}
impl Desktop for Plasma {
    fn start(&mut self, config: &str) {
        reload_kwin_script();
        let config_dir = self.dir.path().join("config/tessera");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(config_dir.join("tessera.yml"), config).unwrap();
        let plugins = self.dir.path().join("no-plugins");
        std::fs::create_dir_all(&plugins).unwrap();
        let log = std::fs::File::create(self.dir.path().join("tessera.log")).unwrap();
        self.app = Some(
            Command::new(common::cli::cli_test_binary())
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
        self.pointer.click_at(
            frame.x() + (frame.width() / 2) as i32,
            frame.y() + (frame.height() / 2) as i32,
        );
    }
    fn focused_window(&mut self) -> Option<usize> {
        let focus = self.conn.get_input_focus().ok()?.reply().ok()?.focus;
        self.windows.iter().position(|window| window.id() == focus)
    }
    fn press_shortcut(&mut self, name: &str) {
        assert_eq!(name, "swap-main");
        self.keyboard.chord(&[56, 42, 28]);
    }
    fn press_button(&mut self, label: &str) {
        run("/usr/bin/python3", &["-c", ACCESSIBLE, label, "press"]);
    }
    fn button_visible(&mut self, label: &str) -> bool {
        let result = Command::new("/usr/bin/python3")
            .args(["-c", ACCESSIBLE, label, "probe"])
            .output()
            .expect("start Plasma accessibility probe");
        match result.status.code() {
            Some(0) => true,
            Some(3) => false,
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
        run("/usr/bin/python3", &["-c", NOTICE_TEXT])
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
    let setup = swap_offer::setup(&mut desktop, config, &sizes, work);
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
        setup.frames,
        "offer moved windows before expiry"
    );
    let observation = swap_offer::expiry(&mut desktop, std::time::Duration::from_secs(12));
    eprintln!("expiry observation: {observation:?}");
    assert_eq!(desktop.frames(), setup.frames, "offer expiry moved windows");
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
    desktop.open_windows(&sizes);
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
    for (index, a) in last.iter().enumerate() {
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
    fn set(name: &str) -> Self {
        let original = run(
            "kreadconfig6",
            &[
                "--file",
                "kdeglobals",
                "--group",
                "General",
                "--key",
                "ColorScheme",
            ],
        );
        let guard = Self(original.trim().to_owned());
        run("plasma-apply-colorscheme", &[name]);
        assert_eq!(
            run(
                "kreadconfig6",
                &[
                    "--file",
                    "kdeglobals",
                    "--group",
                    "General",
                    "--key",
                    "ColorScheme"
                ]
            )
            .trim(),
            name
        );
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

fn capture_theme(scheme: &str, case: &str) {
    if !common::test_env::require_profile("kde_swap_offer_live", &["kwin-wayland"]) {
        return;
    }
    let _scheme = ColorScheme::set(scheme);
    let mut desktop = Plasma::new();
    let config = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nswap-main:\n  mod: mod1\n  key: enter\n";
    let work = Rect::new(1920, 0, 1600, 900).unwrap();
    let sizes = [(711, 650), (0, 0), (711, 250), (0, 0)];
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let expected = swap_offer::prove_offer(work, &sizes, &cycle);
    let name = tessera_ui::preferences::layout_label(
        expected.layout,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    swap_offer::theme(&mut desktop, case, config, &sizes, work, &name);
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
    swap_offer::prove_no_fit(work, &setup.frame_minima, &cycle, 1);
    swap_offer::no_fit(&mut desktop, "no-fit", 1, "No other layout has room");
}
