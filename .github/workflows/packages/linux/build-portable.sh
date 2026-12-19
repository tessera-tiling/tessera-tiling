#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Build the portable tarball, AppImage and Flatpak".
set -euo pipefail
.github/workflows/packages/linux/package-portable.sh dist-portable
# The base binary the tarball ships reports the version that is being released.
test "$(target/release/tessera --version | awk '{print $NF}')" = "${RELEASE_VERSION}"
ls -la dist-portable/
