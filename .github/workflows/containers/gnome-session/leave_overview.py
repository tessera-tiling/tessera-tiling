#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Leaves the Activities overview of the headless GNOME Shell by sending it Escape.

usage (inside the gnome session): leave_overview.py

The headless shell starts with the overview open, which scales every window down: a compositor
capture taken then does not show windows where the extension reports their frames. Escape comes
through org.gnome.Mutter.RemoteDesktop, the compositor's own input injection, so no window
manager role is taken and nothing is faked: Escape on an already closed overview does nothing.
"""
import sys
import time

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

DEST = "org.gnome.Mutter.RemoteDesktop"
ESCAPE = 0xFF1B


def main():
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

    def call(path, iface, method, args=None):
        return bus.call_sync(DEST, path, iface, method, args, None, Gio.DBusCallFlags.NONE, 20000, None).unpack()

    session = call("/org/gnome/Mutter/RemoteDesktop", DEST, "CreateSession")[0]
    iface = DEST + ".Session"
    try:
        call(session, iface, "Start")
        for pressed in (True, False):
            call(session, iface, "NotifyKeyboardKeysym", GLib.Variant("(ub)", (ESCAPE, pressed)))
        time.sleep(1.5)
    finally:
        call(session, iface, "Stop")


if __name__ == "__main__":
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    main()
