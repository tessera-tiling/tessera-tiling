#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Saves one frame of the headless GNOME Shell's first monitor as PNG, taken by the compositor.

usage (inside the gnome session): screencast.py OUT.png

org.gnome.Shell.Screenshot cannot be used here: the shell has no GPU, so it has no framebuffer to
read back. org.gnome.Mutter.ScreenCast publishes the composited frames through PipeWire instead;
this records the monitor, lets pipewiresrc take a frame and encodes it with pngenc.
"""
import os
import subprocess
import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

DEST = "org.gnome.Mutter.ScreenCast"
SESSION_IFACE = DEST + ".Session"


def main(out):
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

    def call(path, iface, method, args=None):
        return bus.call_sync(DEST, path, iface, method, args, None, Gio.DBusCallFlags.NONE, 20000, None).unpack()

    session = call("/org/gnome/Mutter/ScreenCast", DEST, "CreateSession", GLib.Variant("(a{sv})", ({},)))[0]
    stream = call(session, SESSION_IFACE, "RecordMonitor", GLib.Variant("(sa{sv})", ("", {})))[0]
    node = []
    loop = GLib.MainLoop()

    def on_stream_added(_conn, _sender, _path, _iface, _name, params, _data):
        node.append(params.unpack()[0])
        loop.quit()

    bus.signal_subscribe(
        DEST, DEST + ".Stream", "PipeWireStreamAdded", stream, None, Gio.DBusSignalFlags.NONE, on_stream_added, None
    )
    try:
        call(session, SESSION_IFACE, "Start")
        GLib.timeout_add_seconds(15, loop.quit)
        loop.run()
        if not node:
            sys.exit("screencast: the shell published no PipeWire stream (are pipewire and wireplumber running?)")
        subprocess.run(
            ["gst-launch-1.0", "-q", "pipewiresrc", f"path={node[0]}", "num-buffers=5", "!", "videoconvert", "!",
             "pngenc", "snapshot=true", "!", "filesink", f"location={out}"],
            check=True,
            timeout=60,
        )
    finally:
        call(session, SESSION_IFACE, "Stop")
    if os.path.getsize(out) == 0:
        sys.exit(f"screencast: {out} is empty")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
