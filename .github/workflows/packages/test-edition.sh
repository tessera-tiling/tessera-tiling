#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
check=$(dirname "$0")/check-edition.sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
reject() {
    if bash "$check" "$@" 2>/dev/null; then exit 1; fi
}
for edition in core official; do
    printf '#!/bin/sh\necho "  tessera --help"\n' >"$tmp/tessera"
    chmod +x "$tmp/tessera"
    if [ "$edition" = official ]; then
        touch "$tmp/tessera-layout-worker"
        reject official "$tmp/tessera"
        echo 'echo "  license activate <file>|-"' >>"$tmp/tessera"
        echo 'echo "  license status|deactivate|remove"' >>"$tmp/tessera"
    fi
    bash "$check" "$edition" "$tmp/tessera"
    if [ "$edition" = core ]; then
        touch "$tmp/tessera-layout-worker"
        reject core "$tmp/tessera"
    else
        rm "$tmp/tessera-layout-worker"
        reject official "$tmp/tessera"
        reject core "$tmp/tessera"
    fi
done
