#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Fail when the base package depends on a UI toolkit".
set -euo pipefail
# Also fails when the base package Recommends or Depends on a desktop-session or window-manager
# package: apt installs Recommends, and xfce4-session pulls light-locker and lightdm on Ubuntu.
session_re='(^|[ ,|(])(xfwm4|xfce4-session|lightdm|gdm3|sddm|kwin[a-z0-9-]*|gnome-shell|mutter)([ ,|(]|$)'
shopt -s nullglob
checked=0
bad=0
for deb in dist/tessera_*.deb; do
  echo "== ${deb} =="
  deps=$(dpkg-deb -f "${deb}" Depends)
  echo "${deps}"
  checked=$((checked + 1))
  if grep -Eiq 'gtk|libadwaita|qt' <<<"${deps}"; then
    echo "base deb ${deb} depends on a UI toolkit" >&2
    bad=1
  fi
  if grep -Eq "${session_re}" <<<"${deps}, $(dpkg-deb -f "${deb}" Recommends)"; then
    echo "base deb ${deb} depends on or recommends a desktop session or window manager" >&2
    bad=1
  fi
done
for rpm in dist/tessera-[0-9]*.rpm; do
  echo "== ${rpm} =="
  reqs=$(rpm -qp --requires "${rpm}")
  echo "${reqs}"
  checked=$((checked + 1))
  if grep -Eiq 'gtk|libadwaita|qt' <<<"${reqs}"; then
    echo "base rpm ${rpm} requires a UI toolkit" >&2
    bad=1
  fi
  if grep -Eq "${session_re}" <<<"${reqs}"$'\n'"$(rpm -qp --recommends "${rpm}")"; then
    echo "base rpm ${rpm} requires or recommends a desktop session or window manager" >&2
    bad=1
  fi
done
echo "checked ${checked} base package(s)"
if [ "${checked}" -eq 0 ]; then
  echo "no base tessera package found in dist/" >&2
  exit 1
fi
exit "${bad}"
