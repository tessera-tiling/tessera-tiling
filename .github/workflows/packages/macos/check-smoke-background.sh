#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Exercise the runner without signing or launching an application.
set -euo pipefail
cd "$(dirname "$0")"
export TESSERA_SMOKE_LOCKED=1 TESSERA_CODESIGN_IDENTITY=0000000000000000000000000000000000000000
codesign() { :; }
open() {
    case " $* " in
        *" -g "*) echo background ;;
        *) echo foreground ;;
    esac
    while [[ $1 != --stdout ]]; do shift; done
    echo 'case result: ok.' >"$2"
}
check() {
    local actual
    actual=$(TESSERA_SMOKE_BACKGROUND=$1 TESSERA_RECONCILE_PROBE=$2 source ./smoke-test-runner.sh /usr/bin/true macos_reconcile_probe --exact)
    grep -qx "$3" <<<"$actual"
}
check '' read foreground
check 0 read foreground
check 1 read background
check '' quiet background
