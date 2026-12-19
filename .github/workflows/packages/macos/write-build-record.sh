#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Write the build record".
set -euo pipefail
bash .github/workflows/packages/write-build-info.sh macos-universal \
  "signing=$([ -n "${CODESIGN_IDENTITY:-}" ] && echo developer-id || echo adhoc)" \
  "notarized=${NOTARIZED:-false}"
