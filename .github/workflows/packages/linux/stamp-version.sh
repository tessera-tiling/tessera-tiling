#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Synchronize Cargo.toml to the authoritative version".
set -euo pipefail
test -n "${RELEASE_VERSION}"
# The script rewrites Cargo.toml (package version and the internal path
# dependencies), Cargo.lock (--locked rejects a stale lock) and the
# distro metadata, and fails when a pattern does not match or a crate
# manifest stops inheriting version.workspace.
python3 .github/workflows/packages/release_version.py "${RELEASE_VERSION}"
# A prerelease (0.1.0-alpha.1) is 0.1.0_alpha.1 for pacman and 0.1.0~alpha.1 for Debian and RPM.
pkgver=${RELEASE_VERSION//-/_}
tilde='~' # a variable: bash 3.2 keeps the backslash of an escaped \~ in the replacement
native=${RELEASE_VERSION//-/$tilde}
grep -qx "pkgver=${pkgver}" .github/workflows/packages/arch/PKGBUILD.worktree
grep -qx "pkgver=${pkgver}" .github/workflows/packages/arch/PKGBUILD.bin
grep -q "^Version: *${native}$" .github/workflows/packages/rpm/tessera-source.spec
grep -q "^tessera (${native}-" .github/workflows/packages/debian/changelog
grep -q "<release version=\"${RELEASE_VERSION}\"" crates/tessera-app/data/app.tesseratiling.Tessera.metainfo.xml
echo "synchronized version ${RELEASE_VERSION}"
