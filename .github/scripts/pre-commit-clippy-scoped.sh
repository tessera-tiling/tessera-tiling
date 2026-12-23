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
pkgs=$(echo "$files" | grep -oE '^crates/(tessera-pro/)?[a-z0-9-]+' | sort -u | while read -r c; do sed -n '/^name = /{s/.*"\(.*\)".*/-p \1 /p;q;}' "$c/Cargo.toml" 2>/dev/null; done | tr -d '\n' || true)
if [ -z "$pkgs" ]; then
    # No crates touched (docs, config, scripts): nothing lintable changed.
    exit 0
fi
# shellcheck disable=SC2086
exec cargo clippy --locked $pkgs --all-targets -- -D warnings
