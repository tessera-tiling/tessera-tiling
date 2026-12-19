#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Install appimagetool (pinned)".
set -euo pipefail
arch="$(uname -m)"
case "${arch}" in
  x86_64) sha256="${APPIMAGETOOL_SHA256_X86_64}" ;;
  aarch64) sha256="${APPIMAGETOOL_SHA256_AARCH64}" ;;
  *) echo "no pinned appimagetool for ${arch}" >&2; exit 1 ;;
esac
install -d /opt/appimagetool
curl -fsSL --retry 3 -o /opt/appimagetool/appimagetool.AppImage "https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_VERSION}/appimagetool-${arch}.AppImage"
echo "${sha256}  /opt/appimagetool/appimagetool.AppImage" | sha256sum -c -
chmod +x /opt/appimagetool/appimagetool.AppImage
printf '#!/bin/sh\nexec /opt/appimagetool/appimagetool.AppImage --appimage-extract-and-run "$@"\n' > /usr/local/bin/appimagetool
chmod +x /usr/local/bin/appimagetool
