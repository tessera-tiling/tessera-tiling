# SPDX-License-Identifier: GPL-3.0-or-later
"""Operate only the welcome window of the controller started by this test."""
import os
from pathlib import Path
import subprocess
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


TAB, SPACE, ESCAPE = (0xff09, 15), (0x20, 57), (0xff1b, 1)


def press_key(key):
    """Press one key, given as its keysym and its evdev code.

    A key of AT-SPI reaches X11 windows only. On Wayland the compositor has to send it.
    """
    keysym, code = key
    profile = os.environ.get("TESSERA_TEST_ENV", "").split(":")[0]
    if profile == "gnome-wayland":
        command = [sys.executable, "-c", os.environ["TESSERA_KEYPRESS"], hex(keysym)]
    elif profile == "kwin-wayland":
        command = ["ydotool", "key", f"{code}:1", f"{code}:0"]
    else:
        assert Atspi.generate_keyboard_event(keysym, "", Atspi.KeySynthType.SYM)
        return
    subprocess.run(command, check=True)


def toggle_box(window, node):
    """Do one step to press the box. The caller reads its state again and repeats."""
    actions = node.get_action_iface()
    if actions and actions.get_n_actions():
        click(node)
        return
    # GTK 4 gives a check box no action and refuses grab_focus: use Tab and Space, as a person does.
    if window.get_state_set().contains(Atspi.StateType.ACTIVE):
        focused = node.get_state_set().contains(Atspi.StateType.FOCUSED)
        press_key(SPACE if focused else TAB)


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
        press_key(ESCAPE)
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
