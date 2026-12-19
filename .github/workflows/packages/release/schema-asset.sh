#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Publish the JSON schema as a release asset".
# The JSON schema of tessera.yml is a release asset: the site publishes it at
# https://tesseratiling.app/schema/<version>/config.json (its $id is the /latest alias).
set -euo pipefail
mkdir -p release-assets
cp crates/tessera-config/schema/tessera.schema.json \
  "release-assets/tessera-${RELEASE_VERSION}-config.schema.json"
