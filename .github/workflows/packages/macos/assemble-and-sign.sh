#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Assemble and sign Tessera.app".
set -euo pipefail
.github/workflows/packages/macos/package.sh --bundle-only target/macos
test "$(target/universal/tessera --version | awk '{print $NF}')" = "${RELEASE_VERSION}"
