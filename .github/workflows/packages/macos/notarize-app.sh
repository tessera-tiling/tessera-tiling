#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Notarize and staple the app".
set -euo pipefail
ditto -c -k --keepParent target/macos/Tessera.app "${RUNNER_TEMP}/notarize.zip"
bash "$(dirname "${BASH_SOURCE[0]}")/notarize.sh" target/macos/Tessera.app "${RUNNER_TEMP}/notarize.zip"
echo "NOTARIZED=true" >> "${GITHUB_ENV}"
