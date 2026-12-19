#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copy the Debian packages `dpkg-buildpackage` leaves in the parent directory
# (the base `tessera` package and each UI provider) of one <version> into DEST;
# debs of other versions left there are ignored. A missing package fails the
# build instead of publishing an incomplete set.
# Usage: collect-debs.sh <build-dir> <dest-dir> <version>
set -euo pipefail

if [ "$#" -ne 3 ]; then
    echo "usage: collect-debs.sh <build-dir> <dest-dir> <version>" >&2
    exit 2
fi
build_dir=$1
dest=$2
version=$3

mkdir -p "$dest"
for package in tessera tessera-ui-gtk tessera-ui-qt; do
    copied=0
    for deb in "$build_dir/${package}_${version}"[-_]*.deb; do
        if [ ! -f "$deb" ]; then
            continue
        fi
        cp "$deb" "$dest/"
        copied=1
    done
    if [ "$copied" -eq 0 ]; then
        echo "missing ${package} ${version} .deb in ${build_dir}" >&2
        exit 1
    fi
done
