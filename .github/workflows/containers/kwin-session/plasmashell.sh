#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Starts plasmashell (desktop, default panel, task manager, system tray) on the session that
# entrypoint-wayland.sh brought up, and waits until it owns its bus name. Run it from the CMD of
# the `kwin-wayland` live session (it needs that session's bus and WAYLAND_DISPLAY); the
# caller stops it with the PID it prints on stdout.
# usage: plasmashell.sh [LOG]   (default $XDG_RUNTIME_DIR/plasmashell.log)
set -eu

log=${1:-$XDG_RUNTIME_DIR/plasmashell.log}
command -v plasmashell >/dev/null || {
    echo "plasmashell missing from the image (.github/workflows/containers/kwin-session/provision.sh installs plasma-desktop)" >&2
    exit 1
}
QT_QPA_PLATFORM=wayland plasmashell --no-respawn >"$log" 2>&1 &
pid=$!
for _ in $(seq 1 150); do
    gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
        --method org.freedesktop.DBus.NameHasOwner org.kde.plasmashell 2>/dev/null | grep -q true && {
        echo "$pid"
        exit 0
    }
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.2
done
echo "plasmashell did not come up; see $log" >&2
exit 1
