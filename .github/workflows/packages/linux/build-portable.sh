#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Build the portable tarball, AppImage and Flatpak".
set -euo pipefail
.github/workflows/packages/linux/package-portable.sh dist-portable
# The base binary the tarball ships reports the version that is being released.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
stem="tessera-${RELEASE_VERSION}-linux-$(uname -m)"
tar -C "$work" -xzf "dist-portable/$stem.tar.gz"
reported=$("$work/$stem/usr/bin/tessera" --version | awk '{print $NF}')
test "$reported" = "${RELEASE_VERSION}" || {
  echo "$stem.tar.gz reports $reported, expected ${RELEASE_VERSION}" >&2
  exit 1
}
ls -la dist-portable/
