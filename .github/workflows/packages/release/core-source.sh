#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Export the committed GPL recipes before applying the official licence overrides.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../../.."
version=$(python3 "$here/../release_version.py" --print-version "${RELEASE_VERSION:?}")
name=tessera-$version-core-source
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo fetch --locked
bash .github/scripts/core-only.sh "$work/$name" --metadata-only
python3 "$here/../release_version.py" "$version" --root "$work/$name"
(cd "$work/$name" && MISE_TRUSTED_CONFIG_PATHS="${MISE_TRUSTED_CONFIG_PATHS:+$MISE_TRUSTED_CONFIG_PATHS:}$PWD" cargo metadata --format-version 1 --locked --offline >"$work/metadata.json")
python3 - "$work/$name/.config/nextest.toml" "$work/metadata.json" <<'PY'
import json, re, sys, tomllib

with open(sys.argv[1], "rb") as f:
    config = tomllib.load(f)
with open(sys.argv[2]) as f:
    metadata = json.load(f)
members = set(metadata["workspace_members"])
workspace = [p for p in metadata["packages"] if p["id"] in members]
names = {"package": [p["name"] for p in workspace],
         "binary": [t["name"] for p in workspace for t in p["targets"]]}

def check(value):
    if isinstance(value, dict):
        for key, child in value.items():
            if key in ("filter", "default-filter"):
                for kind, candidates in names.items():
                    selectors = re.findall(rf"\b{kind}\s*\((/[^/]*/|[^()]*)\)", child)
                    if len(selectors) != len(re.findall(rf"\b{kind}\s*\(", child)):
                        sys.exit(f"unsupported {kind} selector: {child}")
                    for selector in selectors:
                        selector = selector.strip()
                        if selector.startswith("/") and selector.endswith("/"):
                            matched = any(re.search(selector[1:-1], name) for name in candidates)
                        elif selector.startswith("="):
                            matched = selector[1:] in candidates
                        else:
                            matched = any(selector.removeprefix("~") in name for name in candidates)
                        if not matched:
                            sys.exit(f"nextest {kind} selector matches no core target: {selector}")
            else:
                check(child)
    elif isinstance(value, list):
        for child in value:
            check(child)

check(config.get("profile", {}))
PY
mkdir -p release-assets
tar -C "$work" -czf "release-assets/$name.tar.gz" "$name"
python3 "$here/test-one-tree.py" "release-assets/$name.tar.gz"
