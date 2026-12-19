#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Install WiX".
set -euo pipefail
dotnet tool install --global wix --version 4.0.6
"${USERPROFILE}/.dotnet/tools/wix" extension add --global WixToolset.UI.wixext/4.0.6
echo "${USERPROFILE}/.dotnet/tools" >> "${GITHUB_PATH}"
