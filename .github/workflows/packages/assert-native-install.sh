#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Assert the installed base binary links no UI toolkit and can load a UI plugin, and that the
# application menu of each supported desktop shows Tessera. Shared by the deb, rpm and arch
# native-install CI legs.
# Usage: assert-native-install.sh [root]   (root defaults to /)
set -euo pipefail

root=${1:-/}
binary="${root%/}/usr/bin/tessera"
entry="${root%/}/usr/share/applications/app.tesseratiling.Tessera.desktop"

for desktop in GNOME KDE XFCE; do
    if ! grep -qE "^OnlyShowIn=(.*;)?$desktop;" "$entry"; then
        echo "the application menu of $desktop does not show $entry" >&2
        exit 1
    fi
done

readelf -d "$binary"
if readelf -d "$binary" | grep -i adwaita >/dev/null; then
    echo "the shipped binary must not link libadwaita" >&2
    exit 1
fi
if readelf -d "$binary" | grep -E 'libgtk-4|libQt6' >/dev/null; then
    echo "the shipped base binary must not link a UI toolkit; GTK is a plugin" >&2
    exit 1
fi
# A binary built without the `ui-plugins` feature links nothing either, but has no plugin
# loader and so no UI provider at all; its absence is the only thing `readelf` cannot show.
# `TESSERA_UI_PLUGIN_DIR` is the loader's override variable, compiled in only with the feature.
if ! grep -aq 'TESSERA_UI_PLUGIN_DIR' "$binary"; then
    echo "the shipped binary has no UI plugin loader: it was built without the ui-plugins feature" >&2
    exit 1
fi
