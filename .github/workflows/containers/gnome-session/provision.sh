#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# One-time provisioning of tessera/gnome-session, run inside a throwaway container and
# committed as the image. Arch, to match the GNOME
# Shell release the S1 spike targets; xorg-xwayland and xprop give clients an X11 view.
# pipewire + wireplumber + gst-plugin-pipewire (pipewiresrc) + gst-plugins-good (pngenc) let the
# compositor's own org.gnome.Mutter.ScreenCast frames be saved as PNG: the headless shell has no
# GPU, so org.gnome.Shell.Screenshot has no framebuffer to read back.
# evolution-data-server provides libecal-2.0.so.3, which /usr/lib/gnome-shell-calendar-server (D-Bus
# activated by gnome-shell) links; without it each session logs "error while loading shared libraries".
# /etc/localtime -> UTC: the bare image has no timezone, and the calendar server then logs
# libecal-CRITICAL e_cal_client_set_default_timezone: assertion 'zone != NULL' failed.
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
    gnome-shell mutter xorg-xwayland xorg-xprop xorg-xwininfo \
    dbus glib2 dconf gsettings-desktop-schemas \
    python python-dbusmock procps-ng mesa ttf-dejavu adwaita-icon-theme adwaita-fonts gnome-themes-extra libadwaita hicolor-icon-theme \
    pipewire wireplumber gstreamer gst-plugins-base gst-plugins-good gst-plugin-pipewire \
    nodejs dunst xdotool imagemagick xterm libnotify at-spi2-core git evolution-data-server
pacman -Scc --noconfirm
ln -sf /usr/share/zoneinfo/UTC /etc/localtime
useradd --create-home --uid 1000 tessera
# dbus-run-session refuses to start without a machine-id; generate it while still root.
dbus-uuidgen --ensure=/etc/machine-id
install -d -m 1777 /tmp/.X11-unix
