#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""List or run Clippy for integration programs omitted by --all-targets."""

import argparse
import json
from pathlib import Path
import re
import shlex
import subprocess


def supports(target, system):
    # Cargo exposes no OS field on a test. Only a crate-wide guard removes
    # the entire program. Item guards can leave a fallback main in place.
    source = Path(target["src_path"]).read_text(encoding="utf-8")
    guards = re.findall(
        r'^\s*#!\[cfg\(\s*(?:target_os\s*=\s*"(\w+)"|(windows|unix))\s*\)\]',
        source, re.MULTILINE,
    )
    for os_name, family in guards:
        if family == "unix":
            if system == "windows":
                return False
        elif (os_name or family) != system:
            return False
    return True


def commands(metadata, system, triple):
    for package in metadata["packages"]:
        for target in package["targets"]:
            if "test" not in target["kind"] or target["test"] or not supports(target, system):
                continue
            args = ["cargo", "clippy", "--locked", "-p", package["name"], "--test", target["name"]]
            if triple:
                args.extend(["--target", triple])
            features = target.get("required-features", [])
            if features:
                args.extend(["--features", ",".join(features)])
            yield [*args, "--", "-D", "warnings"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("system", choices=["linux", "macos", "windows"])
    parser.add_argument("--target", help="the triple of the lint before it, to share its build")
    parser.add_argument("--metadata", type=Path, help="read saved cargo metadata")
    parser.add_argument("--run", action="store_true", help="also execute each printed command")
    args = parser.parse_args()
    if args.metadata:
        metadata = json.loads(args.metadata.read_bytes())
    else:
        command = ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]
        metadata = json.loads(subprocess.check_output(command))
    for command in commands(metadata, args.system, args.target):
        print(shlex.join(command), flush=True)
        if args.run:
            subprocess.run(command, check=True)


if __name__ == "__main__":
    main()
