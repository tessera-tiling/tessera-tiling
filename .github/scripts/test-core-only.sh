#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# core-only.sh on a tiny workspace: a test that is UNRUN (exit 3) must hide neither a broken test nor cargo deny.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tree=$tmp/tree
mkdir -p "$tmp/bin" "$tree/.github/scripts" "$tree/crates/core/tests" "$tree/crates/tessera-pro/x/src"
mkdir -p "$tree/.config"
cat >"$tree/.config/nextest.toml" <<'TOML'
[[profile.default.overrides]]
filter = 'package(/^tessera-pro-preview$/) and binary(/^(gtk_session_row|agents_geometry)$/)'

[[profile.default.overrides]]
filter = 'package(/^core-probe$/)'
TOML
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
printf '#!/bin/sh\necho "$1 $2" >>"%s"\n[ "$1" = deny ] && exec echo "deny ran"\nexec "%s" "$@"\n' "$tmp/calls" "$(command -v cargo)" >"$tmp/bin/cargo"
# Like a python3 of mise: it refuses to start in a folder whose tools are not trusted.
# shellcheck disable=SC2016 # the wrapper expands them
printf '#!/bin/sh\ncase ":$MISE_TRUSTED_CONFIG_PATHS:" in *":$(pwd -P):"*) ;; *) echo "$(pwd -P) is not trusted" >&2; exit 1 ;; esac\nexec "%s" "$@"\n' "$(command -v python3)" >"$tmp/bin/python3"
chmod +x "$tmp/bin/cargo" "$tmp/bin/python3"
# Colour codes would stand inside the text that is searched below.
export PATH="$tmp/bin:$PATH" CARGO_TARGET_DIR="$tmp/target" NEXTEST_TEST_THREADS=1 CARGO_TERM_COLOR=never
(cd "$tree" && cargo generate-lockfile --offline -q)
: >"$tmp/calls"
status=0
bash "$tree/.github/scripts/core-only.sh" "$tmp/copy" >"$tmp/log" 2>&1 || status=$?
if [ "$status" -ne 100 ] || ! grep -q '3 tests run' "$tmp/log" || ! grep -q '^deny ran$' "$tmp/log"; then
    cat "$tmp/log"
    echo "test-core-only: status $status; want 100, 3 tests run and cargo deny" >&2
    exit 1
fi
# Without the crates of the lock, the offline step takes older ones and reports a lock drift.
if [ "$(head -1 "$tmp/calls")" != "fetch --locked" ]; then
    cat "$tmp/calls"
    echo "test-core-only: want the crates of the lock before anything else" >&2
    exit 1
fi
# A build slot can keep the .git of an older tree: the archive of that commit is not the code of this folder.
g() { git -C "$tree" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false -c core.hooksPath=/dev/null "$@" >/dev/null; }
g init -q
g add -A
g commit -q -m old
touch "$tree/untracked"
if ! bash "$tree/.github/scripts/core-only.sh" "$tmp/same" --metadata-only >"$tmp/log" 2>&1; then
    cat "$tmp/log"
    echo "test-core-only: a tree equal to its commit must pass" >&2
    exit 1
fi
echo '// newer' >>"$tree/crates/core/lib.rs"
if bash "$tree/.github/scripts/core-only.sh" "$tmp/stale" --metadata-only >"$tmp/log" 2>&1 || ! grep -q 'differ from HEAD' "$tmp/log"; then
    cat "$tmp/log"
    echo "test-core-only: want a refusal when the files differ from HEAD" >&2
    exit 1
fi
