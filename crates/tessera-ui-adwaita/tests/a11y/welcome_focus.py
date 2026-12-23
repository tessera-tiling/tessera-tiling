# SPDX-License-Identifier: GPL-3.0-or-later
"""Read only the fixture process. Send Tab only on a dedicated test desktop."""
import json
import os
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib

Atspi.init()
PID = int(sys.argv[1])
ARRANGE = "Arrange my windows"
LOGIN = "Open Tessera when I log in"


def tree(node, path=()):
    yield path, node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from tree(child, path + (index,))


def details(node):
    text = node.get_text_iface()
    return dict(role=node.get_role_name(), name=node.get_name(),
                description=node.get_description(),
                text=text.get_text(0, -1) if text else "")


def snapshot(path, node):
    result = dict(path=path, **details(node))
    result["children"] = [dict(path=p, **details(n)) for p, n in tree(node, path) if p != path]
    for key, kind in (("labelled-by", Atspi.RelationType.LABELLED_BY),
                      ("described-by", Atspi.RelationType.DESCRIBED_BY)):
        result[key] = [details(rel.get_target(i)) for rel in node.get_relation_set()
                       if rel.get_relation_type() == kind for i in range(rel.get_n_targets())]
    print(json.dumps(result, ensure_ascii=False), flush=True)


def focus():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if not app or app.get_process_id() != PID:
            continue
        for j in range(app.get_child_count()):
            window = app.get_child_at_index(j)
            if window.get_name() != "Welcome to Tessera":
                continue
            window.clear_cache()
            nodes = list(tree(window))
            for _, node in nodes:
                node.clear_cache()
            stops = [(p, n) for p, n in nodes if n.get_state_set().contains(Atspi.StateType.FOCUSED)]
            if len(stops) == 1 and window.get_state_set().contains(Atspi.StateType.ACTIVE):
                return stops[0], nodes
    return None


def wait_focus(previous):
    current = None
    deadline = time.monotonic() + (10 if previous is None else 2)
    while time.monotonic() < deadline:
        try:
            current = focus()
            if current and current[0][0] != previous:
                return current
        except GLib.Error:
            pass
        time.sleep(0.05)
    if current:
        snapshot(*current[0])
    raise AssertionError(f"no focus transition from {previous}")


def mutter(path, suffix, method, args=None):
    name = "org.gnome.Mutter.RemoteDesktop"
    return Gio.bus_get_sync(Gio.BusType.SESSION).call_sync(
        name, path, name + suffix, method, args, None, Gio.DBusCallFlags.NONE, 5000
    ).unpack()


def walk(session):
    (start, control), nodes = wait_focus(None)
    snapshot(start, control)
    assert control.get_name() == ARRANGE
    names = [n.get_name() for _, n in nodes if n.get_name()]
    stops = []
    previous = start
    for _ in range(16):
        if session:
            for down in (True, False):
                mutter(session, ".Session", "NotifyKeyboardKeysym",
                       GLib.Variant("(ub)", (0xff09, down)))
        else:
            subprocess.run(["xdotool", "key", "Tab"], check=True)
        (previous, control), _ = wait_focus(previous)
        snapshot(previous, control)
        stops.append(control.get_name())
        if previous == start:
            break
    assert previous == start, "incomplete Tab cycle"
    for action in ("Cycle layout forward", "Focus next window", "Swap with main window",
                   "Float or organize the window", "Enable or disable window organization"):
        assert any(n.startswith(action) and n[len(action):].strip() for n in names), (action, names)
    if os.environ.get("TESSERA_WELCOME_TRACE_ONLY") == "1":
        return
    assert stops == [LOGIN, "Not now", ARRANGE], stops


session = None
try:
    if os.environ.get("GDK_BACKEND") == "wayland":
        session = mutter("/org/gnome/Mutter/RemoteDesktop", "", "CreateSession")[0]
        mutter(session, ".Session", "Start")
        time.sleep(0.5)
    else:
        subprocess.run(["xdotool", "search", "--sync", "--onlyvisible", "--pid", str(PID),
                        "--name", "^Welcome to Tessera$", "windowfocus", "--sync"], check=True)
    walk(session)
finally:
    if session:
        mutter(session, ".Session", "Stop")
