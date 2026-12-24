#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Notarize and staple the .dmg".
set -euo pipefail
dmg="dist/tessera-${RELEASE_VERSION}-macos-universal.dmg"
bash "$(dirname "${BASH_SOURCE[0]}")/notarize.sh" "${dmg}" "${dmg}"
