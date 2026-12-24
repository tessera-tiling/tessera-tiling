#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs the built Linux packages alone, with GTK, with Qt and with both, and checks what the
# installed program reports. It builds nothing and changes the packages of the system it runs on.
# Usage: test-install.sh <debian|fedora|arch> <folder with the packages>
set -euo pipefail

DISTRO=${1:?usage: test-install.sh <debian|fedora|arch> <folder>}
folder=$(cd "${2:?usage: test-install.sh <debian|fedora|arch> <folder>}" && pwd)
assert="$(cd "$(dirname "$0")/.." && pwd)/assert-native-install.sh"
BASE_PACKAGE=tessera
if [ "$DISTRO" = arch ]; then BASE_PACKAGE=tessera-tiling; fi
GTK_PACKAGE=$BASE_PACKAGE-ui-gtk
QT_PACKAGE=$BASE_PACKAGE-ui-qt

package_file() {
  local -a matches
  mapfile -t matches < <(find "$folder" -type f -name "$1" -print)
  if [ "${#matches[@]}" -ne 1 ]; then
    echo "expected one package matching $1; found ${#matches[@]}" >&2
    printf '%s\n' "${matches[@]}" >&2
    return 1
  fi
  printf '%s\n' "${matches[0]}"
}

case "$DISTRO" in
  debian)
    base_file=$(package_file 'tessera_[0-9]*.deb')
    gtk_file=$(package_file 'tessera-ui-gtk_*.deb')
    qt_file=$(package_file 'tessera-ui-qt_*.deb')
    ;;
  fedora)
    base_file=$(package_file 'tessera-[0-9]*.rpm')
    gtk_file=$(package_file 'tessera-ui-gtk-[0-9]*.rpm')
    qt_file=$(package_file 'tessera-ui-qt-[0-9]*.rpm')
    ;;
  arch)
    base_file=$(package_file 'tessera-tiling-[0-9]*.pkg.tar.*')
    gtk_file=$(package_file 'tessera-tiling-ui-gtk-[0-9]*.pkg.tar.*')
    qt_file=$(package_file 'tessera-tiling-ui-qt-[0-9]*.pkg.tar.*')
    ;;
esac

is_installed() {
  case "$DISTRO" in
    debian) dpkg-query -W -f='${db:Status-Status}' "$1" 2>/dev/null | grep -Fx installed >/dev/null ;;
    fedora) rpm -q --quiet "$1" ;;
    arch) pacman -Q "$1" >/dev/null 2>&1 ;;
  esac
}

assert_installed() {
  local package expected
  local -a expected_packages=("$@")
  for package in "$BASE_PACKAGE" "$GTK_PACKAGE" "$QT_PACKAGE"; do
    expected=false
    for candidate in "${expected_packages[@]}"; do
      if [ "$candidate" = "$package" ]; then expected=true; break; fi
    done
    if [ "$expected" = true ]; then
      is_installed "$package" || { echo "expected installed package: $package" >&2; return 1; }
    elif is_installed "$package"; then
      echo "unexpected installed package: $package" >&2
      return 1
    fi
  done
}

remove_installed() {
  local package
  local -a installed=()
  for package in "$GTK_PACKAGE" "$QT_PACKAGE" "$BASE_PACKAGE"; do
    if is_installed "$package"; then installed+=("$package"); fi
  done
  [ "${#installed[@]}" -gt 0 ] || return 0
  case "$DISTRO" in
    debian) DEBIAN_FRONTEND=noninteractive apt-get remove -y "${installed[@]}" ;;
    fedora) rpm -e "${installed[@]}" ;;
    arch) pacman -R --noconfirm "${installed[@]}" ;;
  esac
}

install_packages() {
  case "$DISTRO" in
    debian) DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$@" ;;
    fedora) dnf install -y --setopt=install_weak_deps=False "$@" ;;
    arch) pacman -U --noconfirm --needed "$@" ;;
  esac
}

check_report() {
  local selected=$1 expected_plugins=$2 report
  report=$(mktemp)
  if [ "$selected" = none ]; then
    xvfb-run -a dbus-run-session -- env -u TESSERA_UI tessera --debug-info --json >"$report"
    jq -e '(.ui.provider == null) and (.ui.error | type == "string" and length > 0) and ([.ui_plugins[]?.providers[]?] | length == 0)' "$report" >/dev/null
  else
    xvfb-run -a dbus-run-session -- env TESSERA_UI="$selected" tessera --debug-info --json >"$report"
    jq -e --arg selected "$selected" --argjson expected "$expected_plugins" '.ui.provider == $selected and ([.ui_plugins[]?.providers[]?] | sort) == $expected' "$report" >/dev/null
  fi
  cat "$report"
  rm -f "$report"
}

combinations="none gtk qt both"
# tessera-ui-qt.deb floors (Qt 6.8, KF6/Kirigami 6.13) match the Debian trixie snapshot.
if [ "$DISTRO" = debian ]; then combinations="none gtk"; fi
for combination in $combinations; do
  remove_installed
  case "$combination" in
    none)
      install_packages "$base_file"
      assert_installed "$BASE_PACKAGE"
      check_report none '[]'
      ;;
    gtk)
      install_packages "$base_file" "$gtk_file"
      assert_installed "$BASE_PACKAGE" "$GTK_PACKAGE"
      check_report gtk '["adwaita","gtk"]'
      ;;
    qt)
      install_packages "$base_file" "$qt_file"
      assert_installed "$BASE_PACKAGE" "$QT_PACKAGE"
      check_report qt '["qt"]'
      ;;
    both)
      install_packages "$base_file" "$gtk_file" "$qt_file"
      assert_installed "$BASE_PACKAGE" "$GTK_PACKAGE" "$QT_PACKAGE"
      check_report gtk '["adwaita","gtk","qt"]'
      ;;
  esac
  bash "$assert"
done

case "$DISTRO" in
  debian)
    dpkg-deb -f "$gtk_file" Provides | grep -F "tessera-ui" >/dev/null
    dpkg-deb -f "$qt_file" Provides | grep -F "tessera-ui" >/dev/null
    dpkg-deb -f "$base_file" Recommends | grep -F "tessera-ui-gtk" >/dev/null
    dpkg-deb -f "$base_file" Recommends | grep -F "tessera-ui-qt" >/dev/null
    ;;
  fedora)
    rpm -q --provides "$GTK_PACKAGE" | grep -Fx "tessera-ui = $(rpm -q --qf '%{VERSION}-%{RELEASE}' "$GTK_PACKAGE")" >/dev/null
    rpm -q --provides "$QT_PACKAGE" | grep -Fx "tessera-ui = $(rpm -q --qf '%{VERSION}-%{RELEASE}' "$QT_PACKAGE")" >/dev/null
    ;;
  arch)
    tar -xOf "$gtk_file" .PKGINFO | grep -F "provides = tessera-ui=" >/dev/null
    tar -xOf "$qt_file" .PKGINFO | grep -F "provides = tessera-ui=" >/dev/null
    ;;
esac

remove_installed
install_packages "$base_file" "$gtk_file" "$qt_file"
case "$DISTRO" in
  debian) DEBIAN_FRONTEND=noninteractive apt-get remove -y "$GTK_PACKAGE" ;;
  fedora) rpm -e "$GTK_PACKAGE" ;;
  arch) pacman -R --noconfirm "$GTK_PACKAGE" ;;
esac
assert_installed "$BASE_PACKAGE" "$QT_PACKAGE"
check_report qt '["qt"]'
bash "$assert"

install_packages "$gtk_file"
case "$DISTRO" in
  debian) DEBIAN_FRONTEND=noninteractive apt-get remove -y "$QT_PACKAGE" ;;
  fedora) rpm -e "$QT_PACKAGE" ;;
  arch) pacman -R --noconfirm "$QT_PACKAGE" ;;
esac
assert_installed "$BASE_PACKAGE" "$GTK_PACKAGE"
check_report gtk '["adwaita","gtk"]'
bash "$assert"
