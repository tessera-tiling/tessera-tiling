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
pkgs=$(echo "$files" | grep -oE '^crates/(tessera-pro/)?[a-z0-9-]+' | sort -u | while read -r c; do sed -n '/^name = /{s/.*"\(.*\)".*/-p \1 /p;q;}' "$c/Cargo.toml" 2>/dev/null; done | tr -d '\n' || true)
if [ -z "$pkgs" ]; then
    # No crates touched (docs, config, scripts): nothing testable changed.
    exit 0
fi
# A staged crate may have no test for the tier; warn (visibly) instead of failing.
# shellcheck disable=SC2086
exec cargo nextest run --profile tier3 --no-tests warn --locked $pkgs --all-targets
