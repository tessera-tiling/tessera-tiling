#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Scoped pre-commit clippy: lint only crates touched by staged changes
# instead of the full workspace (which takes minutes).
# Mapping: crates/<name>/... -> -p <name> (the name in its manifest).
# Workspace-root Cargo.toml/Cargo.lock (or anything unmappable) -> full suite.
set -euo pipefail
files=$(git diff --cached --name-only --diff-filter=ACM)
if echo "$files" | grep -E '^(Cargo\.toml|Cargo\.lock)$' >/dev/null; then
    exec cargo clippy --workspace --all-targets --locked -- -D warnings
fi
dirs=$(printf '%s\n' "$files" | awk -F/ '$1 == "crates" && NF >= 3 { if ($2 == "tessera-pro") { if (NF >= 4) print $1 "/" $2 "/" $3 } else print $1 "/" $2 }' | sort -u)
pkgs=
for c in $dirs; do
    [ -f "$c/Cargo.toml" ] || exec cargo clippy --workspace --all-targets --locked -- -D warnings
    pkg=$(sed -n '/^name = /{s/.*"\(.*\)".*/\1/p;q;}' "$c/Cargo.toml")
    [ -n "$pkg" ] || exec cargo clippy --workspace --all-targets --locked -- -D warnings
    pkgs="$pkgs -p $pkg"
done
if [ -z "$pkgs" ]; then
    # No crates touched (docs, config, scripts): nothing lintable changed.
    exit 0
fi
# shellcheck disable=SC2086
exec cargo clippy --locked $pkgs --all-targets -- -D warnings
