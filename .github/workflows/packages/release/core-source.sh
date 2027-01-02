#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Export the committed GPL recipes before applying the official licence overrides.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../../.."
version=$(python3 "$here/../release_version.py" --print-version "${RELEASE_VERSION:?}")
name=tessera-$version-core-source
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo fetch --locked
bash .github/scripts/core-only.sh "$work/$name" --metadata-only
python3 "$here/../release_version.py" "$version" --root "$work/$name"
(cd "$work/$name" && MISE_TRUSTED_CONFIG_PATHS="${MISE_TRUSTED_CONFIG_PATHS:+$MISE_TRUSTED_CONFIG_PATHS:}$PWD" cargo metadata --format-version 1 --locked --offline >/dev/null)
mkdir -p release-assets
tar -C "$work" -czf "release-assets/$name.tar.gz" "$name"
python3 "$here/test-one-tree.py" "release-assets/$name.tar.gz"
