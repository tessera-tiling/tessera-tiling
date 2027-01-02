#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
python3 .github/workflows/packages/package.py -p official license
if [[ -n "${GITHUB_PATH:-}" ]]; then echo "${here}/cargo-short" >>"${GITHUB_PATH}"; fi
