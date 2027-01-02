#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Check the installed names after staging, including the companion executable.
set -euo pipefail
edition=${1:?core or official}
binary=${2:?installed program}
worker=$(dirname "$binary")/tessera-layout-worker
case "$binary" in *.exe) worker+=.exe ;; esac
help=$(LC_ALL=C "$binary" --help | tr -d '\r')
case "$edition" in
    official)
        [[ -f "$worker" && "$help" == *"license activate "* && "$help" == *"license status"* ]] && exit 0
        ;;
    core)
        [[ ! -e "$worker" && "$help" == *tessera* && "$help" != *"license activate "* && "$help" != *"license status"* ]] && exit 0
        ;;
esac
echo "$binary: commands or layout worker do not match $edition" >&2
exit 1
