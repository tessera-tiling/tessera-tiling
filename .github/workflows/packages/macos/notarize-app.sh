#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Notarize and staple the app".
set -euo pipefail
ditto -c -k --keepParent target/macos/Tessera.app "${RUNNER_TEMP}/notarize.zip"
xcrun notarytool submit "${RUNNER_TEMP}/notarize.zip" \
  --apple-id "${MACOS_NOTARY_APPLE_ID}" \
  --password "${MACOS_NOTARY_PASSWORD}" \
  --team-id "${MACOS_NOTARY_TEAM_ID}" --wait
xcrun stapler staple target/macos/Tessera.app
echo "NOTARIZED=true" >> "${GITHUB_ENV}"
