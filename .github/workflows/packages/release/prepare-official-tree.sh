#!/usr/bin/env bash
# Prepares the official build tree in the core checkout: Pro at pro/, its `core` submodule set
# to this core checkout, the core and Pro locks checked for drift, the recipes relicensed to the
# official build, and cargo with --message-format=short first on the PATH.
# Usage: prepare-official-tree.sh <recorded core SHA>
set -euo pipefail
[[ $# -eq 1 ]] || { echo "usage: prepare-official-tree.sh <core-sha>" >&2; exit 2; }
core_sha=$1
here=$(cd "$(dirname "$0")" && pwd)
# Pro's own `core` gitlink only serves Pro development: the release builds the released Pro
# against this core checkout, so the index gitlink is pointed here before the submodule update.
git -C pro update-index --cacheinfo "160000,${core_sha},core"
printf '/pro/\n' >>.git/info/exclude
git -C pro config submodule.core.url "${PWD}"
git -c protocol.file.allow=always -C pro submodule update --init core
# Fail every official build early when a package shared by both locks resolved apart.
bash pro/scripts/gate-lock-match.sh
python3 .github/workflows/packages/package.py -p official license
if [[ -n "${GITHUB_PATH:-}" ]]; then echo "${here}/cargo-short" >>"${GITHUB_PATH}"; fi
