#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# core-only.sh on a tiny workspace: a test that is UNRUN (exit 3) must hide neither a broken test nor cargo deny.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tree=$tmp/tree
mkdir -p "$tmp/bin" "$tree/.github/scripts" "$tree/crates/core/tests" "$tree/crates/tessera-pro/x/src"
cp "$here/core-only.sh" "$tree/.github/scripts/"
printf '[workspace]\nresolver = "3"\nmembers = [\n  "crates/core",\n  "crates/tessera-pro/x",\n]\n' >"$tree/Cargo.toml"
printf '[package]\nname = "core-probe"\nedition = "2024"\n[lib]\npath = "lib.rs"\n' >"$tree/crates/core/Cargo.toml"
printf '[package]\nname = "pro-probe"\nedition = "2024"\n' >"$tree/crates/tessera-pro/x/Cargo.toml"
touch "$tree/crates/core/lib.rs" "$tree/crates/tessera-pro/x/src/lib.rs"
cat >"$tree/crates/core/tests/t.rs" <<'RUST'
#[test]
fn a_unrun() {
    println!("UNRUN: no session");
    std::process::exit(3)
}
#[test]
fn b_broken() {
    std::thread::sleep(std::time::Duration::from_secs(2));
    panic!()
}
#[test]
fn c_broken() {
    panic!()
}
RUST
# The real cargo, but cargo deny reads no advisories from the network here.
# shellcheck disable=SC2016 # the wrapper expands them
printf '#!/bin/sh\n[ "$1" = deny ] && exec echo "deny ran"\nexec "%s" "$@"\n' "$(command -v cargo)" >"$tmp/bin/cargo"
chmod +x "$tmp/bin/cargo"
# Colour codes would stand inside the text that is searched below.
export PATH="$tmp/bin:$PATH" CARGO_TARGET_DIR="$tmp/target" NEXTEST_TEST_THREADS=1 CARGO_TERM_COLOR=never
(cd "$tree" && cargo generate-lockfile --offline -q)
status=0
bash "$tree/.github/scripts/core-only.sh" "$tmp/copy" >"$tmp/log" 2>&1 || status=$?
if [ "$status" -ne 100 ] || ! grep -q '3 tests run' "$tmp/log" || ! grep -q '^deny ran$' "$tmp/log"; then
    cat "$tmp/log"
    echo "test-core-only: status $status; want 100, 3 tests run and cargo deny" >&2
    exit 1
fi
