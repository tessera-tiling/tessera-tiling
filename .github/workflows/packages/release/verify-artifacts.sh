#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Verify every artifact carries the release version".
set -euo pipefail
shopt -s globstar nullglob
found=0
for info in artifacts/**/BUILD-INFO.txt; do
  found=$((found + 1))
  grep -qx "version=${RELEASE_VERSION}" "${info}" || {
    echo "artifact ${info} does not report ${RELEASE_VERSION}" >&2
    exit 1
  }
  echo "ok ${info}"
done
if [ "${found}" -eq 0 ]; then
  echo "no build artifact found for ${RELEASE_VERSION}" >&2
  exit 1
fi

# Verify native .deb and .rpm packages are present in the downloaded artifacts
deb_packages=(artifacts/**/*.deb)
rpm_packages=(artifacts/**/*.rpm)
if [ "${#deb_packages[@]}" -eq 0 ]; then
  echo "no .deb package found in build artifacts" >&2
  exit 1
fi
if [ "${#rpm_packages[@]}" -eq 0 ]; then
  echo "no .rpm package found in build artifacts" >&2
  exit 1
fi
echo "Verified packages: ${deb_packages[*]} ${rpm_packages[*]}"
# The desktop installers: macOS .dmg/.zip and Windows .zip/.msi.
macos_dmg=(artifacts/**/*macos*.dmg)
macos_zip=(artifacts/**/*macos*.zip)
windows_zip=(artifacts/**/*windows*.zip)
windows_msi=(artifacts/**/*windows*.msi)
if [ "${#macos_dmg[@]}" -eq 0 ] || [ "${#macos_zip[@]}" -eq 0 ] ||
  [ "${#windows_zip[@]}" -eq 0 ] || [ "${#windows_msi[@]}" -eq 0 ]; then
  echo "missing a macOS .dmg/.zip or Windows .zip/.msi in build artifacts" >&2
  exit 1
fi
# Every leg publishes, the arm64 ones too; losing one fails the release. Debian and RPM name a
# prerelease 0.1.0~alpha.1 (the tilde sorts it before 0.1.0); every other file carries the
# semver 0.1.0-alpha.1 as is.
tilde='~' # a variable: bash 3.2 keeps the backslash of an escaped \~ in the replacement
native=${RELEASE_VERSION//-/$tilde}
patterns=(
  "tessera_${native}-*_amd64.deb" "tessera_${native}-*_arm64.deb"
  "tessera-${native}-*.x86_64.rpm" "tessera-${native}-*.aarch64.rpm"
  "tessera-${RELEASE_VERSION}-macos-universal.dmg" "tessera-${RELEASE_VERSION}-macos-universal.zip"
  "tessera-${RELEASE_VERSION}-windows-x86_64.zip" "tessera-${RELEASE_VERSION}-windows-x86_64.msi"
  "tessera-${RELEASE_VERSION}-windows-aarch64.zip" "tessera-${RELEASE_VERSION}-windows-aarch64.msi"
)
for pattern in "${patterns[@]}"; do
  # The pattern is globbed on purpose: the version holds no glob character.
  # shellcheck disable=SC2206
  matches=(artifacts/**/${pattern})
  if [ "${#matches[@]}" -eq 0 ]; then
    echo "no ${pattern} in build artifacts" >&2
    exit 1
  fi
done
# The portable artifacts, one of each format per architecture.
for arch in x86_64 aarch64; do
  for ext in tar.gz AppImage flatpak; do
    matches=(artifacts/**/tessera-"${RELEASE_VERSION}"-linux-"${arch}"."${ext}")
    if [ "${#matches[@]}" -eq 0 ]; then
      echo "no tessera-${RELEASE_VERSION}-linux-${arch}.${ext} in build artifacts" >&2
      exit 1
    fi
  done
done

# The app archive by its exact name: the archive of the debug symbols lies beside it and holds no notices.
for archive in artifacts/**/tessera-"$RELEASE_VERSION"-macos-universal.zip "${windows_zip[@]}" artifacts/**/tessera-"$RELEASE_VERSION"-linux-*.tar.gz; do
  bash "$(dirname "$0")/check-notices.sh" "$archive"
  bash "$(dirname "$0")/check-test-doubles.sh" "$archive"
done
