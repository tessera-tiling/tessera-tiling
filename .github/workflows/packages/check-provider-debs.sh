#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Check that each UI provider .deb in a build directory pins the base package
# (`tessera (= <version>)` in its Depends), and that each one exists.
# Usage: check-provider-debs.sh <build-dir>
set -euo pipefail

if [ "$#" -ne 1 ]; then
    echo "usage: check-provider-debs.sh <build-dir>" >&2
    exit 2
fi
build_dir=$1

for provider in tessera-ui-gtk tessera-ui-qt; do
    found=$(find "$build_dir" -maxdepth 1 -name "${provider}_*.deb")
    if [ -z "$found" ] || [ "$(printf '%s\n' "$found" | wc -l)" -ne 1 ]; then
        echo "expected exactly one ${provider} .deb in ${build_dir}" >&2
        exit 1
    fi
    package=$found
    if ! dpkg-deb -f "$package" Depends | grep -F 'tessera (= ' >/dev/null; then
        echo "${provider} must pin tessera (= <version>) in Depends: ${package}" >&2
        exit 1
    fi
done
