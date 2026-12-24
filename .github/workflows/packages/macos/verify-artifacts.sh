#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Check the release .zip and .dmg written by package-artifacts.sh.
# Usage: verify-artifacts.sh <version> <dist-dir>
#   Both must hold a universal Tessera.app (app + optional layout worker) with the
#   release Info.plist and a valid signature. CODESIGN_IDENTITY set -> the
#   hardened runtime is required; the LICENSE matches the selected edition
#   (TESSERA_LICENSE_FILE, the official licence or the core LICENSE); NOTARIZED=true -> Gatekeeper (spctl) must
#   accept the app and the .dmg, the .dmg and the app of the .zip carry a stapled ticket, and the ticket of
#   the .dmg names the app inside, so that this app starts on a Mac without a network.
# The .dmg is mounted read-only and always detached on exit.
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=bundle-common.sh
. "$script_dir/bundle-common.sh"
bundle_settings
version=${1:?usage: verify-artifacts.sh <version> <dist-dir>}
dist=${2:?usage: verify-artifacts.sh <version> <dist-dir>}
stem="tessera-${version}-macos-universal"
work=$(mktemp -d)
mnt="$work/mnt"
attached=""

cleanup() {
    if [ -n "$attached" ]; then
        hdiutil detach -quiet "$mnt" || hdiutil detach -force -quiet "$mnt"
    fi
    rm -rf "$work"
}
trap cleanup EXIT

fail() {
    echo "$1" >&2
    exit 1
}

plist_value() {
    plutil -extract "$2" raw "$1/Contents/Info.plist"
}

check_app() {
    local app=$1 exe archs
    local signed=("$app")
    if [ "$edition" = official ]; then signed+=("$app/Contents/MacOS/tessera-layout-worker"); fi
    for exe in "${binaries[@]}"; do
        archs=$(lipo -archs "$app/Contents/MacOS/$exe" | tr ' ' '\n' | sort | paste -sd' ' -)
        [ "$archs" = "arm64 x86_64" ] || fail "$app: $exe is '$archs', expected 'arm64 x86_64'"
    done
    [ "$(plist_value "$app" CFBundleIdentifier)" = app.tesseratiling.Tessera ] || fail "$app: wrong CFBundleIdentifier"
    [ "$(plist_value "$app" LSUIElement)" = true ] || fail "$app: LSUIElement is not true"
    # The bundle versions are the numeric core (0.1.0 for 0.1.0-alpha.1); --version reports the full one.
    [ "$(plist_value "$app" CFBundleShortVersionString)" = "${version%%-*}" ] || fail "$app: wrong CFBundleShortVersionString"
    [ "$(plist_value "$app" CFBundleVersion)" = "${version%%-*}" ] || fail "$app: wrong CFBundleVersion"
    cmp -s "$app/Contents/Resources/LICENSE" "$licence" || fail "$app: Contents/Resources/LICENSE is not $licence"
    bash "$script_dir/../check-edition.sh" "$edition" "$app/Contents/MacOS/tessera"
    bash "$script_dir/../release/check-notices.sh" "$app/Contents/Resources"
    bash "$script_dir/../release/check-test-doubles.sh" "$app"
    # --version exits before the AppKit loop and the Accessibility backend start.
    [ "$("$app/Contents/MacOS/tessera" --version | awk '{print $NF}')" = "$version" ] || fail "$app: tessera --version mismatch"
    codesign --verify --strict --deep --all-architectures "$app"
    if [ -n "${CODESIGN_IDENTITY:-}" ]; then
        for exe in "${signed[@]}"; do
            # Not `| grep -q`: grep exits early and pipefail turns codesign's SIGPIPE into a failure.
            case $(codesign -dv "$exe" 2>&1) in
            *'(runtime)'*) ;;
            *) fail "$exe: no hardened runtime" ;;
            esac
        done
    fi
    if [ "${NOTARIZED:-false}" = true ]; then
        spctl -a -t exec -vv "$app"
    fi
    echo "ok $app"
}

[ -f "$dist/$stem.zip" ] || fail "missing $dist/$stem.zip"
[ -f "$dist/$stem.dmg" ] || fail "missing $dist/$stem.dmg"

ditto -x -k "$dist/$stem.zip" "$work/zip"
check_app "$work/zip/Tessera.app"
[ "${NOTARIZED:-false}" != true ] || xcrun stapler validate "$work/zip/Tessera.app"

hdiutil verify -quiet "$dist/$stem.dmg"
if [ -n "${CODESIGN_IDENTITY:-}" ]; then
    codesign --verify --strict "$dist/$stem.dmg"
fi
if [ "${NOTARIZED:-false}" = true ]; then
    spctl -a -t open --context context:primary-signature -vv "$dist/$stem.dmg"
    xcrun stapler validate "$dist/$stem.dmg"
fi
mkdir "$mnt"
hdiutil attach -readonly -nobrowse -noautoopen -quiet -mountpoint "$mnt" "$dist/$stem.dmg"
attached=1
[ "$(readlink "$mnt/Applications")" = /Applications ] || fail "$stem.dmg: no /Applications link"
check_app "$mnt/Tessera.app"
if [ "${NOTARIZED:-false}" = true ]; then
    for arch in arm64 x86_64; do
        hash=$(codesign -dvvv --arch "$arch" "$mnt/Tessera.app" 2>&1 | sed -n 's/^CDHash=//p')
        # The content of the .dmg is compressed, so only its ticket can hold the bytes of the hash.
        python3 -c 'import sys; sys.exit(not sys.argv[2] or bytes.fromhex(sys.argv[2]) not in open(sys.argv[1], "rb").read())' \
            "$dist/$stem.dmg" "$hash" || fail "$stem.dmg: the ticket does not name the $arch app inside"
    done
fi
