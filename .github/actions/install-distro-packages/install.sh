#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Single source of truth for the build and test packages per distribution.
# Run by the `install-distro-packages` composite action (ubuntu runners) and by
# the CI container images (.github/workflows/containers/base-*/Containerfile).
set -euo pipefail

distro="${1:?usage: install.sh debian|ubuntu|fedora|arch}"
# TESSERA_PKG_SYNC=0: only where the caller already ran `pacman -Syyuu` (or `apt-get update`)
# against a dated, pinned mirror in the same build step. Installing with `-S` against a stale
# database is a partial upgrade. Callers: .github/workflows/containers/kwin-session/provision.sh, .github/workflows/containers/provision-ci-image.sh (arch).
sync="${TESSERA_PKG_SYNC:-1}"

case "$distro" in
debian | ubuntu)
    sudo_cmd=""
    if [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null 2>&1; then
        sudo_cmd="sudo"
    fi
    # tessera-ui-qt builds against Qt 6 (cxx-qt: qmake6, Quick Controls); the KDE QML modules the
    # Qt tests load at run time exist only from Debian 13: Ubuntu 24.04 has no Qt 6 Kirigami, so
    # there those tests print UNRUN (never a pass) and the crate still builds. KI18n headers
    # (libkf6i18n-dev, 6.8+ for KLocalizedQmlContext) are needed to build the provider at all.
    # Debian also takes the Qt catalogs and the locale en_US.UTF-8: without them the translator
    # tests of tessera-ui-qt print UNRUN and end the program with an error.
    qt_pkgs="qt6-base-dev qt6-declarative-dev qt6-svg-dev cmake"
    if [ "$distro" = debian ]; then
        qt_pkgs="$qt_pkgs libkf6i18n-dev qt6-svg-plugins qml6-module-org-kde-kirigami qml6-module-org-kde-kirigamiaddons-formcard qml6-module-org-kde-layershell qml6-module-org-kde-kquickcontrols qt6-translations-l10n locales"
    fi
    [ "$sync" = 0 ] || $sudo_cmd apt-get update
    # flatpak-builder: .github/workflows/packages/linux/package-portable.sh and the manifest parse test in portable_packaging.rs.
    # shellcheck disable=SC2086 # qt_pkgs is a word list on purpose
    DEBIAN_FRONTEND=noninteractive $sudo_cmd apt-get install -y --no-install-recommends \
        ca-certificates curl git build-essential pkg-config libdbus-1-dev \
        libgtk-4-dev libxkbcommon-dev xvfb xauth x11-utils debhelper dpkg-dev \
        xfwm4 xfce4-panel dbus-daemon python3 nodejs jq xdotool wmctrl imagemagick \
        at-spi2-core picom libgtk-4-bin fonts-noto-cjk flatpak-builder \
        x11-xserver-utils xfconf librsvg2-common openssh-client $qt_pkgs
    [ "$distro" != debian ] || $sudo_cmd localedef -i en_US -f UTF-8 en_US.UTF-8
    ;;
fedora)
    dnf install -y --setopt=install_weak_deps=False \
        git curl gcc gcc-c++ make pkgconf-pkg-config dbus-devel gtk4-devel \
        libxkbcommon-devel xorg-x11-server-Xvfb xorg-x11-xauth xprop rpm-build desktop-file-utils \
        libappstream-glib systemd-rpm-macros libglvnd-gles xfwm4 xfce4-panel dbus-daemon python3 nodejs jq xdotool wmctrl ImageMagick procps-ng \
        at-spi2-core picom google-noto-sans-cjk-fonts \
        qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg-devel cmake \
        kf6-ki18n-devel kf6-kirigami kf6-kirigami-addons kf6-kdeclarative layer-shell-qt openssh-clients
    ;;
arch)
    arch_sync="pacman -Syu --noconfirm --needed"
    [ "$sync" = 0 ] && arch_sync="pacman -S --noconfirm --needed"
    $arch_sync \
        git curl base-devel pkgconf gtk4 libxkbcommon \
        xorg-server-xvfb xorg-xauth xorg-xprop xfwm4 xfce4-panel dbus python nodejs jq xdotool wmctrl imagemagick \
        at-spi2-core picom noto-fonts-cjk \
        qt6-base qt6-declarative qt6-svg ki18n kirigami kirigami-addons kdeclarative layer-shell-qt cmake openssh
    ;;
*)
    echo "Unknown distro: $distro" >&2
    exit 1
    ;;
esac
