#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs "$@" with no compositor, display or bus of its own: the kwin image used as a plain tool
# container (dunst, Xvfb, xprop, dbus-daemon, node) for profiles that start their own servers.
set -eu
[ "$#" -gt 0 ] || {
    echo "usage: entrypoint-exec.sh CMD [ARG...]" >&2
    exit 2
}
exec "$@"
