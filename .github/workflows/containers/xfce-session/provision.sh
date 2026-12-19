#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# One-time provisioning of tessera/xfce-session, run inside a throwaway container and
# committed as the image. Arch, so the binaries
# under test built on the host link against the same libraries.
set -eu

# `CheckSpace` cannot resolve the cache mount point and the download sandbox
# needs privileges a rootless container lacks.
sed -i 's/^CheckSpace/#CheckSpace/' /etc/pacman.conf
# Pinned to the Arch archive snapshot of 2026-11-04 (same date as kwin-session), so two
# provisionings give the same `pacman -Q`; bump the date to refresh.
# archive.archlinux.org stalls often enough that pacman's built-in "too slow" abort fails the
# provisioning; a wrapper ahead on PATH lifts it.
printf '%s\n' '#!/bin/sh' 'exec /usr/bin/pacman --disable-download-timeout "$@"' >/usr/local/bin/pacman
chmod 755 /usr/local/bin/pacman
# shellcheck disable=SC2016 # $repo and $arch are pacman variables, not shell ones
printf '%s\n' 'Server = https://archive.archlinux.org/repos/2026/11/04/$repo/os/$arch' >/etc/pacman.d/mirrorlist
pacman -Syyuu --noconfirm --disable-sandbox \
    xfce4-session xfwm4 xfce4-panel xfdesktop xfce4-settings xfconf xfce4-notifyd \
    xorg-server xf86-video-dummy xorg-xrandr xorg-xprop xorg-xwininfo xorg-xauth \
    xdotool imagemagick xterm zenity libnotify \
    at-spi2-core dbus glib2 gtk3 gtk3-demos gtk4 gtk4-demos librsvg adwaita-icon-theme adwaita-fonts gnome-themes-extra hicolor-icon-theme ttf-dejavu mesa \
    procps-ng git python \
    nodejs dunst xfce4-terminal wmctrl picom xorg-server-xvfb xorg-setxkbmap dconf gcc pkgconf \
    meson sassc gdk-pixbuf2
# Greybird, the XFCE default (xfwm4 title bar, GTK 3 light and dark); Arch ships no package for it.
# Pinned to tag v3.23.4 (7e4507d7713b2aaf41f8cfef2a1a9e214a4d8b6f).
git clone -q --depth 1 --branch v3.23.4 https://github.com/shimmerproject/Greybird /tmp/greybird
meson setup /tmp/greybird/build /tmp/greybird --prefix=/usr
meson install -C /tmp/greybird/build
rm -rf /tmp/greybird
pacman -Rns --noconfirm meson sassc
pacman -Scc --noconfirm
useradd --create-home --uid 1000 tessera
install -d -m 1777 /tmp/.X11-unix
