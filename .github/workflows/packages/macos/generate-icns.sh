#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Regenerate .github/workflows/packages/macos/AppIcon.icns and AppIcon.icns.sha256 from the SVGs.
# Run on a Mac after changing either SVG, then commit both outputs. CI never
# rasterizes: the committed .icns keeps the icon independent of the
# rsvg-convert version.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)
cd "$root"
big=crates/tessera-ui/assets/icons/app.tesseratiling.Tessera.svg
small=crates/tessera-ui/assets/icons/tessera-window.svg

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
iconset="$work/AppIcon.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
    src=$big
    if ((size <= 32)); then src=$small; fi
    rsvg-convert -w "$size" -h "$size" "$src" -o "$iconset/icon_${size}x${size}.png"
    rsvg-convert -w $((size * 2)) -h $((size * 2)) "$src" -o "$iconset/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$iconset" -o .github/workflows/packages/macos/AppIcon.icns
shasum -a 256 "$big" "$small" >.github/workflows/packages/macos/AppIcon.icns.sha256
