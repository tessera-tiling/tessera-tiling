#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Wrap built binaries into a minimal ad-hoc-signed universal (arm64 + x86_64)
# Tessera.app for macOS Accessibility (TCC) tests.
# Usage: bundle-test-app.sh <arm64-dir> <x86_64-dir> [out-dir]
#   Each dir (for example target/<triple>/debug) holds `tessera` and
#   `tessera-layout-worker`; both are fused with `lipo` before signing.
#
# TCC ties the Accessibility grant to the bundle identifier AND the code
# signature. Ad-hoc signing (`-s -`) needs no certificate, but its identity is
# the binary's hash: re-grant the permission after every rebuild.
# TESSERA_CODESIGN_IDENTITY (a Developer ID or a local self-signed code-signing
# certificate from the keychain) signs with that identity and the hardened
# runtime instead: the designated requirement becomes identifier + certificate
# and the grant survives rebuilds. See the wiki install page.
# TESSERA_BUNDLE_ID gives a non-shipped bundle (the macOS smoke) its own
# identifier, in Info.plist and in the signature: its own TCC grant.
set -euo pipefail

usage='usage: bundle-test-app.sh <arm64-dir> <x86_64-dir> [out-dir]'
arm_dir=${1:?$usage}
x86_dir=${2:?$usage}
out_dir=${3:-target/macos}
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=bundle-common.sh
. "$script_dir/bundle-common.sh"
bundle_settings
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$script_dir/../../../../Cargo.toml" | head -n 1)
bundle_id=${TESSERA_BUNDLE_ID:-app.tesseratiling.Tessera}
app="$out_dir/Tessera.app"
macos="$app/Contents/MacOS"
stage="$out_dir/.stage"

rm -rf "$app" "$stage"
mkdir -p "$macos" "$app/Contents/Resources" "$stage"
trap 'rm -rf "$stage"' EXIT

# Precedence: CODESIGN_IDENTITY, then TESSERA_CODESIGN_IDENTITY, then ad-hoc.
identity=${CODESIGN_IDENTITY:-${TESSERA_CODESIGN_IDENTITY:--}}
if [ "$identity" != "-" ]; then
    # A name can match two keychain entries; hand codesign one SHA-1 instead.
    identity=$(bundle_resolve_identity "$identity")
fi
sign_flags=(--force --sign "$identity")
if [ "$identity" != "-" ]; then
    # Local certificates are not timestamped: the build must work offline.
    sign_flags+=(--options runtime --timestamp=none)
else
    bundle_warn_adhoc
fi
executable=$(bundle_executable)

# universal <source name> <name in Contents/MacOS>: fuse both slices, check them
# and sign the fused binary before it enters the bundle.
universal() {
    local src=$1 dest=$2 dir archs
    for dir in "$arm_dir" "$x86_dir"; do
        [ -x "$dir/$src" ] || {
            echo "missing $dir/$src: build the app and its layout worker for this target" >&2
            exit 1
        }
    done
    lipo -create -output "$stage/$dest" "$arm_dir/$src" "$x86_dir/$src"
    archs=$(lipo -archs "$stage/$dest" | tr ' ' '\n' | sort | paste -sd' ' -)
    [ "$archs" = "arm64 x86_64" ] || {
        echo "$dest: expected 'arm64 x86_64', got '$archs'" >&2
        exit 1
    }
    # The cross-built slice carries no signature of its own, and a bundle
    # signature does not cover nested code: sign the fused binary here, so
    # every slice is signed before the binary enters the bundle.
    codesign "${sign_flags[@]}" "$stage/$dest"
    bundle_verify "$stage/$dest"
    cp "$stage/$dest" "$macos/$dest"
}

universal tessera "$executable"
# The app spawns its layout worker from its own directory,
# so the sidecar must ship inside the bundle too, and be universal as well.
universal tessera-layout-worker tessera-layout-worker
bundle_install_metadata "$app" "$version"
if [ "$bundle_id" != app.tesseratiling.Tessera ]; then
    plutil -replace CFBundleIdentifier -string "$bundle_id" "$app/Contents/Info.plist"
fi

# Sign only after the lipo step: fusing afterwards would void the signature.
codesign "${sign_flags[@]}" --identifier "$bundle_id" "$app"
bundle_verify "$app"
echo "$app"
