#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Writes RUSTFLAGS that strip the runner's workspace and Cargo home from release binaries.
# Windows runners set USERPROFILE and pass EXTRA_RUSTFLAGS for the reproducible linker flag.
set -euo pipefail
home="${CARGO_HOME:-${USERPROFILE:-$HOME}/.cargo}"
flags="--remap-path-prefix=${GITHUB_WORKSPACE}=/build/tessera --remap-path-prefix=${home}=/build/cargo"
if [ -n "${EXTRA_RUSTFLAGS:-}" ]; then
  flags="${flags} ${EXTRA_RUSTFLAGS}"
fi
echo "RUSTFLAGS=${flags}" >> "$GITHUB_ENV"
