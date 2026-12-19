#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs the toolchain named by rust-toolchain.toml (its only definition) with a rustup-init
# pinned by version and sha256 per architecture. Run from the directory holding rust-toolchain.toml;
# honours RUSTUP_HOME and CARGO_HOME. Exit 3: architecture without a pinned rustup-init.
set -eu

# Bump together with both sums below (…/rustup/archive/<version>/<target>/rustup-init.sha256).
RUSTUP_VERSION=1.29.3

case "$(uname -m)" in
x86_64) target=x86_64-unknown-linux-gnu sum=b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55 ;;
aarch64) target=aarch64-unknown-linux-gnu sum=9f608c142e0e38a78957d0661ba1dfaf0b6fb37184cfaa4b9a0aa57af6184282 ;;
*) echo "install-rust: no pinned rustup-init for $(uname -m)" >&2; exit 3 ;;
esac

channel="$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "${1:-rust-toolchain.toml}")"
[ -n "$channel" ] || { echo "install-rust: no channel in rust-toolchain.toml" >&2; exit 1; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -sSfo "$tmp/rustup-init" "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/${target}/rustup-init"
echo "$sum  $tmp/rustup-init" | sha256sum -c -
chmod +x "$tmp/rustup-init"
"$tmp/rustup-init" -y --profile minimal --default-toolchain "$channel" --component rustfmt,clippy --no-modify-path
