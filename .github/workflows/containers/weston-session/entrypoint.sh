#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs "$@" with WAYLAND_DISPLAY set to a private headless weston socket. No X display and
# no session bus: DBUS_SESSION_BUS_ADDRESS points at nothing. The container has its own /tmp
# and no network.
set -eu

[ "$#" -gt 0 ] || {
    echo "usage: entrypoint.sh CMD [ARG...]" >&2
    exit 2
}

unset DISPLAY
export DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent
export XDG_RUNTIME_DIR=/tmp/xdg-run
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"

socket=tessera-$$
weston --backend=headless --socket="$socket" --no-config --idle-time=0 \
    >"$XDG_RUNTIME_DIR/weston.log" 2>&1 &
weston_pid=$!

i=0
until [ -S "$XDG_RUNTIME_DIR/$socket" ]; do
    i=$((i + 1))
    [ "$i" -le 100 ] || {
        echo "weston did not open $socket (log $XDG_RUNTIME_DIR/weston.log)" >&2
        exit 1
    }
    sleep 0.1
done

export WAYLAND_DISPLAY="$socket"
rc=0
"$@" || rc=$?
kill "$weston_pid" 2>/dev/null || true
wait "$weston_pid" 2>/dev/null || true
exit "$rc"
