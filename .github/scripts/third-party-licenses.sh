#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Regenerate THIRD_PARTY_LICENSES.txt from the locked dependency graph with the pinned
# cargo-about, or with --check verify the committed file is current.
# Usage: .github/scripts/third-party-licenses.sh [--check] [<workspace-dir>]
#   <workspace-dir> (default: this repository) is another Cargo workspace, e.g. `pro` in the
#   official build tree: its <workspace-dir>/THIRD_PARTY_LICENSES.txt is written (or checked)
#   with this repository's about.toml and about.hbs.
set -euo pipefail

pinned=0.9.3
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
check=
[ "${1:-}" = --check ] && check=1 && shift
workspace=$(cd "${1:-$root}" && pwd)
cd "$workspace"

have=$(cargo about --version 2>/dev/null | awk '{print $2}' || true)
[ "$have" = "$pinned" ] || {
    echo "cargo-about $pinned is required (found '${have:-none}'): cargo install --locked --version $pinned --features cli cargo-about" >&2
    exit 1
}

out=$(mktemp)
trap 'rm -f "$out"' EXIT
cargo about generate --locked --all-features --fail --config "$root/about.toml" "$root/about.hbs" >"$out"

if [ -n "$check" ]; then
    cmp -s "$out" THIRD_PARTY_LICENSES.txt || {
        echo "$workspace/THIRD_PARTY_LICENSES.txt is stale: run .github/scripts/third-party-licenses.sh ${1:-}" >&2
        exit 1
    }
else
    cp "$out" THIRD_PARTY_LICENSES.txt
fi
