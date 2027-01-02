#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs the full reconcile latency probe once, on a machine whose user agreed to it.
# Usage: reconcile-probe.sh <macos_live test binary> [--agreed]
# Without --agreed it only says what a run does. Exit: 0 when the probe finished, 1 otherwise.
set -euo pipefail

exe=${1:?usage: reconcile-probe.sh <macos_live test binary> [--agreed]}
cat <<'TEXT'
The reconcile probe takes about two minutes. It:
- starts test applications named Tessera, one after another, and opens about 35 small gray
  windows of theirs; it moves some of those, and no other window;
- keeps one test application that does not answer for about one minute. During that time an
  installed Tessera can stop for up to 1 second at a time;
- closes its windows and ends its applications at the end, also when it fails.
Please do not use this desktop during the run, and open, close or start nothing: that changes the numbers.
TEXT
if [ "${2:-}" != --agreed ]; then
    echo "Nothing was started. Add --agreed to run it."
    exit 0
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
log=$(mktemp -t tessera-reconcile-probe)
# Only this probe's own processes: the bundle the smoke runner builds, with this case's name.
hosts='tessera-smoke-test\.[^/]*/Tessera\.app/Contents/MacOS/tessera macos_reconcile_probe --exact'
# shellcheck disable=SC2329 # called by the EXIT trap
cleanup() {
    pkill -f "$hosts" 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        pgrep -f "$hosts" >/dev/null || break
        sleep 0.2
    done
    pkill -KILL -f "$hosts" 2>/dev/null || true
    sleep 0.2
    if pgrep -f "$hosts" >/dev/null; then
        echo "STILL RUNNING, end them by hand: $(pgrep -f "$hosts" | tr '\n' ' ')" >&2
    else
        echo "Cleanup: no test application is left."
    fi
    echo "Full log: $log"
}
trap cleanup EXIT
trap 'exit 143' INT TERM

# The runner's exit status is no verdict: the case prints no libtest summary.
TESSERA_DISPOSABLE_DESKTOP=1 TESSERA_RECONCILE_PROBE=1 "$here/smoke-test-runner.sh" "$exe" macos_reconcile_probe --exact >"$log" 2>&1 || true
grep -E '^STAT [CD]|ticks over 5 ms' "$log" || true
if ! grep -q '^macos_reconcile_probe: ok' "$log"; then
    echo "The probe did not finish:" >&2
    tail -5 "$log" >&2
    exit 1
fi
