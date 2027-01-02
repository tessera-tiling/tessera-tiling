#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/../.."
dest=${1:?new output directory required}
mkdir "$dest"
if [[ -e .git ]] && git rev-parse --verify -q HEAD >/dev/null; then
    # The archive holds HEAD: with other files here it would test code that nobody submitted.
    git diff --quiet HEAD -- || { echo "core-only: the files here differ from HEAD $(git rev-parse HEAD)" >&2; exit 1; }
    git archive HEAD -- . ':(exclude)crates/tessera-pro' | tar xf - -C "$dest"
else
    # Batch submissions are source snapshots without repository metadata.
    tar --exclude='./crates/tessera-pro' --exclude='./.git' --exclude='./wiki' --exclude='./target' --exclude='./.vmsnap' -cf - . | tar xf - -C "$dest"
fi
test ! -e "$dest/crates/tessera-pro"
# mise refuses the tools of a folder it does not know: trust this copy and its source, for this process only.
MISE_TRUSTED_CONFIG_PATHS=${MISE_TRUSTED_CONFIG_PATHS:+$MISE_TRUSTED_CONFIG_PATHS:}$(pwd -P):$(cd "$dest" && pwd -P)
export MISE_TRUSTED_CONFIG_PATHS
python3 - "$dest" <<'PY'
import pathlib, re, sys
p = pathlib.Path(sys.argv[1]) / "Cargo.toml"
s = p.read_text()
# Each line that names the folder is about it alone: a member, the exclusion or a workspace dependency.
s = "".join(line for line in s.splitlines(keepends=True) if "crates/tessera-pro" not in line)
p.write_text(s)
p = pathlib.Path(sys.argv[1]) / ".config/nextest.toml"
if p.exists():
    sections = re.split(r"(?=^\[)", p.read_text(), flags=re.MULTILINE)
    p.write_text("".join(section for section in sections if not (
        section.startswith("[[profile.default.overrides]]")
        and "package(/^tessera-pro-preview$/)" in section
    )))
PY
# The offline step below resolves with the crates on this computer: without those of the lock it takes older ones.
cargo fetch --locked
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
    cargo deny --locked check
    cargo build --locked
    # Without --no-fail-fast an UNRUN test (exit 3) stops the run, and the gate counts that as no failure.
    cargo nextest run --locked --workspace --no-fail-fast
fi
