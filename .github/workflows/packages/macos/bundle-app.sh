#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Assemble the release Tessera.app and sign it.
# Usage: bundle-app.sh <version> <bin-dir> [out-dir]
#   <bin-dir> holds `tessera` and, for official builds, `tessera-layout-worker` (universal or thin).
#   CODESIGN_IDENTITY set -> Developer ID signature (hardened runtime, timestamp);
#   unset                 -> ad-hoc signature, prints "signing=adhoc" last.
#   TESSERA_CODESIGN_IDENTITY (local self-signed or any keychain identity) signs
#   with hardened runtime and no timestamp, so the TCC grant survives rebuilds.
#   TESSERA_BUNDLE_ID gives a non-shipped bundle (the macOS smoke) its own
#   identifier, in Info.plist and in the signature: its own TCC grant and login item.
# Prints the app path, then the signing mode.
set -euo pipefail

version=${1:?usage: bundle-app.sh <version> <bin-dir> [out-dir]}
bin_dir=${2:?usage: bundle-app.sh <version> <bin-dir> [out-dir]}
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
out_dir=${3:-$(cd "$script_dir/../../../.." && pwd)/target/macos}
# shellcheck source=bundle-common.sh
. "$script_dir/bundle-common.sh"
bundle_settings
app="$out_dir/Tessera.app"
macos="$app/Contents/MacOS"
stage="$out_dir/.stage"

cleanup() {
    rm -rf "$stage"
}
trap cleanup EXIT

bundle_id=${TESSERA_BUNDLE_ID:-app.tesseratiling.Tessera}
identity=${CODESIGN_IDENTITY:-}
timestamp=--timestamp
mode=developer-id
if [ -z "$identity" ] && [ -n "${TESSERA_CODESIGN_IDENTITY:-}" ]; then
    # A local certificate: no secure timestamp, so the build works offline.
    identity=$TESSERA_CODESIGN_IDENTITY
    timestamp=--timestamp=none
    mode=local-identity
fi
if [ -n "$identity" ]; then
    # A name can match two keychain entries; hand codesign one SHA-1 instead.
    identity=$(bundle_resolve_identity "$identity")
fi

for exe in "${binaries[@]}"; do
    [ -x "$bin_dir/$exe" ] || {
        echo "missing $bin_dir/$exe" >&2
        exit 1
    }
done
executable=$(bundle_executable)
binaries[0]=$executable

rm -rf "$app"
mkdir -p "$macos" "$app/Contents/Resources"
# The app spawns its layout worker from its own directory, so both live in MacOS.
if [ -n "$identity" ]; then
    cp "$bin_dir/tessera" "$macos/$executable"
    if [ "$edition" = official ]; then cp "$bin_dir/tessera-layout-worker" "$macos/"; fi
else
    # A universal binary carries no signature on its cross-built slice, and a
    # bundle signature does not cover nested code: sign the binaries before
    # they enter the bundle, so every slice is signed.
    rm -rf "$stage"
    mkdir -p "$stage"
    cp "$bin_dir/tessera" "$stage/$executable"
    if [ "$edition" = official ]; then cp "$bin_dir/tessera-layout-worker" "$stage/"; fi
    for exe in "${binaries[@]}"; do
        codesign --force --sign - "$stage/$exe"
        bundle_verify "$stage/$exe"
    done
    cp "$stage/"* "$macos/"
fi

bundle_install_metadata "$app" "$version"
if [ "$bundle_id" != app.tesseratiling.Tessera ]; then
    plutil -replace CFBundleIdentifier -string "$bundle_id" "$app/Contents/Info.plist"
fi

if [ -n "$identity" ]; then
    # Sign nested code first; --deep is deprecated for signing. binaries[0] is the main program:
    # inside the bundle its signature covers the whole bundle, so it comes last.
    for exe in "${binaries[@]:1}" "$executable"; do
        codesign --force --options runtime $timestamp --sign "$identity" "$macos/$exe"
        bundle_verify "$macos/$exe"
    done
    codesign --force --options runtime $timestamp --identifier "$bundle_id" \
        --sign "$identity" "$app"
else
    bundle_warn_adhoc
    codesign --force --sign - --identifier "$bundle_id" "$app"
    mode=adhoc
fi
bundle_verify "$app"
echo "$app"
echo "signing=$mode"
