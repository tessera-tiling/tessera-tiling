#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Build the native packages".
set -euo pipefail
.github/workflows/packages/linux/package.sh dist
ls -la dist/
