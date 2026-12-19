#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Notarize and staple the .dmg".
set -euo pipefail
dmg="dist/tessera-${RELEASE_VERSION}-macos-universal.dmg"
xcrun notarytool submit "${dmg}" \
  --apple-id "${MACOS_NOTARY_APPLE_ID}" \
  --password "${MACOS_NOTARY_PASSWORD}" \
  --team-id "${MACOS_NOTARY_TEAM_ID}" --wait
xcrun stapler staple "${dmg}"
