// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu as the panel of Plasma draws it: opened with the pointer, walked with the keys and
//! read through the accessibility of `plasmashell`.

use std::io::{self, BufRead as _, BufReader, Read as _, Seek as _, Write as _};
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

struct CommandChild {
    child: Option<Child>,
    wait: fn(&mut Child, Instant) -> io::Result<Option<ExitStatus>>,
}

impl CommandChild {
    fn new() -> Self {
        Self {
            child: None,
            wait: Reader::wait_until,
        }
    }

    fn run(&mut self, command: &mut Command) -> io::Result<String> {
        assert!(self.child.is_none(), "the previous command must be reaped");
        let mut output = tempfile::tempfile()?;
        let stdout = output.try_clone()?;
        self.child = Some(command.stdin(Stdio::null()).stdout(stdout).spawn()?);
        let result = (self.wait)(
            self.child.as_mut().expect("owned"),
            Instant::now() + EXIT_WAIT,
        );
        match result {
            Ok(Some(status)) => {
                drop(self.child.take());
                if !status.success() {
                    return Err(io::Error::new(
                        io::ErrorKind::NotConnected,
                        format!("accessibility command: {status}"),
                    ));
                }
                output.rewind()?;
                let mut text = String::new();
                output.read_to_string(&mut text)?;
                Ok(text)
            }
            result => {
                self.stop()?;
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("accessibility command deadline: wait={result:?}"),
                ))
            }
        }
    }

    fn stop(&mut self) -> io::Result<()> {
        let Some(child) = &mut self.child else {
            return Ok(());
        };
        let killed = child.kill();
        let reaped = (self.wait)(child, Instant::now() + EXIT_WAIT);
        if matches!(reaped, Ok(Some(_))) {
            drop(self.child.take());
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("accessibility writer still unconfirmed: kill={killed:?}, reap={reaped:?}"),
        ))
    }
}

impl Drop for CommandChild {
    fn drop(&mut self) {
        if let Err(error) = self.stop() {
            // An unconfirmed child must not be dropped or permit a later restore.
            Box::leak(Box::new(Self {
                child: self.child.take(),
                wait: self.wait,
            }));
            eprintln!("restoration unverified; retaining command ownership: {error}");
        }
    }
}

struct Accessibility {
    original: bool,
    restore: Option<Command>,
    command: CommandChild,
    restored: bool,
}

impl Accessibility {
    fn enable(mut read: Command, mut enable: Command, restore: Command) -> io::Result<Self> {
        let mut command = CommandChild::new();
        let original = match command.run(&mut read)?.trim() {
            "b true" => true,
            "b false" => false,
            reply => panic!("invalid original accessibility setting: {reply:?}"),
        };
        let mut setting = Self {
            original,
            restore: Some(restore),
            command,
            restored: false,
        };
        setting
            .command
            .run(enable.arg("true"))
            .expect("enable accessibility with restoration armed");
        Ok(setting)
    }

    fn restore(&mut self) -> io::Result<()> {
        self.command.stop()?;
        let Some(mut command) = self.restore.take() else {
            return if self.restored {
                Ok(())
            } else {
                Err(io::Error::other("accessibility restoration unverified"))
            };
        };
        self.command.run(command.arg(self.original.to_string()))?;
        self.restored = true;
        Ok(())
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

#[path = "tray_menu_live/tests.rs"]
mod tests;
