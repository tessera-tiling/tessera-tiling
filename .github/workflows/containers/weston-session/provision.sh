#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# One-time provisioning of tessera/weston-session, run inside a throwaway container and
# committed as the image. Arch, so the host's
# cargo toolchain, mounted into the container, links against the same libraries.
set -eu

# `CheckSpace` cannot resolve the cache mount point and the download sandbox
# needs privileges a rootless container lacks.
sed -i 's/^CheckSpace/#CheckSpace/' /etc/pacman.conf
# Pinned to the Arch archive snapshot of 2026-11-04 (bump together with kwin/xfce/gnome-session).
# archive.archlinux.org stalls often; a wrapper ahead on PATH lifts pacman's "too slow" abort.
printf '%s\n' '#!/bin/sh' 'exec /usr/bin/pacman --disable-download-timeout "$@"' >/usr/local/bin/pacman
chmod 755 /usr/local/bin/pacman
# shellcheck disable=SC2016 # $repo and $arch are pacman variables, not shell ones
printf '%s\n' 'Server = https://archive.archlinux.org/repos/2026/11/04/$repo/os/$arch' >/etc/pacman.d/mirrorlist
# The last line is the Qt list of install-distro-packages (arch): `cargo test --workspace` builds
# tessera-ui-qt, whose cxx-qt dependency panics at build time without a Qt 6 installation.
pacman -Syyuu --noconfirm --disable-sandbox \
    weston gcc pkgconf gtk4 libadwaita adwaita-icon-theme hicolor-icon-theme ttf-dejavu mesa librsvg \
    wayland-utils dbus glib2 dconf at-spi2-core procps-ng git python nodejs dunst libnotify \
    qt6-base qt6-declarative qt6-svg ki18n kirigami kirigami-addons kdeclarative layer-shell-qt cmake
pacman -Scc --noconfirm
useradd --create-home --uid 1000 tessera
