#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Say on the release page how the macOS files are signed, from the build record of these files.

Usage: macos-text.py <BUILD-INFO.txt of the macOS build> [release configuration]
Replaces @MACOS_SIGNATURE@ in the configuration of semantic-release (default: .releaserc.json).
"""
import json
import re
import sys
from pathlib import Path

MARK = "@MACOS_SIGNATURE@"
AGAIN = "remove Tessera from the list of its permission in System Settings > Privacy & Security, then add it again."
BLOCKED = "macOS blocks the first start: open System Settings > Privacy & Security and click Open Anyway."
TEXT = {
    ("developer-id", "true"): "The macOS build has a Developer ID signature and is notarized by Apple. "
    f"If you used a version with another signature, do this one time: {AGAIN}",
    ("developer-id", "false"): f"The macOS build has a Developer ID signature, but it is not notarized by Apple. {BLOCKED} "
    f"If you used a version with another signature, do this one time: {AGAIN}",
    ("adhoc", "false"): f"The macOS build has an ad-hoc signature (no Developer ID) and is not notarized. {BLOCKED} "
    f"The signature changes with each version, so do this after each update: {AGAIN}",
}


def text(record):
    facts = dict(re.findall(r"^(signing|notarized)=(.*)$", record, re.M))
    return TEXT[facts["signing"], facts["notarized"]]


def main():
    record, config = Path(sys.argv[1]), Path((sys.argv + [".releaserc.json"])[2])
    before = config.read_text()
    if before.count(MARK) != 1:
        sys.exit(f"{config} does not hold {MARK} exactly one time")
    sentence = text(record.read_text())
    config.write_text(before.replace(MARK, json.dumps(sentence, ensure_ascii=False)[1:-1]))
    json.loads(config.read_text())
    print(sentence)


if __name__ == "__main__":
    main()
