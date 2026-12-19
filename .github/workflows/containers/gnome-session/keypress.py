#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Presses one key chord on the headless GNOME Shell's virtual keyboard, as the compositor's own input.

usage (inside the gnome session): keypress.py KEYSYM [KEYSYM...]
Each KEYSYM is a number (0xffe9) pressed in the order given and released in the reverse order, so
`keypress.py 0xffe9 0xffe1 0xffc4` is Alt+Shift+F7.

org.gnome.Mutter.RemoteDesktop injects the events inside Mutter: they reach the same key-binding
machinery as a physical keyboard (including `Meta.Display.grab_accelerator`), which a client-side
fake such as xdotool on XWayland never does.
"""
import sys
import time

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

DEST = "org.gnome.Mutter.RemoteDesktop"
SESSION_IFACE = DEST + ".Session"


def main(keysyms):
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

    def call(path, iface, method, args=None):
        reply = bus.call_sync(DEST, path, iface, method, args, None, Gio.DBusCallFlags.NONE, 20000, None)
        return reply.unpack() if reply is not None else ()

    session = call("/org/gnome/Mutter/RemoteDesktop", DEST, "CreateSession")[0]
    call(session, SESSION_IFACE, "Start")
    try:
        for press in (True, False):
            for keysym in keysyms if press else reversed(keysyms):
                call(session, SESSION_IFACE, "NotifyKeyboardKeysym", GLib.Variant("(ub)", (keysym, press)))
                time.sleep(0.05)
    finally:
        call(session, SESSION_IFACE, "Stop")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main([int(arg, 0) for arg in sys.argv[1:]])
