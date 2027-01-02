#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Say on the release page that the macOS files are there and how they are signed.

Usage: macos-text.py <version> <build record of the macOS files> <text of the release page>
Fills the two places that `releaseBodyTemplate` marks with <!-- macos-... -->. A second run gives the same text.
"""
import re
import sys
from pathlib import Path

URL = "https://github.com/tessera-tiling/tessera-tiling/releases/download"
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
SUMS = "`SHA256SUMS-macos` lists the SHA-256 of the macOS files."


def fill(body, version, record):
    facts = dict(re.findall(r"^(signing|notarized)=(.*)$", record, re.M))
    stem = f"{URL}/{version}/tessera-{version}-macos-universal"
    for name, text in (
        ("files", f"[DMG]({stem}.dmg) · [zip]({stem}.zip)"),
        ("signature", f"{TEXT[facts['signing'], facts['notarized']]} {SUMS}"),
    ):
        place = rf"(<!-- macos-{name} -->).*?(<!-- /macos-{name} -->)"
        body, count = re.subn(place, lambda found, text=text: found[1] + text + found[2], body, flags=re.S)
        if count != 1:
            sys.exit(f"the release page has {count} places for macos-{name}")
    return body


if __name__ == "__main__":
    version, record, page = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    page.write_text(fill(page.read_text(), version, record.read_text()))
