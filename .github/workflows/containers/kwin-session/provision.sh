#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# One-time provisioning of tessera/kwin-session, run inside a throwaway container and
# committed as the image. Arch, so the KWin
# under test and the binaries built on the host link against the same libraries.
# Pinned to the Arch archive snapshot of 2026-11-04, which carries kwin 6.8.2-2 (Plasma 6.8
# is Wayland-only: kwin-x11 has no build after 6.7.5-3, so it is not installed).
set -eu

# `CheckSpace` cannot resolve the cache mount point and the download sandbox
# needs privileges a rootless container lacks.
sed -i 's/^CheckSpace/#CheckSpace/' /etc/pacman.conf
# The base image's pacman.conf refuses every usr/share/locale file, but the Qt provider's
# localised Kirigami and Kirigami Addons controls read their catalogs there. The last matching
# NoExtract pattern wins, so the exceptions go right after the rule that refuses locale files.
sed -i '/^NoExtract.*usr\/share\/locale\/\*/a NoExtract = !usr/share/locale/*/LC_MESSAGES/libkirigami6_qt.qm !usr/share/locale/*/LC_MESSAGES/kirigami-addons6.mo' /etc/pacman.conf
# archive.archlinux.org stalls often enough that pacman's built-in "too slow" abort fails the
# provisioning; a wrapper ahead on PATH (also seen by the shared install script) lifts it.
printf '%s\n' '#!/bin/sh' 'exec /usr/bin/pacman --disable-download-timeout "$@"' >/usr/local/bin/pacman
chmod 755 /usr/local/bin/pacman
# shellcheck disable=SC2016 # $repo and $arch are pacman variables, not shell ones
printf '%s\n' 'Server = https://archive.archlinux.org/repos/2026/11/04/$repo/os/$arch' >/etc/pacman.d/mirrorlist
pacman -Syyuu --noconfirm --disable-sandbox \
    kwin xorg-server xf86-video-dummy xorg-xrandr xorg-xprop xorg-xwininfo \
    dbus mesa ttf-dejavu noto-fonts procps-ng \
    xorg-xwayland python-gobject python-pyqt6 nodejs dunst \
    xdotool imagemagick xterm libnotify at-spi2-core python-atspi git \
    qqc2-desktop-style qqc2-breeze-style breeze breeze-gtk breeze-icons plasma-integration \
    plasma-desktop libei
# Build and test list shared with the CI images; no second sync, so it stays on the snapshot.
TESSERA_PKG_SYNC=0 bash /tmp/install-distro-packages.sh arch
command -v kwin_wayland >/dev/null || {
    echo "kwin_wayland missing from the snapshot" >&2
    exit 1
}
pacman -Scc --noconfirm
useradd --create-home --uid 1000 tessera
install -d -m 1777 /tmp/.X11-unix
