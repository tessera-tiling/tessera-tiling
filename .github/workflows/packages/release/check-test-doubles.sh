#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Refuse an extracted package or a release archive that holds the text of a test double.
# The doubles are patches of the gate and never commits. A new one brings its own text into this list.
set -euo pipefail
texts=(fixture.active TESSERA_TEST_LOSS)
artifact=${1:?extracted package or release archive}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
folder=$work
case "$artifact" in
    *.zip) unzip -q "$artifact" -d "$work" ;;
    *.tar.gz) tar -xzf "$artifact" -C "$work" ;;
    *) folder=$artifact ;;
esac
[ -n "$(find "$folder" -type f -print -quit)" ] || { echo "$artifact: no file to check" >&2; exit 1; }
for text in "${texts[@]}"; do
    status=0
    found=$(grep -rlaF -e "$text" "$folder") || status=$?
    case $status in
        0) echo "$artifact: holds the test double text $text: $found" >&2; exit 1 ;;
        1) ;;
        *) echo "$artifact: cannot be read" >&2; exit 1 ;;
    esac
done
