#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Scoped pre-commit test: run tests only for crates touched by staged changes
# instead of the full workspace suite (which takes 10+ minutes).
# Mapping: crates/<name>/... -> -p <name> (the name in its manifest).
# Workspace-root Cargo.toml/Cargo.lock (or anything unmappable) -> full suite.
# Tier 3 runs the hermetic unit, contract and integration tests for the staged crates.
set -euo pipefail
files=$(git diff --cached --name-only --diff-filter=ACM)
if grep -qE '^(Cargo\.toml|Cargo\.lock)$' <<<"$files"; then
    exec cargo nextest run --profile tier3 --workspace --all-targets --locked
fi
dirs=$(printf '%s\n' "$files" | awk -F/ '$1 == "crates" && NF >= 3 { if ($2 == "tessera-pro") { if (NF >= 4) print $1 "/" $2 "/" $3 } else print $1 "/" $2 }' | sort -u)
pkgs=
for c in $dirs; do
    [ -f "$c/Cargo.toml" ] || exec cargo nextest run --profile tier3 --workspace --all-targets --locked
    pkg=$(sed -n '/^name = /{s/.*"\(.*\)".*/\1/p;q;}' "$c/Cargo.toml")
    [ -n "$pkg" ] || exec cargo nextest run --profile tier3 --workspace --all-targets --locked
    pkgs="$pkgs -p $pkg"
done
if [ -z "$pkgs" ]; then
    # No crates touched (docs, config, scripts): nothing testable changed.
    exit 0
fi
# A staged crate may have no test for the tier; warn (visibly) instead of failing.
# shellcheck disable=SC2086
exec cargo nextest run --profile tier3 --no-tests warn --locked $pkgs --all-targets
