#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Ad-hoc bundling stays warning-only: with neither identity variable set,
# bundle-app.sh prints the grant-loss warning and still produces a bundle.
# Usage: check-adhoc-bundle.sh <bin-dir>
#   <bin-dir> holds `tessera` and `tessera-layout-worker`. macOS only.
set -euo pipefail

bin_dir=${1:?usage: check-adhoc-bundle.sh <bin-dir>}
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
out_dir=$(mktemp -d)
trap 'rm -rf "$out_dir"' EXIT

log="$out_dir/bundle.log"
env -u CODESIGN_IDENTITY -u TESSERA_CODESIGN_IDENTITY \
    "$script_dir/bundle-app.sh" 0.0.0-check "$bin_dir" "$out_dir" >"$log" 2>&1
status=$?
grep -q "warning: TESSERA_CODESIGN_IDENTITY is unset" "$log" || {
    echo "missing ad-hoc warning in bundle log" >&2
    exit 1
}
grep -q "^signing=adhoc$" "$log" || {
    echo "bundle did not report signing=adhoc" >&2
    exit 1
}
[ "$status" -eq 0 ] || {
    echo "bundle exited $status, expected 0" >&2
    exit 1
}
[ -d "$out_dir/Tessera.app" ] || {
    echo "no bundle at $out_dir/Tessera.app" >&2
    exit 1
}
echo "adhoc bundle check passed: $out_dir/Tessera.app"
