#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Sign the checksum manifest with the release key".
set -euo pipefail
if [ -z "${GPG_PRIVATE_KEY}" ]; then
  echo "GPG_PRIVATE_KEY is not set; SHA256SUMS.asc is not produced for this release." >&2
  echo "signed=false" >> "${GITHUB_OUTPUT}"
  exit 0
fi
export GNUPGHOME="${RUNNER_TEMP}/gnupg"
install -d -m 700 "${GNUPGHOME}"
printf '%s' "${GPG_PRIVATE_KEY}" | gpg --batch --import
gpg --batch --yes --pinentry-mode loopback --passphrase "${GPG_PASSPHRASE}" \
  --armor --detach-sign --output "${RUNNER_TEMP}/SHA256SUMS.asc" "${RUNNER_TEMP}/SHA256SUMS"
gpg --batch --verify "${RUNNER_TEMP}/SHA256SUMS.asc" "${RUNNER_TEMP}/SHA256SUMS"
rm -rf "${GNUPGHOME}"
echo "signed=true" >> "${GITHUB_OUTPUT}"
