#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Cargo target runner: runs one test binary as the signed `app.tesseratiling.Smoke` bundle, so
# macOS checks that bundle's own Accessibility grant, not the terminal's.
# Usage (one live test at a time, from a logged-in desktop session), for a `harness = false` target:
#   CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER=$PWD/.github/workflows/packages/macos/smoke-test-runner.sh \
#     cargo test --locked -p tessera-app --test smoke_macos_live_main_pane -- smoke_macos_live_main_pane
# or, for a libtest live test, `cargo nextest run --locked --profile tier4 ... --run-ignored only`.
# The bundle id and the local certificate match the smoke bundle, so the grant the owner gave it
# applies; the runner never asks for a permission. Listing (`--list`) runs the binary directly.
# The app runs under /tmp/tessera-mac-ax.lock with a private HOME/XDG/TMPDIR; `open` returns no
# exit status, so the libtest summary line decides it.
# Env: TESSERA_CODESIGN_IDENTITY (default "Tessera Local Signing"), TESSERA_SMOKE_TIMEOUT (s, 300),
# TESSERA_SMOKE_BACKGROUND=1 (start the app without bringing it to the front).
set -euo pipefail

exe=${1:?usage: smoke-test-runner.sh <test binary> [libtest args...]}
shift
case " $* " in *" --list "*) exec "$exe" "$@" ;; esac
if [ -z "${TESSERA_SMOKE_LOCKED:-}" ]; then
    TESSERA_SMOKE_LOCKED=1 exec lockf -k /tmp/tessera-mac-ax.lock "$0" "$exe" "$@"
fi

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=bundle-common.sh
. "$script_dir/bundle-common.sh"
bundle_id=app.tesseratiling.Smoke
identity=$(bundle_resolve_identity "${TESSERA_CODESIGN_IDENTITY:-Tessera Local Signing}")
work=$(mktemp -d /tmp/tessera-smoke-test.XXXXXX)
app=$work/Tessera.app
opener=""
# shellcheck disable=SC2329 # called by the EXIT trap
cleanup() {
    [ -z "$opener" ] || kill "$opener" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 143' INT TERM

mkdir -p "$app/Contents/MacOS" "$work/home/tmp" "$work/home/.config" "$work/home/.local/share" \
    "$work/home/.local/state"
cp "$exe" "$app/Contents/MacOS/tessera"
cp "$script_dir/Info.plist" "$app/Contents/Info.plist"
chmod u+w "$app/Contents/Info.plist"
plutil -replace CFBundleIdentifier -string "$bundle_id" "$app/Contents/Info.plist"
plutil -replace CFBundleExecutable -string tessera "$app/Contents/Info.plist"
for target in "$app/Contents/MacOS/tessera" "$app"; do
    codesign --force --options runtime --timestamp=none --identifier "$bundle_id" --sign "$identity" "$target"
done

# `open` passes no environment: forward what nextest and cargo set for the test.
envs=()
while IFS= read -r name; do
    envs+=(--env "$name=${!name}")
done < <(compgen -e | grep -E '^(CARGO|NEXTEST|RUST|TESSERA)_' | grep -v '^TESSERA_SMOKE_')
: >"$work/stdout.log"
: >"$work/stderr.log"
launch=(-n -W)
if [[ ${TESSERA_SMOKE_BACKGROUND:-} == 1 || ${TESSERA_RECONCILE_PROBE:-} == quiet ]]; then
    launch+=(-g)
fi
open "${launch[@]}" --stdout "$work/stdout.log" --stderr "$work/stderr.log" \
    --env HOME="$work/home" --env XDG_CONFIG_HOME="$work/home/.config" \
    --env XDG_DATA_HOME="$work/home/.local/share" --env XDG_STATE_HOME="$work/home/.local/state" \
    --env TMPDIR="$work/home/tmp/" ${envs[@]+"${envs[@]}"} "$app" --args "$@" &
opener=$!
limit=${TESSERA_SMOKE_TIMEOUT:-300}
for _ in $(seq $((limit * 5))); do
    kill -0 "$opener" 2>/dev/null || break
    sleep 0.2
done
if kill -0 "$opener" 2>/dev/null; then
    echo "smoke-test-runner: timed out after ${limit}s" >&2
    status=124
else
    opener=""
    status=101
    if grep -q -e '^test result: ok\.' -e '^case result: ok\.' "$work/stdout.log"; then
        status=0
        # Exit 3 when a case could not run.
        ! grep -Eq '^case result: ok\..* [1-9][0-9]* unrun' "$work/stdout.log" || status=3
        # Nothing ran, so nothing passed.
        ! grep -Eq '^(test|case) result: ok\. 0 passed; 0 failed' "$work/stdout.log" || status=3
    elif grep -q '^UNRUN: ' "$work/stderr.log" && ! grep -q 'panicked at' "$work/stderr.log" \
        && ! grep -Eq '^(test|case) result: FAILED' "$work/stdout.log"; then
        status=3
    fi
fi
cat "$work/stdout.log"
cat "$work/stderr.log" >&2
exit "$status"
