# SPDX-License-Identifier: GPL-3.0-or-later
"""Operate only the welcome window of the controller started by this test."""
from pathlib import Path
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib

pid, step = sys.argv[1:]
Atspi.init()


def children(node):
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield child


def descendants(node):
    yield node
    for child in children(node):
        yield from descendants(child)


def by_name(nodes):
    """One node for each name. The text of a GTK button repeats the name of the button."""
    found = {}
    for node in nodes:
        name = node.get_name()
        if not name:
            continue
        rank = (node.get_state_set().contains(Atspi.StateType.CHECKABLE),
                node.get_role() != Atspi.Role.LABEL)
        if name not in found or rank > found[name][0]:
            found[name] = (rank, node)
    return {name: node for name, (_, node) in found.items()}


def click(node):
    # A text has actions too, and none of them presses the button around it.
    assert node.get_role() != Atspi.Role.LABEL, node.get_name()
    actions = node.get_action_iface()
    assert actions and actions.get_n_actions(), node.get_name()
    assert actions.do_action(0), node.get_name()


def toggle_box(window, node):
    """Press the box once. The caller reads its state again and repeats."""
    actions = node.get_action_iface()
    if actions and actions.get_n_actions():
        click(node)
        return
    # GTK offers no action on a check box: press it with the space key, as a person does.
    states = node.get_state_set()
    if not states.contains(Atspi.StateType.FOCUSED):
        assert node.get_component_iface().grab_focus(), node.get_name()
    elif window.get_state_set().contains(Atspi.StateType.ACTIVE):
        assert Atspi.generate_keyboard_event(0x20, "", Atspi.KeySynthType.SYM)


def belongs_to_controller(candidate):
    if candidate == int(pid):
        return True
    # On Wayland the accessibility peer can be the preferences-only child.
    process = Path("/proc") / str(candidate)
    try:
        args = (process / "cmdline").read_bytes().split(b"\0")
        status = (process / "status").read_text().splitlines()
    except OSError:
        return False
    return b"--preferences-window" in args and any(
        line.split() == ["PPid:", pid] for line in status
    )


def check():
    windows = [
        window
        for app in children(Atspi.get_desktop(0))
        if belongs_to_controller(app.get_process_id())
        for window in children(app)
        if window.get_state_set().contains(Atspi.StateType.SHOWING)
    ]
    welcome = [w for w in windows if w.get_name() == "Welcome to Tessera"]
    seen[:] = [(w.get_name(), w.get_state_set().contains(Atspi.StateType.ACTIVE),
                [n.get_name() for n in descendants(w) if n.get_name()]) for w in windows]
    if step == "absent":
        return not welcome
    assert len(welcome) <= 1
    if not welcome:
        return False
    assert not any("Preferences" in w.get_name() for w in windows)
    controls = by_name(descendants(welcome[0]))
    if step in ("Install…", "Install", "Cancel"):
        candidates = by_name(node for win in windows for node in descendants(win)
                             if node.get_state_set().contains(Atspi.StateType.SHOWING))
        if step not in candidates:
            return False
        click(candidates[step])
        return True
    if step in ("gnome", "kwin"):
        button = controls.get("Arrange my windows")
        if not button:
            return False
        enabled = button.get_state_set().contains(Atspi.StateType.ENABLED)
        if step == "gnome":
            return not enabled and any("Log out and in again" in label for label in controls)
        return enabled
    if not all(name in controls for name in ("Open Tessera when I log in", "Not now", "Arrange my windows")):
        return False
    if step == "close":
        if not welcome[0].get_state_set().contains(Atspi.StateType.ACTIVE):
            return False
        assert Atspi.generate_keyboard_event(0xff1b, "", Atspi.KeySynthType.SYM)
        return True
    if step == "show":
        for label in ("Cycle layout forward", "Focus next window", "Swap with main window",
                      "Float or organize the window", "Enable or disable window organization"):
            if not any(name.startswith(label) and name[len(label):].strip() for name in controls):
                return False
        return True
    toggle = controls["Open Tessera when I log in"]
    if step in ("off", "on"):
        if toggle.get_state_set().contains(Atspi.StateType.CHECKED) != (step == "on"):
            toggle_box(welcome[0], toggle)
            time.sleep(0.25)
            return False
    else:
        click(controls[step])
    return True


seen = []
deadline = time.monotonic() + 20
while True:
    try:
        if check():
            break
    except GLib.Error:
        # A child may disappear while the window refreshes.
        pass
    assert time.monotonic() < deadline, f"{step}: windows (name, active, controls) {seen}"
    time.sleep(0.1)
