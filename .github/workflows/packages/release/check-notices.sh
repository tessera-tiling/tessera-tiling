#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Compare notices in an extracted directory or a release archive with the checkout.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$here/../../../..
artifact=${1:?artifact or extracted notice directory}
file=${artifact##*/}
while read -r name; do
    case "$file" in
        *-windows-*.zip) unzip -p "$artifact" "${file%.zip}/$name" ;;
        *-macos-*.zip) unzip -p "$artifact" "Tessera.app/Contents/Resources/$name" ;;
        *-linux-*.tar.gz) tar -xOzf "$artifact" "${file%.tar.gz}/usr/share/licenses/tessera/$name" ;;
        *) cat "$artifact/$name" ;;
    esac | cmp -s "$root/$name" - || {
        echo "$artifact: missing or changed $name" >&2
        exit 1
    }
done < "$here/../notices.list"
