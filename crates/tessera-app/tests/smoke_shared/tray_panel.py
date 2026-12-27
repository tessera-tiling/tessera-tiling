# SPDX-License-Identifier: GPL-3.0-or-later
"""Read the real Shell actor or the real SNI host's requests and their replies."""

import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib

DESKTOP, CONTROLLER = sys.argv[1:]
BUS = "org.freedesktop.DBus"
WATCHER = "org.kde.StatusNotifierWatcher"
APP = "app.tesseratiling.Tessera"
MENU = "com.canonical.dbusmenu"


def unrun(reason):
    print(f"UNRUN: {reason}", flush=True)
    raise SystemExit(3)


def command(*args):
    return subprocess.check_output(args, text=True, timeout=6).strip()


def call(bus, service, path, interface, method, args=None):
    value = bus.call_sync(service, path, interface, method, args, None,
                          Gio.DBusCallFlags.NONE, 3000, None)
    return value.unpack()


def bus_call(bus, method, name):
    return call(bus, BUS, "/org/freedesktop/DBus", BUS, method,
                GLib.Variant("(s)", (name,)))[0]


def until(read, seconds=8):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = read()
        if value:
            return value
        time.sleep(0.1)
    return None


def nodes(node, depth=0):
    if depth > 16:
        return
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from nodes(child, depth + 1)


def panel_nodes(*names):
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app and app.get_name() in names:
            yield from nodes(app)


def label(node):
    return node.get_name() or ""


def shown(node):
    return node.get_state_set().contains(Atspi.StateType.SHOWING)


def at(node):
    component = node.get_component_iface()
    rect = component.get_extents(Atspi.CoordType.SCREEN) if component else None
    if rect and min(rect.width, rect.height) > 0 and min(rect.x, rect.y) >= 0:
        return (rect.x + rect.width // 2, rect.y + rect.height // 2)


def first(predicate, *names):
    try:
        return next((n for n in panel_nodes(*names) if predicate(n)), None)
    except GLib.Error:
        return None


def gnome_menu(bus):
    actor = until(lambda: first(lambda n: shown(n) and label(n).startswith("Tessera:")
                               and n.get_role_name() == "panel", "gnome-shell"))
    if not actor or not at(actor):
        unrun("GNOME Shell did not expose a Tessera panel actor with on-screen bounds")
    print(f"GNOME panel PID={actor.get_process_id()} role={actor.get_role_name()} name={label(actor)!r}", flush=True)
    service = "org.gnome.Mutter.RemoteDesktop"
    session = call(bus, service, "/org/gnome/Mutter/RemoteDesktop", service, "CreateSession")[0]
    iface = service + ".Session"

    def input_call(method, sig, *args):
        call(bus, service, session, iface, method, GLib.Variant(sig, args))

    def click(x, y):
        # Move to the first monitor's origin before targeting the accessible bounds.
        for _ in range(16):
            input_call("NotifyPointerMotionRelative", "(dd)", -300.0, 0.0)
        for _ in range(16):
            input_call("NotifyPointerMotionRelative", "(dd)", 0.0, -300.0)
        input_call("NotifyPointerMotionRelative", "(dd)", float(x), float(y))
        for down in (True, False):
            input_call("NotifyPointerButton", "(ib)", 272, down)

    call(bus, service, session, iface, "Start")
    try:
        click(*at(actor))
        menu = until(lambda: first(lambda n: shown(n) and label(n) == "Tessera"
                                  and n.get_role_name() == "menu", "gnome-shell"))
        if not menu:
            unrun("a real click did not expose the GNOME Shell menu")
        layout = next((n for n in nodes(menu) if shown(n) and label(n).startswith("Layout in ")), None)
        if layout and at(layout):
            click(*at(layout))
        rows = [(n.get_role_name(), label(n), n.get_state_set().contains(Atspi.StateType.CHECKED))
                for n in nodes(menu) if shown(n) and label(n)]
        print("GNOME visible menu:", rows, flush=True)
        if not any(checked and name in {"Main on left", "Columns", "Main on top"}
                   for _, name, checked in rows):
            unrun("GNOME Shell AT-SPI did not expose the selected layout as checked")
        assert any("Alt" in name and "T" in name for _, name, _ in rows), rows
    finally:
        for _ in range(2):
            for down in (True, False):
                input_call("NotifyKeyboardKeysym", "(ub)", 0xff1b, down)
        call(bus, service, session, iface, "Stop")


class Traffic:
    def __init__(self):
        self.messages = []
        address = os.environ["DBUS_SESSION_BUS_ADDRESS"]
        flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
        self.bus = Gio.DBusConnection.new_for_address_sync(address, flags, None, None)
        self.bus.set_exit_on_close(False)
        call(self.bus, BUS, "/org/freedesktop/DBus", BUS + ".Monitoring", "BecomeMonitor",
             GLib.Variant("(asu)", (["type='method_call',interface='org.freedesktop.DBus.Properties'",
                                    f"type='method_call',interface='{MENU}'", "type='method_return'"], 0)))
        self.bus.add_filter(self.capture, None)

    def capture(self, _connection, message, incoming, _data):
        if incoming:
            if message.get_message_type() == Gio.DBusMessageType.METHOD_CALL:
                self.messages.append((message.get_sender(), message.get_destination(),
                                      message.get_serial(), message.get_path(), message.get_member()))
            elif message.get_message_type() == Gio.DBusMessageType.METHOD_RETURN:
                body = message.get_body()
                self.messages.append((message.get_sender(), message.get_destination(),
                                      message.get_reply_serial(), body.unpack() if body else (), None))
        return message if not incoming else None

    def pairs(self, callers, item):
        asked = {}
        for sender, dest, serial, value, method in self.messages[:]:
            if sender in callers and dest in item and method:
                asked[(sender, serial)] = (value, method)
            elif sender in item and method is None and (dest, serial) in asked:
                path, member = asked[(dest, serial)]
                yield dest, path, member, value


def owned_names(pid):
    return {row.split()[0] for row in command("busctl", "--user", "--no-pager", "list").splitlines()
            if len(row.split()) > 2 and row.split()[1] == str(pid)}


def rows_in(value):
    if isinstance(value, (tuple, list)):
        if len(value) >= 2 and isinstance(value[0], int) and isinstance(value[1], dict):
            yield value[1]
        for child in value:
            yield from rows_in(child)


def sni_menu(bus, traffic, process):
    panel = "org.kde.plasmashell" if DESKTOP == "KDE" else WATCHER
    if not bus_call(bus, "NameHasOwner", panel):
        unrun(f"native panel name {panel} has no owner")
    panel_pid = bus_call(bus, "GetConnectionUnixProcessID", panel)
    callers = owned_names(panel_pid)

    def pairs():
        return list(traffic.pairs(callers, owned_names(process.pid)))

    publication = until(lambda: [p for p in pairs() if p[1].endswith("StatusNotifierItem")
                                  and p[2] in ("Get", "GetAll")])
    if not publication:
        unrun(f"panel PID {panel_pid} did not read the test controller's item ({owned_names(process.pid)})")
    print(f"SNI host PID={panel_pid} names={sorted(callers)} property calls={len(publication)}", flush=True)
    override = os.environ.get("TESSERA_TRAY_CLICK")
    if override:
        point = tuple(map(int, override.split(",")))
    else:
        actors = ("plasmashell",) if DESKTOP == "KDE" else ("xfce4-panel", "wrapper-2.0")
        actor = first(lambda n: shown(n) and label(n).startswith("Tessera"), *actors)
        point = at(actor) if actor else None
    if not point:
        unrun("native panel has no accessible test-item bounds; provide TESSERA_TRAY_CLICK=x,y for that disposable panel")
    x, y = map(str, point)
    clicked_after = len(pairs())
    if DESKTOP == "KDE":
        command("ydotool", "mousemove", "--absolute", "-x", x, "-y", y)
        command("ydotool", "click", "0xC0")
    else:
        command("xdotool", "mousemove", x, y, "click", "1")
    requested = until(lambda: [p for p in pairs()[clicked_after:] if p[2] in
                              ("GetLayout", "AboutToShow", "AboutToShowGroup")])
    if not requested:
        unrun(f"panel PID {panel_pid} made no menu request after a real click at {point}")
    print("Panel click requests:", [(p[0], p[2]) for p in requested], flush=True)
    entries = [row for _, _, method, body in pairs() if method in
               ("GetLayout", "GetGroupProperties") for row in rows_in(body)]
    if not any(row.get("toggle-type") == "radio" for row in entries):
        unrun("the panel did not request the radio role in its menu properties")
    assert any(row.get("toggle-type") == "radio" and row.get("toggle-state") == 1
               for row in entries), entries
    assert any(any("Alt" in press and "T" in press for press in row.get("shortcut", ()))
               for row in entries), entries


def main():
    Atspi.init()
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    service = os.environ.get("TESSERA_TRAY_SUSPEND_SERVICE")
    suspended = False
    if not shutil.which("busctl"):
        unrun("busctl is not installed")
    if bus_call(bus, "NameHasOwner", APP):
        pid = bus_call(bus, "GetConnectionUnixProcessID", APP)
        if service != "tessera.service" or command("systemctl", "--user", "show", "-p", "MainPID",
                                                  "--value", service) != str(pid):
            unrun(f"another Tessera controller owns the session name (PID {pid})")
        command("systemctl", "--user", "stop", service)
        suspended = True
    try:
        with tempfile.TemporaryDirectory(prefix="tessera-panel-") as home:
            config = Path(home, "config", "tessera")
            config.mkdir(parents=True)
            Path(config, "tessera.yml").write_text("toggle-tiling:\n  mod: mod1\n  key: t\n")
            traffic = None if DESKTOP == "GNOME" else Traffic()
            env = dict(os.environ, XDG_CONFIG_HOME=str(config.parent), XDG_STATE_HOME=home + "/state",
                       XDG_CACHE_HOME=home + "/cache", XDG_CURRENT_DESKTOP=DESKTOP)
            with subprocess.Popen([CONTROLLER, "--autostart"], env=env) as process:
                try:
                    if not until(lambda: process.poll() is not None or bus_call(bus, "NameHasOwner", APP)):
                        unrun("staged controller did not claim the session name")
                    assert process.poll() is None, f"staged controller exited with {process.returncode}"
                    if traffic is None:
                        gnome_menu(bus)
                    else:
                        sni_menu(bus, traffic, process)
                finally:
                    if process.poll() is None:
                        process.terminate()
                    try:
                        process.wait(timeout=4)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()
                    if traffic:
                        traffic.bus.close_sync(None)
    finally:
        if suspended:
            command("systemctl", "--user", "start", service)


def stop(_signum, _frame):
    raise SystemExit(124)


signal.signal(signal.SIGTERM, stop)
main()
