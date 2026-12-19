#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Read the base images".
set -euo pipefail
images='{}'
for dir in .github/workflows/containers/base-*; do
  images=$(jq -c --arg k "${dir##*/base-}" --arg v "$(sed -n 's/^FROM //p' "$dir/Containerfile")" '.[$k] = $v' <<<"$images")
done
echo "images=$images" >> "$GITHUB_OUTPUT"
