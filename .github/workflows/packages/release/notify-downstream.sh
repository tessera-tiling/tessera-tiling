#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Notify downstream distribution repositories".
# Usage: notify-downstream.sh <repository>...
set -euo pipefail
if [ -z "${GH_TOKEN}" ]; then
  echo "TESSERA_DISPATCH_TOKEN is not set; skipping downstream repository dispatch."
  exit 0
fi
for repo in "$@"; do
  echo "Dispatching tessera-release to tessera-tiling/${repo} (${RELEASE_VERSION})"
  gh api -X POST "repos/tessera-tiling/${repo}/dispatches" \
    -f event_type=tessera-release \
    -f "client_payload[version]=${RELEASE_VERSION}"
done
