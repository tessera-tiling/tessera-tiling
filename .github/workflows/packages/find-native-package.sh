#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Print the base Tessera native package in a build directory. The UI provider
# packages (tessera-tiling-ui-*) and debug packages share the `tessera-` prefix, so the
# base package is the single match of the version-digit pattern; zero or several
# matches fail the build instead of picking one by directory order.
# Usage: find-native-package.sh deb|rpm|pacman <dir>
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: find-native-package.sh deb|rpm|pacman <dir>" >&2
    exit 2
fi
kind=$1
dir=$2
case "$kind" in
deb)
    matches=$(find "$dir" -maxdepth 1 -name 'tessera_[0-9]*.deb')
    ;;
rpm)
    matches=$(find "$dir" -name 'tessera-[0-9]*.rpm')
    ;;
pacman)
    matches=$(find "$dir" -maxdepth 1 -name 'tessera-tiling-[0-9]*.pkg.tar.*')
    ;;
*)
    echo "unknown package kind: ${kind}" >&2
    exit 2
    ;;
esac

count=$(printf '%s' "$matches" | grep -c . || true)
if [ "$count" -ne 1 ]; then
    echo "expected one base ${kind} package in ${dir}, found ${count}:" >&2
    printf '%s\n' "$matches" >&2
    exit 1
fi
printf '%s\n' "$matches"
