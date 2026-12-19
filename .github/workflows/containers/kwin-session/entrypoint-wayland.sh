#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs "$@" on a private session bus with a headless kwin_wayland (--virtual, two outputs)
# and the shipped Tessera KWin script loaded from a private XDG_DATA_HOME. Nothing here
# touches a host display, bus or ~/.local/share: the container has its own HOME and no network.
set -eu

[ "$#" -gt 0 ] || {
    echo "usage: entrypoint-wayland.sh CMD [ARG...]" >&2
    exit 2
}

# TESSERA_SESSION_USER_SYSTEMD=1 starts as root: prepare what a user
# manager needs, then run this script again as uid 1000.
if [ "${TESSERA_SESSION_USER_SYSTEMD:-}" = 1 ] && [ "$(id -u)" = 0 ]; then
    mkdir -p /run/systemd/system # the boot marker: systemd refuses a user instance without it
    mkdir /sys/fs/cgroup/u && chown -R 1000:1000 /sys/fs/cgroup/u
    echo $$ >/sys/fs/cgroup/u/cgroup.procs
    exec setpriv --reuid 1000 --regid 1000 --clear-groups env "HOME=$(getent passwd 1000 | cut -d: -f6)" sh "$0" "$@"
fi

export XDG_RUNTIME_DIR="$HOME/xdg-runtime"
export XDG_DATA_HOME="$HOME/xdg-data"
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=KDE
export LIBGL_ALWAYS_SOFTWARE=1
export WAYLAND_DISPLAY=wayland-tessera
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"

# The artifact under test, rendered by the shipped build (src/package.rs) into the place KWin
# looks for user scripts. The binary is the host-built one on PATH ($CARGO_TARGET_DIR/debug).
dst="$XDG_DATA_HOME/kwin/scripts/tessera-kwin-wayland"
tessera-kwin-package "$dst"

# What a package installs for the application, so KWin resolves the window's app id to the
# Tessera entry and its mark (the repo is mounted at the host path, so these files are readable).
repo="$(dirname "$0")/../../../.."
mkdir -p "$XDG_DATA_HOME/applications" "$XDG_DATA_HOME/icons/hicolor/scalable/apps"
cp "$repo/crates/tessera-app/data/app.tesseratiling.Tessera.desktop" "$XDG_DATA_HOME/applications/"
cp "$repo"/crates/tessera-ui/assets/icons/*.svg "$XDG_DATA_HOME/icons/hicolor/scalable/apps/"

# Enabled the way the README documents (kwinrc), in a private config home.
export XDG_CONFIG_HOME="$HOME/xdg-config"
mkdir -p "$XDG_CONFIG_HOME"
printf '[Plugins]\ntessera-kwin-waylandEnabled=true\n' >"$XDG_CONFIG_HOME/kwinrc"
export QT_QPA_PLATFORMTHEME="${QT_QPA_PLATFORMTHEME:-kde}"
if [ ! -f "$XDG_CONFIG_HOME/kdeglobals" ]; then
    color_scheme=BreezeLight
    case "${TESSERA_PREVIEW_APPEARANCE:-}" in dark | escuro) color_scheme=BreezeDark ;; esac
    printf '[General]\nColorScheme=%s\nfont=Noto Sans,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\n[KDE]\nwidgetStyle=Breeze\nLookAndFeelPackage=org.kde.breeze.desktop\n[Icons]\nTheme=breeze\n' "$color_scheme" >"$XDG_CONFIG_HOME/kdeglobals"
fi

# shellcheck disable=SC2016 # the inner sh expands its own variables
exec dbus-run-session -- sh -c '
  kwin_wayland --virtual --xwayland --no-lockscreen --socket "$WAYLAND_DISPLAY" --width 1920 --height 1080 \
    --output-count 2 >"$XDG_RUNTIME_DIR/kwin.log" 2>&1 &
  ping() { gdbus call --session --dest org.kde.KWin --object-path /KWin --method org.freedesktop.DBus.Peer.Ping >/dev/null 2>&1; }
  for _ in $(seq 1 150); do ping && break; sleep 0.2; done
  ping || {
    echo "kwin_wayland did not come up; see $XDG_RUNTIME_DIR/kwin.log" >&2
    exit 1
  }
  gdbus call --session --dest org.kde.KWin --object-path /Scripting --method org.kde.kwin.Scripting.isScriptLoaded tessera-kwin-wayland | grep -q true || {
    echo "the shipped KWin script did not load from $XDG_DATA_HOME; see $XDG_RUNTIME_DIR/kwin.log" >&2
    exit 1
  }
  # KWin starts Xwayland lazily and names its display itself: hand the socket to X11 clients.
  for _ in $(seq 1 50); do
    x=$(ls /tmp/.X11-unix 2>/dev/null | sed -n "s/^X/:/p" | head -n 1)
    [ -n "$x" ] && break
    sleep 0.2
  done
  [ -z "$x" ] || export DISPLAY="$x"
  if [ "${TESSERA_SESSION_USER_SYSTEMD:-}" = 1 ]; then
    /usr/lib/systemd/systemd --user --log-target=console >"$XDG_RUNTIME_DIR/systemd.log" 2>&1 &
    for _ in $(seq 1 50); do systemctl --user show-environment >/dev/null 2>&1 && break; sleep 0.2; done
    systemctl --user import-environment DISPLAY WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR \
      XDG_DATA_HOME XDG_CONFIG_HOME XDG_CURRENT_DESKTOP XDG_SESSION_TYPE || {
      cat "$XDG_RUNTIME_DIR/systemd.log" >&2
      echo "systemd --user did not come up" >&2
      exit 1
    }
  fi
  exec "$@"
' sh "$@"
