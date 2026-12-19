#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Turn a built Tessera.app into the release .zip and .dmg.
# Usage: package-artifacts.sh <version> <app> <out-dir>
# Files: tessera-<version>-macos-universal.{zip,dmg}
# SOURCE_DATE_EPOCH set -> every file time is clamped to it, so the .zip is
# byte-reproducible; the .dmg never is (the image tool writes fresh UUIDs and dates).
set -euo pipefail

version=${1:?usage: package-artifacts.sh <version> <app> <out-dir>}
app=${2:?usage: package-artifacts.sh <version> <app> <out-dir>}
out_dir=${3:?usage: package-artifacts.sh <version> <app> <out-dir>}
stem="tessera-${version}-macos-universal"

mkdir -p "$out_dir"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp -R "$app" "$stage/"
if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
    # BSD date first (macOS); GNU date only for the hermetic tests on Linux.
    stamp=$(date -u -r "$SOURCE_DATE_EPOCH" +%Y%m%d%H%M.%S 2>/dev/null ||
        date -u -d "@$SOURCE_DATE_EPOCH" +%Y%m%d%H%M.%S)
    TZ=UTC0 find "$stage/Tessera.app" -exec touch -h -t "$stamp" {} +
fi
# ditto keeps symlinks; zip(1) does not. The signature lives in the bundle's
# files, so extended attributes (the builder's com.apple.provenance) are left out.
ditto -c -k --norsrc --noextattr --noqtn --keepParent "$stage/Tessera.app" "$out_dir/$stem.zip"

ln -s /Applications "$stage/Applications"
rm -f "$out_dir/$stem.dmg"
# macOS 27 deprecates `hdiutil create`; older hosts lack `diskutil image`.
if diskutil image create from -h >/dev/null 2>&1; then
    diskutil image create from --format UDZO --volumeName "Tessera $version" "$stage" "$out_dir/$stem.dmg"
else
    hdiutil create -volname "Tessera $version" -srcfolder "$stage" -ov -format UDZO "$out_dir/$stem.dmg"
fi
if [ -n "${CODESIGN_IDENTITY:-}" ]; then
    codesign --force --timestamp --sign "$CODESIGN_IDENTITY" "$out_dir/$stem.dmg"
fi
ls -la "$out_dir"
