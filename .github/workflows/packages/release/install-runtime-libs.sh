#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Install the runtime libraries the packaged binary links against".
set -euo pipefail
# `tessera --version` exits before GTK starts, but the dynamic loader
# still resolves the linked stack (the packages enable the adwaita
# feature), so the check needs these. rpm provides rpm2cpio.
sudo apt-get update
sudo apt-get install -y --no-install-recommends libgtk-4-1 libadwaita-1-0 libxkbcommon0 rpm cpio msitools flatpak ostree
