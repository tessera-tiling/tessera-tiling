#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Run from the unified worktree. Native probes write one directory per provider.
set -euo pipefail
tree=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
workspace=$(cd "$tree/../../.." && pwd)
capture="${TESSERA_CAPTURE_DIR:-$workspace/scripts/.worktrees/shortcuts-panel/capture}"
export PANEL_REFERENCE=${2:?prototype directory}
export PANEL_NATIVE=${3:?native directory}
case "${1:?provider}" in
    macos|adwaita|gtk|qt|winui)
        exec node "$workspace/specs/assets/prototype/capturas/parity-gate.mjs" \
            --provider "$1" --page shortcuts-panel --checklist "$PANEL_REFERENCE" \
            --native "$PANEL_NATIVE" ${4:+--json "$4"} ;;
    iced)
        python3 -B "$capture/shortcuts_panel.py" "$PANEL_REFERENCE/iced" "$PANEL_NATIVE/iced" ;;
    *) exit 2 ;;
esac
