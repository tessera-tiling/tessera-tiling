#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Captures the preferences window of the preferences_preview example through the window
# server: every page (light and dark, wide and 430 pt narrow) and every state of states.rs.
# usage: capture.sh <preferences_preview binary> <out dir> [state ...]
#   No state names: all pages, all states and the notice variants (avisos/). Names: only those
#   states (light, wide); TESSERA_CAPTURE_NOTICES=1 adds the notice variants.
# The binary runs in the signed app.tesseratiling.Smoke bundle, opened with
# `open -n --env` and a private HOME, under `lockf -k /tmp/tessera-mac-ax.lock`.
# The example writes `<window number> <pid>` once the shot is ready; `screencapture -l` shoots
# that window as the window server composes it (the maintained system tool; it needs the Screen
# Recording grant of the process that runs this script), then the process is ended.
# Env: TESSERA_PREVIEW_TEXT_SCALE=<percent> grows the body text (150, 200). TESSERA_LANG (default pt-BR), TESSERA_SIGN_IDENTITY (default the local Smoke identity).
# TESSERA_CAPTURE_DUMP=<dir> (prototype parity gate): each page opens on another
# page scrolled to its end, switches to the page through the sidebar, and writes the view dump
# and the page scroll to <dir>/<page>-<light|dark>[-430].tsv and .pagescroll, wide at 1120 px
# and narrow at a 430 pt work area.
# TESSERA_CAPTURE_BUILT=1: status_menu_preview is already built beside the binary, so nothing is built here.
# TESSERA_CAPTURE_DUMP_STATES supplies space-separated <checklist cell>:<preview state>
# pairs to capture and dump in light and dark in the same signed bundle.
# TESSERA_CAPTURE_QUIET=1 (with TESSERA_CAPTURE_DUMP and TESSERA_CAPTURE_PAGES, without state names):
#   dumps only, for a Mac a person works at. The clipboard and the menu bar stay as they are, and
#   the bundle is signed ad hoc, so the keychain is not asked. No
#   window is seen, takes the keyboard or comes to the front, and no picture is taken, so no Screen
#   Recording grant is needed. The cells that need an active window or an open menu get a reason.
set -euo pipefail
exe=${1:?usage: capture.sh <binary> <out dir> [state ...]}
out=${2:?usage: capture.sh <binary> <out dir> [state ...]}
shift 2
if [ -n "${TESSERA_CAPTURE_QUIET:-}" ] &&
    { [ -z "${TESSERA_CAPTURE_DUMP:-}" ] || [ -z "${TESSERA_CAPTURE_PAGES:-}" ] || [ $# -gt 0 ]; }; then
    echo "capture.sh: a quiet run takes no picture: it needs TESSERA_CAPTURE_DUMP and TESSERA_CAPTURE_PAGES, and no state names" >&2
    exit 2
fi
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)
target=$(dirname "$exe")/../..
if [ -z "${TESSERA_CAPTURE_LOCKED:-}" ]; then
    if [ -n "${TESSERA_CAPTURE_DUMP:-}" ] && [ -z "${TESSERA_CAPTURE_BUILT:-}" ]; then
        cargo build --locked -q --manifest-path "$repo/Cargo.toml" --target-dir "$target" \
            -p tessera-ui-macos --example status_menu_preview
    fi
    TESSERA_CAPTURE_LOCKED=1 exec lockf -k /tmp/tessera-mac-ax.lock \
        timeout 1500 "$0" "$exe" "$out" "$@"
fi
lang=${TESSERA_LANG:-pt-BR}
identity=${TESSERA_SIGN_IDENTITY:-0E1AF6FE9A3395917EE3943DED8986674BE0F28B}
# A key of the keychain can bring up a dialog; an ad-hoc signature needs none.
[ -z "${TESSERA_CAPTURE_QUIET:-}" ] || identity=-
work=$(mktemp -d)
app=$work/App.app
mkdir -p "$app/Contents/MacOS" "$work/home/tmp" "$out"
cp "$exe" "$app/Contents/MacOS/tessera"
cp "$repo/.github/workflows/packages/macos/Info.plist" "$app/Contents/Info.plist"
chmod u+w "$app/Contents/Info.plist"
plutil -replace CFBundleIdentifier -string app.tesseratiling.Smoke "$app/Contents/Info.plist"
plutil -replace CFBundleExecutable -string tessera "$app/Contents/Info.plist"
# The real bundle carries the icon (bundle-common.sh); the About page draws it.
mkdir -p "$app/Contents/Resources"
cp "$repo/.github/workflows/packages/macos/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
plutil -replace CFBundleIconFile -string AppIcon "$app/Contents/Info.plist"
for path in "$app/Contents/MacOS/tessera" "$app"; do
    codesign --force --options runtime --timestamp=none --identifier app.tesseratiling.Smoke \
        --sign "$identity" "$path"
done

failed=0
all=$([ $# -eq 0 ] && echo 1 || echo "")
# The run in flight: `open -W` and the app inherit the lock, so a killed script must end both.
opener_pid="" app_pid=""
phase() { printf '%s %s: %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$1" "$2"; }
stop_run() {
    local tries=0
    if [ -z "$app_pid" ]; then
        app_pid=$(ps -axo pid=,comm= | awk -v exe="$app/Contents/MacOS/tessera" '$2 == exe { print $1; exit }')
    fi
    [ -z "$app_pid" ] || kill "$app_pid" 2>/dev/null || true
    while [ -n "$app_pid" ] && kill -0 "$app_pid" 2>/dev/null && [ "$tries" -lt 30 ]; do
        sleep 0.1
        tries=$((tries + 1))
    done
    [ -z "$app_pid" ] || kill -9 "$app_pid" 2>/dev/null || true
    [ -z "$opener_pid" ] || kill "$opener_pid" 2>/dev/null || true
    [ -z "$opener_pid" ] || kill -9 "$opener_pid" 2>/dev/null || true
    if [ -n "$opener_pid" ] && ! kill -0 "$opener_pid" 2>/dev/null; then
        wait "$opener_pid" 2>/dev/null || true
    fi
    app_pid="" opener_pid=""
}
trap 'stop_run; rm -rf "$work"' EXIT
trap 'exit 143' INT TERM
# shot <png> <env assignments...>: one run, one window-server capture.
shot() {
    local png=$1 wid=$work/wid log=$work/log
    trap_log=${TESSERA_CAPTURE_KEEPLOG:-}
    shift
    rm -f "$wid" "$log"
    local envs=(--env HOME="$work/home" --env TMPDIR="$work/home/tmp/"
        --env TESSERA_LANG="$lang" --env TESSERA_PREVIEW_WID="$wid")
    local quiet=()
    if [ -n "${TESSERA_CAPTURE_QUIET:-}" ]; then
        quiet=(-g)
        envs+=(--env TESSERA_PREVIEW_QUIET=1 --env CFFIXED_USER_HOME="$work/home")
    fi
    [ -z "${TESSERA_PREVIEW_FOCUS:-}" ] || envs+=(--env TESSERA_PREVIEW_FOCUS="$TESSERA_PREVIEW_FOCUS")
    [ -z "${TESSERA_PREVIEW_TEXT_SCALE:-}" ] || envs+=(--env TESSERA_PREVIEW_TEXT_SCALE="$TESSERA_PREVIEW_TEXT_SCALE")
    for assignment in "$@"; do envs+=(--env "$assignment"); done
    open ${quiet[@]+"${quiet[@]}"} -n -W --stdout "$log" --stderr "$log" "${envs[@]}" "$app" &
    opener_pid=$!
    local opener=$opener_pid tries=0 reason="" rc=0
    phase "$png" "launched"
    while [ ! -s "$wid" ] && kill -0 "$opener" 2>/dev/null && [ $tries -lt 300 ]; do
        sleep 0.1
        tries=$((tries + 1))
    done
    if [ ! -s "$wid" ]; then
        reason="wid not seen: $(tail -n 3 "$log" | tr '\n' ' ')"
    else
        read -r number app_pid _ <"$wid"
        phase "$png" "wid seen"
        if [ -z "${TESSERA_CAPTURE_QUIET:-}" ]; then
            sleep 0.5
            phase "$png" "screencapture start"
            timeout -k 2 30 screencapture -o -x -l "$number" "$png" || rc=$?
            phase "$png" "screencapture end (exit $rc)"
            [ "$rc" -eq 0 ] || reason="screencapture exit $rc"
        fi
    fi
    [ -z "$app_pid" ] || kill "$app_pid" 2>/dev/null || true
    phase "$png" "app killed"
    tries=0
    while kill -0 "$opener" 2>/dev/null && [ "$tries" -lt 30 ]; do
        sleep 0.1
        tries=$((tries + 1))
    done
    if kill -0 "$opener" 2>/dev/null; then
        reason="${reason:+$reason; }opener reap timed out"
    fi
    [ -z "$trap_log" ] || cat "$log" >>"$trap_log" 2>/dev/null
    stop_run
    phase "$png" "opener reaped"
    if [ -n "$reason" ]; then
        rm -f "$png"
        echo "FAILED $(basename "$png"): $reason" >&2
        failed=$((failed + 1))
    else
        echo "$png"
    fi
}

# TESSERA_CAPTURE_PAGES: only these page slugs, and no states unless named as arguments.
read -ra pages <<<"${TESSERA_CAPTURE_PAGES:-application session layouts rules spacing shortcuts mouse about}"
if [ $# -eq 0 ]; then
    for theme in light dark; do
        name=$([ $theme = light ] && echo claro || echo escuro)
        mkdir -p "$out/$name/larga" "$out/$name/estreita-430"
        for page in "${pages[@]}"; do
            if [ -n "${TESSERA_CAPTURE_DUMP:-}" ]; then
                from=$([ "$page" = shortcuts ] && echo rules || echo shortcuts)
                shot "$out/$name/larga/$page.png" TESSERA_PREVIEW_APPEARANCE=$theme \
                    TESSERA_PREVIEW_PAGE="$from" TESSERA_PREVIEW_SWITCH_TO="$page" TESSERA_PREVIEW_SIZE=1120x780 \
                    TESSERA_PREVIEW_DUMP="$TESSERA_CAPTURE_DUMP/$page-$theme.tsv" \
                    TESSERA_PREVIEW_PAGE_SCROLL="$TESSERA_CAPTURE_DUMP/$page-$theme.pagescroll"
                shot "$out/$name/estreita-430/$page.png" TESSERA_PREVIEW_APPEARANCE=$theme \
                    TESSERA_PREVIEW_PAGE="$from" TESSERA_PREVIEW_SWITCH_TO="$page" TESSERA_PREVIEW_WORK_AREA_WIDTH=430 \
                    TESSERA_PREVIEW_DUMP="$TESSERA_CAPTURE_DUMP/$page-$theme-430.tsv" \
                    TESSERA_PREVIEW_PAGE_SCROLL="$TESSERA_CAPTURE_DUMP/$page-$theme-430.pagescroll"
                continue
            fi
            shot "$out/$name/larga/$page.png" TESSERA_PREVIEW_APPEARANCE=$theme \
                TESSERA_PREVIEW_PAGE="$page" TESSERA_PREVIEW_SIZE=1120x780
            shot "$out/$name/estreita-430/$page.png" TESSERA_PREVIEW_APPEARANCE=$theme \
                TESSERA_PREVIEW_PAGE="$page" TESSERA_PREVIEW_WORK_AREA_WIDTH=430
        done
    done
    if [ -z "${TESSERA_CAPTURE_PAGES:-}" ]; then
        mapfile -t states < <(TESSERA_PREVIEW_STATE=list "$exe")
        set -- "${states[@]}"
    fi
fi
mkdir -p "$out/estados"
if [ -n "${TESSERA_CAPTURE_DUMP:-}" ] && [ -n "${TESSERA_CAPTURE_DUMP_STATES:-}" ]; then
    read -ra dump_states <<<"$TESSERA_CAPTURE_DUMP_STATES"
    for entry in "${dump_states[@]}"; do
        cell=${entry%%:*}
        state=${entry#*:}
        page=${cell%%@*}
        fixture=${cell#*@}
        for theme in light dark; do
            name="$page-$theme@$fixture"
            shot "$out/estados/$name.png" TESSERA_PREVIEW_APPEARANCE=$theme \
                TESSERA_PREVIEW_STATE="$state" TESSERA_PREVIEW_SIZE=1120x780 \
                TESSERA_PREVIEW_DUMP="$TESSERA_CAPTURE_DUMP/$name.tsv"
        done
    done
fi
for state in "$@"; do
    shot "$out/estados/$state.png" TESSERA_PREVIEW_APPEARANCE=light \
        TESSERA_PREVIEW_STATE="$state" TESSERA_PREVIEW_SIZE=1120x780
done
# The parity gate's pointer states: the primary button of the Rules page.
if [ -n "${TESSERA_CAPTURE_DUMP:-}" ] && [[ " ${pages[*]} " == *" rules "* ]]; then
    for theme in light dark; do
        for interaction in hover pressed; do
            name="rules-$theme@03-regras-$interaction"
            shot "$out/estados/$name.png" TESSERA_PREVIEW_APPEARANCE=$theme \
                TESSERA_PREVIEW_PAGE=rules TESSERA_PREVIEW_SIZE=1120x780 \
                TESSERA_PREVIEW_MEASURE_INTERACTION=$interaction \
                TESSERA_PREVIEW_DUMP="$TESSERA_CAPTURE_DUMP/$name.tsv"
        done
    done
fi
# The tray menu and the on-screen notice open outside the window: their own preview reports them.
if [ -n "${TESSERA_CAPTURE_DUMP:-}" ]; then
    quiet=()
    if [ -n "${TESSERA_CAPTURE_QUIET:-}" ]; then
        quiet=(TESSERA_PREVIEW_QUIET=1 HOME="$work/home" CFFIXED_USER_HOME="$work/home")
    fi
    env ${quiet[@]+"${quiet[@]}"} TESSERA_LANG="$lang" TESSERA_PREVIEW_EVIDENCE="$TESSERA_CAPTURE_DUMP" \
        timeout -k 2 120 "$target/debug/examples/status_menu_preview" || {
        echo "FAILED status_menu_preview" >&2
        failed=$((failed + 1))
    }
fi
# The toast with its Undo action and the failure band, dark and compact (the light, wide ones
# are in estados/). Runs after a full capture, or alone with TESSERA_CAPTURE_NOTICES=1.
if [ -n "${TESSERA_CAPTURE_QUIET:-}" ] || { [ -z "$all" ] && [ -z "${TESSERA_CAPTURE_NOTICES:-}" ]; }; then notices=(); else
    notices=(areas-janela-movida-com-desfazer regras-removida-com-desfazer aparencia-falha-ao-salvar)
fi
mkdir -p "$out/avisos"
for state in "${notices[@]}"; do
    shot "$out/avisos/$state-escuro.png" TESSERA_PREVIEW_APPEARANCE=dark \
        TESSERA_PREVIEW_STATE="$state" TESSERA_PREVIEW_SIZE=1120x780
    shot "$out/avisos/$state-compacto.png" TESSERA_PREVIEW_APPEARANCE=light \
        TESSERA_PREVIEW_STATE="$state" TESSERA_PREVIEW_WORK_AREA_WIDTH=430
done
echo "failed: $failed"
[ "$failed" -eq 0 ]
