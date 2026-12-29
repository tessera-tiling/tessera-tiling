#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

native_views=$1
menu_preview=$2
out=$3
mkdir -p "$out"
exec > >(tee "$out/native-evidence.log") 2>&1
unset LANGUAGE TESSERA_LANG TESSERA_RUNNER_CHILD

if [[ ${GITHUB_ACTIONS:-} != true || ${TESSERA_DISPOSABLE_DESKTOP:-} != 1 ]]; then
    [[ -z ${TESSERA_NATIVE_SLICE:-} ]] || exit 1
    unset TESSERA_DISPOSABLE_DESKTOP
    "$native_views" --list
    "$native_views" --exact chip_radius_and_tag_ink toast units_column
    echo 'UNRUN: hosted UI evidence: requires GitHub Actions and TESSERA_DISPOSABLE_DESKTOP=1'
    exit 0
fi

if [[ $(stat -f %u /dev/console) != "$(id -u)" ]] || ! launchctl print "gui/$(id -u)" >/dev/null 2>&1; then
    echo 'UNRUN: native_views: no logged-in Aqua console for the runner user'
    echo 'UNRUN: put-back Focus notice: no logged-in Aqua console for the runner user'
    echo 'UNRUN: put-back menu picture: no logged-in Aqua console for the runner user'
    [[ -z ${TESSERA_NATIVE_SLICE:-} ]] || exit 1
    exit 0
fi

status=0
if [[ -n ${TESSERA_NATIVE_SLICE:-} ]]; then
    native_command=(python3 "$GITHUB_WORKSPACE/.github/scripts/partition-native-cases.py" "$native_views" --part "$TESSERA_NATIVE_SLICE")
else
    native_command=("$native_views")
fi
if "${native_command[@]}"; then
    echo 'PASS: native_views completed without skips'
else
    case $? in
    3) echo 'UNRUN: native_views has unavailable cases; see the case results above' ;;
    *)
        echo 'FAIL: native_views'
        status=1
        ;;
    esac
fi

if [[ -z ${TESSERA_NATIVE_SLICE:-} || ${TESSERA_NATIVE_SLICE%%/*} == 1 ]]; then
    echo 'UNRUN: put-back Focus notice: no verified suppression Focus and test-owned live put-back route on this image'
    if TESSERA_PREVIEW_OUT="$out" TESSERA_PREVIEW_APPEARANCE=light "$menu_preview" --hosted-put-back; then
        if [[ -s $out/status-menu-light.png ]]; then
            echo 'PASS: put-back menu picture: status-menu-light.png'
        else
            echo 'FAIL: put-back menu picture: missing status-menu-light.png'
            status=1
        fi
    else
        case $? in
        3) ;; # The preview reports the missing native prerequisite.
        *)
            echo 'FAIL: put-back menu picture'
            status=1
            ;;
        esac
    fi
fi
exit "$status"
