#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Provisions a CI distribution image: the build packages plus, for LIBADWAITA=present, the
# libadwaita runtime the adwaita provider dlopen()s. The Containerfiles run it, and so does
# the release build matrix, on the stock base image.
# Usage: provision-ci-image.sh <debian|fedora|arch> <present|absent|installation>
# `installation`: no build packages, only what packages/linux/test-install.sh runs, from the same
# dated package sources.
set -euo pipefail
distro=$1 libadwaita=$2
root=$(cd "$(dirname "$0")/../../.." && pwd)
# Debian: apt reads the snapshot.debian.org state of the stock image's own timestamp (the
# comment in its debian.sources), so two provisionings give the same package set; bump the
# timestamp together with the base digest. Fedora has no dated archive: only the base digest pins it.
# Arch reads the archive.archlinux.org snapshot of the same date as the session images (bump
# together with them), and install.sh then skips its own database sync (TESSERA_PKG_SYNC=0).
if [ "$distro" = debian ]; then
    snapshot=20261104T212339Z
    sed -i \
        -e "s|http://deb.debian.org/debian-security|http://snapshot.debian.org/archive/debian-security/$snapshot|" \
        -e "s|http://deb.debian.org/debian\$|http://snapshot.debian.org/archive/debian/$snapshot|" \
        /etc/apt/sources.list.d/debian.sources
    printf 'Acquire::Check-Valid-Until "false";\n' >/etc/apt/apt.conf.d/99snapshot
elif [ "$distro" = arch ]; then
    # archive.archlinux.org stalls often enough that pacman's "too slow" abort fails the build
    printf '%s\n' '#!/bin/sh' 'exec /usr/bin/pacman --disable-download-timeout "$@"' >/usr/local/bin/pacman
    chmod 755 /usr/local/bin/pacman
    # shellcheck disable=SC2016 # $repo and $arch are pacman variables, not shell ones
    printf '%s\n' 'Server = https://archive.archlinux.org/repos/2026/11/04/$repo/os/$arch' >/etc/pacman.d/mirrorlist
    pacman -Syyuu --noconfirm
    export TESSERA_PKG_SYNC=0
fi
if [ "$libadwaita" = installation ]; then
    case "$distro" in
    debian)
        apt-get update
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends binutils dbus-daemon jq xauth xvfb
        ;;
    fedora) dnf install -y --setopt=install_weak_deps=False binutils dbus-daemon findutils jq xorg-x11-server-Xvfb xorg-x11-xauth ;;
    arch) pacman -S --noconfirm --needed binutils dbus jq xorg-server-xvfb xorg-xauth ;;
    esac
    exit 0
fi
bash "$root/.github/actions/install-distro-packages/install.sh" "$distro"
case "$distro" in
debian)
    if [ "$libadwaita" = present ]; then
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends libadwaita-1-0
    fi
    rm -rf /var/lib/apt/lists/*
    ;;
fedora)
    if [ "$libadwaita" = present ]; then
        dnf install -y --setopt=install_weak_deps=False libadwaita
    fi
    dnf clean all
    ;;
arch)
    if [ "$libadwaita" = present ]; then
        pacman -S --noconfirm --needed libadwaita
    fi
    pacman -Scc --noconfirm
    ;;
esac
