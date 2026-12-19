#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Write BUILD-INFO.txt for a release leg and copy it to dist/.
# Usage: write-build-info.sh <distro-name> [key=value...]; reads RELEASE_VERSION from the
# environment. Extra key=value fields land right after `commit`. Linux legs (any distro
# that is not macos-*/windows-*) also record runner_arch and cargo_version.
set -euo pipefail

distro="${1:?usage: write-build-info.sh <distro-name> [key=value...]}"
shift
linux=1
case "${distro}" in macos-* | windows-*) linux=0 ;; esac
{
  echo "version=${RELEASE_VERSION}"
  echo "distro=${distro}"
  echo "commit=$(git rev-parse HEAD)"
  [ "${linux}" -eq 0 ] || echo "runner_arch=$(uname -m)"
  for field in "$@"; do echo "${field}"; done
  echo "built_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  [ "${linux}" -eq 0 ] || echo "cargo_version=$(cargo --version)"
  echo "rustc_version=$(rustc --version)"
} > BUILD-INFO.txt
cat BUILD-INFO.txt
mkdir -p dist
cp BUILD-INFO.txt dist/
