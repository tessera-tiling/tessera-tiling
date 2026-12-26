#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Import the Developer ID certificate".
set -euo pipefail
keychain="${RUNNER_TEMP}/release.keychain-db"
keychain_password="$(openssl rand -base64 24)"
echo "${MACOS_CERTIFICATE}" | base64 --decode > "${RUNNER_TEMP}/certificate.p12"
security create-keychain -p "${keychain_password}" "${keychain}"
# Open for six hours: the .dmg is signed after the wait for the notarization of the app.
security set-keychain-settings -lut 21600 "${keychain}"
security unlock-keychain -p "${keychain_password}" "${keychain}"
security import "${RUNNER_TEMP}/certificate.p12" -k "${keychain}" \
  -P "${MACOS_CERTIFICATE_PASSWORD}" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k "${keychain_password}" "${keychain}"
security list-keychains -d user -s "${keychain}" login.keychain
rm -f "${RUNNER_TEMP}/certificate.p12"
echo "CODESIGN_IDENTITY=${MACOS_SIGNING_IDENTITY}" >> "${GITHUB_ENV}"
