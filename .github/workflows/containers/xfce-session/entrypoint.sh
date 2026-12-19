#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs "$@" on a private Xorg dummy (two RandR outputs) with xfce4-session as the only
# window manager. Nothing here touches a host display: the container has its own /tmp
# and no network.
# shortcut: fixed display :99 and polled waits, safe only because the container's /tmp
# and network are private; upgrade to -displayfd if two servers must share one container.
set -eu

[ "$#" -gt 0 ] || {
    echo "usage: entrypoint.sh CMD [ARG...]" >&2
    exit 2
}

export DISPLAY=:99
export XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP=XFCE
export GSK_RENDERER=cairo LIBGL_ALWAYS_SOFTWARE=1
export XDG_RUNTIME_DIR=/tmp/xdg-run
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"

mkdir -p /tmp/xorg
cat >/tmp/xorg/dummy.conf <<'EOF'
Section "ServerFlags"
    Option "AutoAddDevices" "false"
    Option "AutoAddGPU" "false"
    Option "DontVTSwitch" "true"
EndSection
Section "Device"
    Identifier "dummy0"
    Driver "dummy"
    VideoRam 256000
EndSection
Section "Screen"
    Identifier "screen0"
    Device "dummy0"
    DefaultDepth 24
    SubSection "Display"
        Depth 24
        Virtual 3840 2160
    EndSubSection
EndSection
EOF

/usr/lib/Xorg "$DISPLAY" -config /tmp/xorg/dummy.conf -configdir /tmp/xorg -noreset \
    -nolisten tcp -novtswitch -sharevts -logfile /tmp/xorg/Xorg.log &

i=0
until xrandr --query >/dev/null 2>&1; do
    i=$((i + 1))
    [ "$i" -le 150 ] || {
        echo "Xorg did not start (see /tmp/xorg/Xorg.log)" >&2
        exit 1
    }
    sleep 0.2
done

xrandr --newmode T1920 148.50 1920 2008 2052 2200 1080 1084 1089 1125 +hsync +vsync
for o in DUMMY0 DUMMY1 DUMMY2; do xrandr --addmode "$o" T1920; done
xrandr --output DUMMY0 --mode T1920 --pos 0x0 --primary \
    --output DUMMY1 --mode T1920 --right-of DUMMY0 --output DUMMY2 --off

# The session theme follows GTK_THEME (Greybird by default, Greybird-dark for a dark one).
case ${GTK_THEME:-Greybird} in *[Dd]ark*) THEME=Greybird-dark ;; *) THEME=Greybird ;; esac
export THEME
# shellcheck disable=SC2016 # the inner sh expands its own "$@" and $i
dbus-run-session -- sh -c '
    xfce4-session &
    i=0
    until xprop -root _NET_SUPPORTING_WM_CHECK | grep -q "window id"; do
        i=$((i + 1))
        [ "$i" -le 150 ] || { echo "no window manager" >&2; exit 1; }
        sleep 0.2
    done
    xfconf-query -c xfwm4 -p /general/theme -n -t string -s "$THEME"
    xfconf-query -c xsettings -p /Net/ThemeName -n -t string -s "$THEME"
    xfconf-query -c xsettings -p /Net/IconThemeName -n -t string -s Adwaita
    xfconf-query -c xsettings -p /Gtk/FontName -n -t string -s "Adwaita Sans 11"
    exec "$@"
' sh "$@"
