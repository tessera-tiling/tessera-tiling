#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Ratchet of the scheduled mutation gate: missed mutants may only shrink.

    mutants_ratchet.py check  <outcome-file>...   fail on a new mutant or a stale allow-list entry
    mutants_ratchet.py update <outcome-file>...   rewrite the allow-list from the outcomes

An outcome file is `missed.txt` or `timeout.txt` of a `cargo mutants` run (`mutants.out/`). A
mutant is keyed by file and replacement, without line and column, so edits above it do not
invalidate its entry. The allow-list is `.cargo/mutants-missed.txt`, one `<count> <key>` per line.
"""

import collections
import pathlib
import re
import sys

ALLOWLIST = pathlib.Path(".cargo/mutants-missed.txt")
HEADER = (
    "# Missed (or timed-out) mutants of the pure crates; `<count> <file>: <replacement>`.\n"
    "# The scheduled job fails on a mutant not listed here and on an entry that no longer\n"
    "# occurs: fix the test, then delete the entry. Never add an entry for a new mutant.\n"
)
LINE = re.compile(r"^(?P<file>[^:]+):\d+:\d+: (?P<what>.+)$")


def observed(paths):
    counts = collections.Counter()
    for path in paths:
        for raw in pathlib.Path(path).read_text(encoding="utf-8").splitlines():
            match = LINE.match(raw.strip())
            if match:
                counts[f"{match['file']}: {match['what']}"] += 1
    return counts


def allowed():
    counts = collections.Counter()
    if not ALLOWLIST.exists():
        return counts
    for raw in ALLOWLIST.read_text(encoding="utf-8").splitlines():
        if raw.strip() and not raw.startswith("#"):
            count, key = raw.split(" ", 1)
            counts[key] = int(count)
    return counts


def main(argv):
    if len(argv) < 3 or argv[1] not in ("check", "update"):
        print(__doc__, file=sys.stderr)
        return 2
    actual = observed(argv[2:])
    if argv[1] == "update":
        body = "".join(f"{count} {key}\n" for key, count in sorted(actual.items()))
        ALLOWLIST.write_text(HEADER + body, encoding="utf-8")
        print(f"{ALLOWLIST}: {sum(actual.values())} mutants in {len(actual)} entries")
        return 0
    baseline = allowed()
    new = [f"{key} ({count}; allowed {baseline.get(key, 0)})" for key, count in sorted(actual.items()) if count > baseline.get(key, 0)]
    stale = [f"{key} ({actual.get(key, 0)} < {count})" for key, count in sorted(baseline.items()) if actual.get(key, 0) < count]
    for title, rows in (("new missed mutants", new), ("allow-list entries to lower or delete", stale)):
        if rows:
            print(f"{title}:\n  " + "\n  ".join(rows), file=sys.stderr)
    return 1 if new or stale else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
