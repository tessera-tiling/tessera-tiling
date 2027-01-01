// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu as the panel of Plasma draws it: opened with the pointer, walked with the keys and
//! read through the accessibility of `plasmashell`.

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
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
import json, sys, threading
def unrun(error):
    print(f'UNRUN: {error}', flush=True)
    sys.exit(3)
try:
    import gi
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi, GLib
except (ImportError, ValueError) as error:
    unrun(error)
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
"#;

fn setting_command(operation: &str) -> Command {
    let mut command = Command::new("busctl");
    command.args([
        "--user",
        operation,
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.a11y.Status",
        "IsEnabled",
    ]);
    if operation == "set-property" {
        command.arg("b");
    }
    command
}

fn bounded_command(command: &mut Command) -> io::Result<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdout = child.stdout.take().expect("piped");
    let (send, said) = mpsc::channel();
    std::thread::spawn(move || {
        let mut output = String::new();
        let result = stdout.read_to_string(&mut output).map(|_| output);
        let _ = send.send(result);
    });
    match Reader::wait_until(&mut child, Instant::now() + EXIT_WAIT) {
        Ok(Some(status)) if status.success() => said
            .recv_timeout(EXIT_WAIT)
            .map_err(|error| io::Error::new(io::ErrorKind::TimedOut, error))?,
        Ok(Some(status)) => Err(io::Error::new(
            io::ErrorKind::NotConnected,
            format!("accessibility command: {status}"),
        )),
        result => {
            let killed = child.kill();
            let reaped = Reader::wait_until(&mut child, Instant::now() + EXIT_WAIT);
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "accessibility command deadline: wait={result:?}, kill={killed:?}, reap={reaped:?}"
                ),
            ))
        }
    }
}

struct Accessibility {
    original: bool,
    restore: Option<Command>,
}

impl Accessibility {
    fn enable(mut read: Command, mut enable: Command, restore: Command) -> io::Result<Self> {
        let original = match bounded_command(&mut read)?.trim() {
            "b true" => true,
            "b false" => false,
            reply => panic!("invalid original accessibility setting: {reply:?}"),
        };
        let setting = Self {
            original,
            restore: Some(restore),
        };
        bounded_command(enable.arg("true")).expect("enable accessibility with restoration armed");
        Ok(setting)
    }

    fn restore(&mut self) -> io::Result<()> {
        let Some(mut command) = self.restore.take() else {
            return Ok(());
        };
        bounded_command(command.arg(self.original.to_string())).map(|_| ())
    }
}

impl Drop for Accessibility {
    fn drop(&mut self) {
        if let Err(error) = self.restore() {
            if std::thread::panicking() {
                eprintln!("cannot restore the accessibility setting: {error}");
            } else {
                panic!("cannot restore the accessibility setting: {error}");
            }
        }
    }
}

struct Reader {
    child: Child,
    ask: Option<ChildStdin>,
    said: Receiver<io::Result<String>>,
    accessibility: Option<Accessibility>,
}

impl Reader {
    fn spawn(script: &str) -> io::Result<Self> {
        let mut child = Command::new("/usr/bin/python3")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().expect("piped");
        let (send, said) = mpsc::channel();
        let reader = Self {
            ask: child.stdin.take(),
            said,
            child,
            accessibility: None,
        };
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let failed = line.is_err();
                if send.send(line).is_err() || failed {
                    break;
                }
            }
        });
        Ok(reader)
    }

    fn start(test: &str) -> Self {
        let mut accessibility = Accessibility::enable(
            setting_command("get-property"),
            setting_command("set-property"),
            setting_command("set-property"),
        )
        .unwrap_or_else(|error| {
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotConnected
            ) {
                test_env::exit_unrun(test, "accessibility setting", &error.to_string());
            }
            panic!("cannot read the accessibility setting: {error}");
        });
        let mut reader = Self::spawn(READER).unwrap_or_else(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                accessibility
                    .restore()
                    .expect("restore before reporting unavailable");
                test_env::exit_unrun(test, "python3", &error.to_string());
            }
            panic!("cannot start the AT-SPI reader: {error}");
        });
        reader.accessibility = Some(accessibility);
        let ready = reader.line(ANSWER_WAIT);
        if let Some(reason) = ready.strip_prefix("UNRUN: ") {
            reader.restore_unavailable();
            test_env::exit_unrun(test, "AT-SPI reader", reason);
        }
        assert_eq!(ready, "ready", "the reader of the panel starts");
        reader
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

    fn restore_unavailable(&mut self) {
        drop(self.ask.take());
        let status = Self::wait_until(&mut self.child, Instant::now() + EXIT_WAIT)
            .expect("the unavailable reader exits")
            .expect("the unavailable reader exit deadline");
        assert_eq!(status.code(), Some(3), "the prerequisite exit status");
        self.accessibility
            .as_mut()
            .expect("restoration armed before enabling")
            .restore()
            .expect("restore before reporting unavailable");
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
    /// Stop and reap the read-only reader before restoring the session setting.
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
        let restored = match &mut self.accessibility {
            Some(setting) => setting.restore(),
            None => Ok(()),
        };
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
    let started = Instant::now();
    let pid = std::cell::Cell::new(None);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let reader = Reader::spawn(
            "import time; print('ready', 'partial', sep=chr(10), end='', flush=True); time.sleep(30)",
        ).expect("the private reader starts");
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

fn fake_setting_command(directory: &std::path::Path, script: &str) -> Command {
    let mut command = Command::new("/usr/bin/python3");
    command
        .args(["-I", "-c"])
        .arg(format!(
            "import os, pathlib, sys, time\ndirectory = pathlib.Path(sys.argv[1])\nsetting = directory / 'enabled'\n{script}"
        ))
        .arg(directory);
    command
}

#[rstest::rstest]
#[case::disabled("false")]
#[case::enabled("true")]
fn a_forced_reader_shutdown_restores_the_original_accessibility_value(#[case] original: &str) {
    let directory = tempfile::tempdir().expect("private setting");
    let setting = directory.path().join("enabled");
    std::fs::write(&setting, original).expect("the original setting");
    let accessibility = Accessibility::enable(
        fake_setting_command(directory.path(), "print('b ' + setting.read_text())"),
        fake_setting_command(directory.path(), "setting.write_text(sys.argv[2])"),
        fake_setting_command(directory.path(), "assert not pathlib.Path('/proc/' + (directory / 'reader').read_text()).exists()\nsetting.write_text(sys.argv[2])"),
    ).expect("the parent enables the private setting");
    let started = Instant::now();
    let mut reader = Reader::spawn("import time; print('ready', flush=True); time.sleep(30)")
        .expect("the private reader starts");
    let pid = reader.child.id();
    std::fs::write(directory.path().join("reader"), pid.to_string()).unwrap();
    reader.accessibility = Some(accessibility);
    assert_eq!(reader.line(ANSWER_WAIT), "ready");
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

#[rstest::rstest]
#[case::disabled_delayed(
    "false",
    "while not (directory / 'late-write').exists(): time.sleep(0.01)\nsetting.write_text('late')"
)]
#[case::enabled_delayed(
    "true",
    "while not (directory / 'late-write').exists(): time.sleep(0.01)\nsetting.write_text('late')"
)]
#[case::disabled_hung("false", "while True: time.sleep(1)")]
#[case::enabled_hung("true", "while True: time.sleep(1)")]
fn a_setting_writer_is_reaped_before_restoration(#[case] original: &str, #[case] hang: &str) {
    let directory = tempfile::tempdir().expect("private setting");
    let setting = directory.path().join("enabled");
    std::fs::write(&setting, original).unwrap();
    let started = Instant::now();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Accessibility::enable(
            fake_setting_command(directory.path(), "print('b ' + setting.read_text())"),
            fake_setting_command(directory.path(), &format!(
                "(directory / 'writer').write_text(str(os.getpid()))\nsetting.write_text('true')\n{hang}"
            )),
            fake_setting_command(directory.path(), "assert not pathlib.Path('/proc/' + (directory / 'writer').read_text()).exists()\nsetting.write_text(sys.argv[2])\n(directory / 'restored').write_text('writer reaped')"),
        ).expect("read the private original");
    })).expect_err("a writer deadline remains a failure");
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), original);
    assert_eq!(
        std::fs::read_to_string(directory.path().join("restored")).unwrap(),
        "writer reaped"
    );
    let pid = std::fs::read_to_string(directory.path().join("writer")).unwrap();
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    std::fs::write(
        directory.path().join("late-write"),
        "released after restore",
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), original);
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[rstest::rstest]
#[case::restored(3, "setting.write_text(sys.argv[2])", true)]
#[case::wrong_status(1, "setting.write_text(sys.argv[2])", false)]
#[case::restore_failed(3, "sys.exit(1)", false)]
#[case::restore_hung(3, "time.sleep(30)", false)]
fn unavailable_requires_a_reaped_status_three_and_successful_restore(
    #[case] status: i32,
    #[case] restore: &str,
    #[case] unavailable: bool,
) {
    let directory = tempfile::tempdir().expect("private setting");
    let setting = directory.path().join("enabled");
    std::fs::write(&setting, "false").unwrap();
    let accessibility = Accessibility::enable(
        fake_setting_command(directory.path(), "print('b ' + setting.read_text())"),
        fake_setting_command(directory.path(), "setting.write_text(sys.argv[2])"),
        fake_setting_command(directory.path(), &format!(
            "assert not pathlib.Path('/proc/' + (directory / 'reader').read_text()).exists()\n(directory / 'restore').write_text(str(os.getpid()))\n{restore}"
        )),
    ).unwrap();
    let mut reader = Reader::spawn(&format!(
        "import sys; print('UNRUN: missing prerequisite', flush=True); sys.exit({status})"
    ))
    .unwrap();
    let pid = reader.child.id();
    std::fs::write(directory.path().join("reader"), pid.to_string()).unwrap();
    reader.accessibility = Some(accessibility);
    assert_eq!(reader.line(ANSWER_WAIT), "UNRUN: missing prerequisite");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        reader.restore_unavailable()
    }));
    assert_eq!(result.is_ok(), unavailable);
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    if unavailable {
        assert_eq!(std::fs::read_to_string(&setting).unwrap(), "false");
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(reader)))
        .expect_err("a nonzero reader exit cannot pass ordinary shutdown");
    let restore_pid = std::fs::read_to_string(directory.path().join("restore")).unwrap();
    assert!(!std::path::Path::new(&format!("/proc/{restore_pid}")).exists());
}
