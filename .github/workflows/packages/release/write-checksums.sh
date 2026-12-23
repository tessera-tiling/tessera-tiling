#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Write the release checksum manifest".
set -euo pipefail
shopt -s globstar nullglob
packages=(artifacts/**/*.deb artifacts/**/*.rpm artifacts/**/tessera-*-linux-*.tar.gz artifacts/**/tessera-*-linux-*.AppImage artifacts/**/tessera-*-linux-*.flatpak artifacts/**/*macos*.dmg artifacts/**/*macos*.zip artifacts/**/*windows*.zip artifacts/**/*windows*.msi release-assets/tessera-*-config.schema.json release-assets/tessera-*-core-source.tar.gz)
if [ "${#packages[@]}" -eq 0 ]; then
  echo "no package artifacts found to attach" >&2
  exit 1
fi
# GitHub serves a `~` in an asset name as `.`, so rename before hashing: the manifest line must match the
# served name and `sha256sum -c SHA256SUMS` passes by name (release 1.0.0-alpha.1 broke this for deb and rpm).
for i in "${!packages[@]}"; do
  base="$(basename "${packages[i]}")"
  if [ "${base}" != "${base//\~/.}" ]; then
    mv "${packages[i]}" "$(dirname "${packages[i]}")/${base//\~/.}"
    packages[i]="$(dirname "${packages[i]}")/${base//\~/.}"
  fi
done
# Hash by basename so `sha256sum -c SHA256SUMS` works next to the downloads.
for package in "${packages[@]}"; do
  (cd "$(dirname "${package}")" && sha256sum "$(basename "${package}")")
done > "${RUNNER_TEMP}/SHA256SUMS"
cat "${RUNNER_TEMP}/SHA256SUMS"
