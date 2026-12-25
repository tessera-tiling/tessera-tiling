#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Drives one input device of the private `kwin_wayland --virtual` through KWin's own EIS endpoint.

KWin hands a libei socket to any client of its session bus that calls
`org.kde.KWin.EIS.RemoteDesktop.connectToEIS`; the device then acts exactly as if it had
been plugged in (no fake-input authorisation, no portal). The tools come from the kwin-session
image (`python-gobject`, `libei`): the host provides nothing.

The argument is `pointer` or `keyboard`. Protocol, one line each way; every request is answered
`done` once its frames are flushed. The first line printed is `ready`.

- pointer: `x y` (logical pixels, absolute) moves there; `x y click`, `x y press` and
  `x y release` send left-button events.
- keyboard: evdev key codes, pressed in the given order and released in the reverse one.
"""
import ctypes
import os
import select
import sys
import time

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

RD_KEYBOARD, RD_POINTER = 1, 2  # org.kde.KWin.EIS.RemoteDesktop device types
CAP_POINTER_ABSOLUTE = 1 << 1
CAP_KEYBOARD = 1 << 2
CAP_BUTTON = 1 << 5
BTN_LEFT = 0x110
EI_EVENT_DISCONNECT = 2
EI_EVENT_SEAT_ADDED = 3
EI_EVENT_DEVICE_ADDED = 5
EI_EVENT_DEVICE_RESUMED = 8

lib = ctypes.CDLL("libei.so.1")
lib.ei_new_sender.restype = ctypes.c_void_p
lib.ei_new_sender.argtypes = [ctypes.c_void_p]
lib.ei_configure_name.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
lib.ei_setup_backend_fd.argtypes = [ctypes.c_void_p, ctypes.c_int]
lib.ei_get_fd.argtypes = [ctypes.c_void_p]
lib.ei_dispatch.argtypes = [ctypes.c_void_p]
lib.ei_get_event.restype = ctypes.c_void_p
lib.ei_get_event.argtypes = [ctypes.c_void_p]
lib.ei_event_get_type.argtypes = [ctypes.c_void_p]
lib.ei_event_get_seat.restype = ctypes.c_void_p
lib.ei_event_get_seat.argtypes = [ctypes.c_void_p]
lib.ei_event_get_device.restype = ctypes.c_void_p
lib.ei_event_get_device.argtypes = [ctypes.c_void_p]
lib.ei_event_unref.argtypes = [ctypes.c_void_p]
lib.ei_seat_bind_capabilities.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int]
lib.ei_device_has_capability.argtypes = [ctypes.c_void_p, ctypes.c_int]
lib.ei_device_has_capability.restype = ctypes.c_bool
lib.ei_device_ref.restype = ctypes.c_void_p
lib.ei_device_ref.argtypes = [ctypes.c_void_p]
lib.ei_device_start_emulating.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
lib.ei_device_pointer_motion_absolute.argtypes = [ctypes.c_void_p, ctypes.c_double, ctypes.c_double]
lib.ei_device_button_button.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_bool]
lib.ei_device_keyboard_key.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_bool]
lib.ei_device_frame.argtypes = [ctypes.c_void_p, ctypes.c_uint64]
lib.ei_log_set_priority.argtypes = [ctypes.c_void_p, ctypes.c_int]
lib.ei_now.restype = ctypes.c_uint64
lib.ei_now.argtypes = [ctypes.c_void_p]


# KWin drops the EIS context when the caller's bus name vanishes: the connection lives as long as we do.
BUS = Gio.bus_get_sync(Gio.BusType.SESSION, None)


# The device type to ask KWin for, the capability the device must have, and the seat capabilities
# to bind (`ei_seat_bind_capabilities` ends its list at the first 0).
DEVICES = {
    "pointer": (RD_POINTER, CAP_POINTER_ABSOLUTE, (CAP_POINTER_ABSOLUTE, CAP_BUTTON, 0)),
    "keyboard": (RD_KEYBOARD, CAP_KEYBOARD, (CAP_KEYBOARD, 0, 0)),
}


def connect_fd(rd_type):
    reply, fds = BUS.call_with_unix_fd_list_sync(
        "org.kde.KWin",
        "/org/kde/KWin/EIS/RemoteDesktop",
        "org.kde.KWin.EIS.RemoteDesktop",
        "connectToEIS",
        GLib.Variant("(i)", (rd_type,)),
        GLib.VariantType("(hi)"),
        Gio.DBusCallFlags.NONE,
        10000,
        None,
        None,
    )
    return fds.get(reply.unpack()[0])


def pump(ei, device, timeout, capability, bound):
    """Dispatches libei until the device is resumed or `timeout` passes; (resumed, device)."""
    ready = select.select([lib.ei_get_fd(ei)], [], [], timeout)[0]
    if ready:
        lib.ei_dispatch(ei)
    while True:
        event = lib.ei_get_event(ei)
        if not event:
            return False, device
        kind = lib.ei_event_get_type(event)
        if kind == EI_EVENT_DISCONNECT:
            sys.exit("eis: disconnected")
        if kind == EI_EVENT_SEAT_ADDED:
            lib.ei_seat_bind_capabilities(lib.ei_event_get_seat(event), *bound)
        elif kind == EI_EVENT_DEVICE_ADDED:
            added = lib.ei_event_get_device(event)
            if lib.ei_device_has_capability(added, capability):
                device = lib.ei_device_ref(added)
        elif kind == EI_EVENT_DEVICE_RESUMED and device:
            lib.ei_device_start_emulating(device, 1)
            lib.ei_event_unref(event)
            return True, device
        lib.ei_event_unref(event)


def pointer_request(ei, device, fields):
    x, y = float(fields[0]), float(fields[1])
    lib.ei_device_pointer_motion_absolute(device, x, y)
    lib.ei_device_frame(device, lib.ei_now(ei))
    lib.ei_dispatch(ei)
    if fields[2:] in (["click"], ["press"], ["release"]):
        if fields[2] != "release":
            time.sleep(0.5)  # the toolkit needs the enter before the press
        states = {"click": (True, False), "press": (True,), "release": (False,)}
        for pressed in states[fields[2]]:
            lib.ei_device_button_button(device, BTN_LEFT, pressed)
            lib.ei_device_frame(device, lib.ei_now(ei))
            lib.ei_dispatch(ei)
            if fields[2] != "release":
                time.sleep(0.1)


def keyboard_request(ei, device, fields):
    codes = [int(code) for code in fields]
    for keys, pressed in ((codes, True), (codes[::-1], False)):
        for code in keys:
            lib.ei_device_keyboard_key(device, code, pressed)
            lib.ei_device_frame(device, lib.ei_now(ei))
            lib.ei_dispatch(ei)


def main():
    kind = sys.argv[1]
    rd_type, capability, bound = DEVICES[kind]
    request = {"pointer": pointer_request, "keyboard": keyboard_request}[kind]
    ei = lib.ei_new_sender(None)
    lib.ei_configure_name(ei, b"tessera-smoke")
    if os.environ.get("EI_DEBUG"):
        lib.ei_log_set_priority(ei, 10)
    if lib.ei_setup_backend_fd(ei, connect_fd(rd_type)) != 0:
        sys.exit("eis: setup failed")
    device = None
    for _ in range(100):
        resumed, device = pump(ei, device, 0.2, capability, bound)
        if resumed:
            break
    else:
        sys.exit(f"eis: no resumed {kind} device")
    print("ready", flush=True)
    for line in sys.stdin:
        request(ei, device, line.split())
        print("done", flush=True)


main()
