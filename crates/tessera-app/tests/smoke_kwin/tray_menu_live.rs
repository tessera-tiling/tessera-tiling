// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu as the panel of Plasma draws it: opened with the pointer, walked with the keys and
//! read through the accessibility of `plasmashell`.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use crate::common::test_env;
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::live_session::needs_disposable_desktop;
use tessera_backend_test_support::pointer::{Keyboard, Pointer};
use tessera_ui::Design;
use tessera_ui::toolkit::drawn::DrawnValues;

#[path = "../smoke_shared/tray_menu.rs"]
mod menu;
use menu::{Entry, Key, Panel};

const ANSWER_WAIT: Duration = Duration::from_secs(10);
const EXIT_WAIT: Duration = Duration::from_secs(3);

/// Answers one line of JSON for each line it reads: `items` gives the middle of each Tessera icon,
/// `menus` the entries of each open menu, `focus` the entry that took the keyboard since `forget`.
/// Plasma lists an open menu in no accessible window: the menu comes with the event that shows it.
const READER: &str = r#"
import json, subprocess, sys, threading
def unrun(error):
    print(f'UNRUN: {error}', flush=True)
    sys.exit(3)
try:
    import gi
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi, GLib
except (ImportError, ValueError) as error:
    unrun(error)
BUS = ['org.a11y.Bus', '/org/a11y/bus', 'org.a11y.Status', 'IsEnabled']
def busctl(*args):
    try:
        return subprocess.run(['busctl', '--user', *args], check=True, capture_output=True,
                              text=True, timeout=2).stdout
    except FileNotFoundError as error:
        unrun(error)
try:
    enabled = busctl('get-property', *BUS).split()[1]
except subprocess.CalledProcessError as error:
    unrun(error)
print(f'original {enabled}', flush=True)
if sys.stdin.readline().strip() != 'enable':
    raise RuntimeError('the parent did not arm restoration')
try:
    busctl('set-property', *BUS, 'b', 'true')
    S = Atspi.StateType
    menus, focused = [], [None]
    def has(node, *states):
        held = node.get_state_set()
        return all(held.contains(state) for state in states)
    def on_event(event):
        try:
            role, name = event.source.get_role_name(), event.source.get_name()
        except GLib.GError:
            return
        if role == 'popup menu' and event.type.endswith(':showing') and event.detail1:
            if event.source not in menus: menus.append(event.source)
        elif role.endswith('menu item') and event.type.endswith(':focused') and event.detail1:
            focused[0] = name
    def walk(node):
        if node is None: return
        yield node
        for i in range(node.get_child_count()): yield from walk(node.get_child_at_index(i))
    def items():
        desktop = Atspi.get_desktop(0)
        apps = [desktop.get_child_at_index(i) for i in range(desktop.get_child_count())]
        found = [n for app in apps if app and app.get_name() == 'plasmashell' for n in walk(app)
                 if n.get_role_name() == 'button' and n.get_name() == 'Tessera' and has(n, S.SHOWING)]
        boxes = [n.get_extents(Atspi.CoordType.SCREEN) for n in found]
        return [[b.x + b.width // 2, b.y + b.height // 2] for b in boxes]
    def entries(menu):
        kids = [menu.get_child_at_index(i) for i in range(menu.get_child_count())]
        return [[k.get_name(), has(k, S.CHECKED), has(k, S.ENABLED)] for k in kids
                if k.get_role_name().endswith('menu item') and k.get_name()]
    def shown():
        found = []
        for menu in menus:
            try:
                if has(menu, S.SHOWING): found.append(entries(menu))
            except GLib.GError:
                pass
        return found
    def forget():
        focused[0] = None
    ASK = {'items': items, 'menus': shown, 'focus': lambda: focused[0], 'forget': forget}
    def answer(line):
        try:
            said = ASK[line]()
        except GLib.GError as error:
            said = None
            print(error, file=sys.stderr)
        print(json.dumps(said), flush=True)
    loop = GLib.MainLoop()
    def listen():
        for line in sys.stdin: GLib.idle_add(answer, line.strip())
        GLib.idle_add(loop.quit)
    listener = Atspi.EventListener.new(on_event)
    listener.register('object:state-changed')
    threading.Thread(target=listen, daemon=True).start()
    print('ready', flush=True)
    loop.run()
finally:
    busctl('set-property', *BUS, 'b', enabled)
"#;

struct Reader {
    child: Child,
    ask: Option<ChildStdin>,
    said: Receiver<io::Result<String>>,
    restore: Option<Command>,
}

impl Reader {
    fn spawn(script: &str, test: &str) -> Self {
        let mut child = Command::new("/usr/bin/python3")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| {
                if error.kind() == io::ErrorKind::NotFound {
                    test_env::exit_unrun(test, "python3", &error.to_string());
                }
                panic!("cannot start the AT-SPI reader: {error}");
            });
        let stdout = child.stdout.take().expect("piped");
        let (send, said) = mpsc::channel();
        let reader = Self {
            ask: child.stdin.take(),
            said,
            child,
            restore: None,
        };
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let failed = line.is_err();
                if send.send(line).is_err() || failed {
                    break;
                }
            }
        });
        reader
    }

    fn start(test: &str) -> Self {
        let mut reader = Self::spawn(READER, test);
        let mut restore = Command::new("busctl");
        restore.args([
            "--user",
            "set-property",
            "org.a11y.Bus",
            "/org/a11y/bus",
            "org.a11y.Status",
            "IsEnabled",
            "b",
        ]);
        let ready = reader.prepare(restore);
        if let Some(reason) = ready.strip_prefix("UNRUN: ") {
            drop(reader.ask.take());
            let status = Self::wait_until(&mut reader.child, Instant::now() + EXIT_WAIT)
                .expect("the unavailable reader exits")
                .expect("the unavailable reader exit deadline");
            assert_eq!(status.code(), Some(3), "the prerequisite exit status");
            reader
                .restore()
                .expect("restore before reporting unavailable");
            test_env::exit_unrun(test, "AT-SPI reader", reason);
        }
        assert_eq!(ready, "ready", "the reader of the panel starts");
        reader
    }

    fn prepare(&mut self, mut restore: Command) -> String {
        let first = self.line(ANSWER_WAIT);
        if first.starts_with("UNRUN: ") {
            return first;
        }
        let original = first
            .strip_prefix("original ")
            .expect("the original setting");
        assert!(matches!(original, "true" | "false"), "{first}");
        restore.arg(original);
        self.restore = Some(restore);
        writeln!(self.ask.as_mut().expect("piped"), "enable").expect("the reader listens");
        self.line(ANSWER_WAIT)
    }

    fn line(&self, timeout: Duration) -> String {
        self.said
            .recv_timeout(timeout)
            .unwrap_or_else(|error| panic!("AT-SPI reader response deadline: {error:?}"))
            .expect("the reader answers")
            .trim()
            .to_owned()
    }

    fn ask<T: serde::de::DeserializeOwned>(&mut self, question: &str) -> T {
        writeln!(self.ask.as_mut().expect("piped"), "{question}").expect("the reader listens");
        let line = self.line(ANSWER_WAIT);
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{question}: {line:?}: {error}"))
    }

    fn restore(&mut self) -> io::Result<()> {
        let Some(mut command) = self.restore.take() else {
            return Ok(());
        };
        let mut child = command.stdin(Stdio::null()).stdout(Stdio::null()).spawn()?;
        match Self::wait_until(&mut child, Instant::now() + EXIT_WAIT) {
            Ok(Some(status)) if status.success() => Ok(()),
            Ok(Some(status)) => Err(io::Error::other(format!("accessibility restore: {status}"))),
            result => {
                let killed = child.kill();
                let reaped = Self::wait_until(&mut child, Instant::now() + EXIT_WAIT);
                Err(io::Error::other(format!(
                    "accessibility restore deadline: wait={result:?}, kill={killed:?}, reap={reaped:?}"
                )))
            }
        }
    }

    fn wait_until(child: &mut Child, deadline: Instant) -> io::Result<Option<ExitStatus>> {
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Reader {
    /// The reader puts the accessibility setting of the session back once its input ends.
    fn drop(&mut self) {
        drop(self.ask.take());
        let clean = match Self::wait_until(&mut self.child, Instant::now() + EXIT_WAIT) {
            Ok(Some(status)) if status.success() => true,
            Ok(Some(status)) => {
                eprintln!("the AT-SPI reader exited with {status}");
                false
            }
            result => {
                let killed = self.child.kill();
                let reaped = Self::wait_until(&mut self.child, Instant::now() + EXIT_WAIT);
                eprintln!(
                    "AT-SPI reader shutdown deadline: wait={result:?}, kill={killed:?}, reap={reaped:?}"
                );
                false
            }
        };
        let restored = self.restore();
        if let Err(error) = &restored {
            eprintln!("cannot restore the accessibility setting: {error}");
        }
        if (!clean || restored.is_err()) && !std::thread::panicking() {
            panic!("the AT-SPI reader did not stop and restore cleanly");
        }
    }
}

struct PlasmaPanel {
    reader: Reader,
    pointer: Pointer,
    keyboard: Keyboard,
}

impl Panel for PlasmaPanel {
    fn icons(&mut self) -> Option<Vec<(i32, i32)>> {
        self.reader.ask("items")
    }

    fn click(&mut self, (x, y): (i32, i32)) {
        self.pointer.click_at(x, y);
    }

    fn menus(&mut self) -> Vec<Vec<Entry>> {
        self.reader.ask("menus")
    }

    fn press(&mut self, key: Key) {
        let () = self.reader.ask("forget");
        self.keyboard.chord(&[match key {
            Key::Escape => 1,
            Key::Left => 105,
            Key::Right => 106,
            Key::Down => 108,
        }]);
    }

    fn focus(&mut self) -> Option<String> {
        self.reader.ask("focus")
    }
}

#[test]
#[ignore = "requires the disposable KDE Plasma session"]
fn the_open_tray_menu_is_the_menu_of_the_core() {
    const TEST: &str = "the_open_tray_menu_is_the_menu_of_the_core";
    if !test_env::require_profile(TEST, &["kwin-wayland"]) {
        return;
    }
    needs_disposable_desktop(TEST);
    let mut panel = PlasmaPanel {
        reader: Reader::start(TEST),
        pointer: Pointer::start(),
        keyboard: Keyboard::start(),
    };
    let provider =
        tessera_ui_platform_freedesktop::sni_tray_provider(&DrawnValues::for_design(Design::Kde));
    menu::the_open_menu_is_the_menu_of_the_core(&mut panel, &provider, Design::Kde);
}

#[test]
fn a_partial_reader_line_hits_the_deadline_and_reaps_its_child() {
    const TEST: &str = "a_partial_reader_line_hits_the_deadline_and_reaps_its_child";
    let started = Instant::now();
    let pid = std::cell::Cell::new(None);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let reader = Reader::spawn(
            "import time; print('ready', 'partial', sep=chr(10), end='', flush=True); time.sleep(30)",
            TEST,
        );
        pid.set(Some(reader.child.id()));
        assert_eq!(reader.line(ANSWER_WAIT), "ready");
        reader.line(Duration::from_millis(50))
    }));
    let error = failed.expect_err("an incomplete line must reach its deadline");
    let reason = error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .expect("the deadline has a reason");
    assert!(reason.contains("response deadline: Timeout"), "{reason}");
    assert!(started.elapsed() < Duration::from_secs(8));
    let pid = pid.get().expect("the case started its own child");
    assert!(
        !std::path::Path::new(&format!("/proc/{pid}")).exists(),
        "the reader left its child alive or unreaped"
    );
}

#[rstest::rstest]
#[case::disabled("false")]
#[case::enabled("true")]
fn a_forced_reader_shutdown_restores_the_original_accessibility_value(#[case] original: &str) {
    const TEST: &str = "a_forced_reader_shutdown_restores_the_original_accessibility_value";
    let directory = tempfile::tempdir().expect("private setting");
    let setting = directory.path().join("enabled");
    std::fs::write(&setting, original).expect("the original setting");
    let path = serde_json::to_string(setting.to_str().expect("the private path")).unwrap();
    let script = format!(
        r#"import pathlib, sys, time
setting = pathlib.Path({path})
print('original {original}', flush=True)
assert sys.stdin.readline().strip() == 'enable'
assert setting.read_text() == '{original}'
setting.write_text('true')
print('ready', flush=True)
time.sleep(30)
"#
    );
    let started = Instant::now();
    let mut reader = Reader::spawn(&script, TEST);
    let pid = reader.child.id();
    let mut restore = Command::new("/usr/bin/python3");
    restore
        .args([
            "-c",
            "import pathlib, sys; pathlib.Path(sys.argv[1]).write_text(sys.argv[2])",
        ])
        .arg(&setting);
    assert_eq!(reader.prepare(restore), "ready");
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), "true");
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(reader)))
        .expect_err("forced shutdown must remain a failure");
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), original);
    assert!(started.elapsed() < Duration::from_secs(8));
    assert!(
        !std::path::Path::new(&format!("/proc/{pid}")).exists(),
        "forced shutdown left the reader alive or unreaped"
    );
}
