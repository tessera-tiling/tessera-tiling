#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/../.."
dest=${1:?new output directory required}
mkdir "$dest"
if [[ -e .git ]] && git rev-parse --verify -q HEAD >/dev/null; then
    git archive HEAD -- . ':(exclude)crates/tessera-pro' | tar xf - -C "$dest"
else
    # Batch submissions are source snapshots without repository metadata.
    tar --exclude='./crates/tessera-pro' --exclude='./.git' --exclude='./wiki' --exclude='./target' --exclude='./.vmsnap' -cf - . | tar xf - -C "$dest"
fi
test ! -e "$dest/crates/tessera-pro"
python3 - "$dest" <<'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1]) / "Cargo.toml"
s = p.read_text()
pattern = ', "crates/tessera-pro/tessera-*"'
assert s.count(pattern) == 1
s = s.replace(pattern, "")
# Unused workspace dependencies survive lock pruning. Drop their absent paths too.
s = "".join(line for line in s.splitlines(keepends=True)
            if 'path = "crates/tessera-pro' not in line)
assert "crates/tessera-pro" not in s
p.write_text(s)
PY
(
    cd "$dest"
    cargo metadata --offline --format-version 1 >/dev/null
    cargo metadata --locked --format-version 1 >/dev/null
)
python3 - "$dest" <<'PY'
import pathlib, sys, tomllib
def versions(p):
    return {(v["name"], v["version"], v.get("source")) for v in tomllib.loads(p.read_text())["package"]}
extra = versions(pathlib.Path(sys.argv[1]) / "Cargo.lock") - versions(pathlib.Path("Cargo.lock"))
if extra:
    sys.exit(f"lock drift: {extra}")
PY
cd "$dest"
if [[ ${2:-} != --metadata-only ]]; then
    cargo build --locked
    cargo nextest run --locked --workspace
    cargo deny --locked check
fi
