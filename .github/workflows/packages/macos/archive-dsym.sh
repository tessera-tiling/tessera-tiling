#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Archive the debug symbols (dSYM)".
set -euo pipefail
# shellcheck source=/dev/null
. crates/tessera-pro/packaging.env
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  for exe in "$TESSERA_OFFICIAL_BIN" tessera-layout-worker; do
    mkdir -p "dsym/${target}"
    cp -RL "target/${target}/release/${exe}.dSYM" "dsym/${target}/"
  done
done
ditto -c -k --norsrc --noextattr --noqtn dsym "dist/tessera-${RELEASE_VERSION}-macos-universal-dSYM.zip"
