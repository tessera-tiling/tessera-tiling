#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Fails when the subject of a new commit is no Conventional Commit: semantic-release leaves such a
# commit out of the version and the notes. Merges are not checked. A subject cannot be changed after
# the push, so run it before the merge as well.
# Usage: commit-subjects.sh <old commit> [new commit]   e.g. commit-subjects.sh origin/beta
# RELEASED_REFS: refs whose commits were checked before, for a promotion to rc or main.
set -euo pipefail

old=${1:?usage: commit-subjects.sh <old commit> [new commit]}
new=${2:-HEAD}
# A new branch has no old commit (all zeros): then only its last commit is checked.
git cat-file -e "$old^{commit}" 2>/dev/null || old=$new^
exclude=("^$old")
for ref in ${RELEASED_REFS:-}; do
    if git rev-parse -q --verify "$ref^{commit}" >/dev/null; then exclude+=("^$ref"); fi
done
# Merged before this check existed; they can go once `beta` on GitHub has them.
known='9d4b56e9f317b0b710989c9376f10f0c9a9906f2|c1da6d82f79c65b53c5139fcbcdb7a31f16f84a3|afcbdc07c991fc26db91d993a719150f5df18494|759303156b17c82f0925519058afba509dc34cf8'
commits=$(git log --no-merges --format='%H %s' "$new" "${exclude[@]}")
wrong=$(grep -vE '^[0-9a-f]+ (feat|fix|perf|refactor|docs|test|chore|ci|build|style|revert)(\([^)]+\))?!?: .' <<<"$commits" |
    grep -vE "^($known) |^$" || true)
echo "checked $(grep -c . <<<"$commits" || true) commits"
[ -z "$wrong" ] || {
    printf 'not a Conventional Commit:\n%s\n' "$wrong" >&2
    exit 1
}
