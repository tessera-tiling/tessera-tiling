// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu as the panel of Plasma draws it: opened with the pointer, walked with the keys and
//! read through the accessibility of `plasmashell`.

use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::common::test_env;
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::live_session::needs_disposable_desktop;
use tessera_backend_test_support::pointer::{Keyboard, Pointer};
use tessera_ui::Design;
use tessera_ui::toolkit::drawn::DrawnValues;

#[path = "../smoke_shared/tray_menu.rs"]
mod menu;
use menu::{Entry, Key, Panel};

/// Answers one line of JSON for each line it reads: `items` gives the middle of each Tessera icon,
/// `menus` the entries of each open menu, `focus` the entry that took the keyboard since `forget`.
/// Plasma lists an open menu in no accessible window: the menu comes with the event that shows it.
const READER: &str = r#"
import json, subprocess, sys, threading
import gi
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi, GLib
BUS = ['org.a11y.Bus', '/org/a11y/bus', 'org.a11y.Status', 'IsEnabled']
def busctl(*args):
    return subprocess.run(['busctl', '--user', *args], check=True, capture_output=True, text=True).stdout
enabled = busctl('get-property', *BUS).split()[1]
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
try:
    loop.run()
finally:
    busctl('set-property', *BUS, 'b', enabled)
"#;

struct Reader {
    child: Child,
    ask: Option<ChildStdin>,
    said: BufReader<ChildStdout>,
}

impl Reader {
    fn start() -> Self {
        let mut child = Command::new("/usr/bin/python3")
            .args(["-c", READER])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 with AT-SPI");
        let mut reader = Self {
            ask: child.stdin.take(),
            said: BufReader::new(child.stdout.take().expect("piped")),
            child,
        };
        assert_eq!(reader.line(), "ready", "the reader of the panel starts");
        reader
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        self.said.read_line(&mut line).expect("the reader answers");
        line.trim().to_owned()
    }

    fn ask<T: serde::de::DeserializeOwned>(&mut self, question: &str) -> T {
        writeln!(self.ask.as_mut().expect("piped"), "{question}").expect("the reader listens");
        let line = self.line();
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{question}: {line:?}: {error}"))
    }
}

impl Drop for Reader {
    /// The reader puts the accessibility setting of the session back once its input ends.
    fn drop(&mut self) {
        drop(self.ask.take());
        let _ = self.child.wait();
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
        reader: Reader::start(),
        pointer: Pointer::start(),
        keyboard: Keyboard::start(),
    };
    let provider =
        tessera_ui_platform_freedesktop::sni_tray_provider(&DrawnValues::for_design(Design::Kde));
    menu::the_open_menu_is_the_menu_of_the_core(&mut panel, &provider, Design::Kde);
}
