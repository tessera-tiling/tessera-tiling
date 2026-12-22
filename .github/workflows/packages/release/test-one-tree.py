#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Offline release contracts. Optionally inspect a generated source archive."""
import json
from pathlib import Path
import re
import sys
import tarfile
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ARCHIVE = Path(sys.argv.pop()) if len(sys.argv) == 2 else None


class Release(unittest.TestCase):
    def test_one_checkout_per_job(self):
        workflow = (ROOT / ".github/workflows/release.yml").read_text()
        for stale in ("PRO_REPOSITORY", "pro_sha", "pro_token", "PRO_TAG", "tessera-tiling-pro", "git -C pro"):
            self.assertFalse(stale in workflow, stale)
        for job in re.split(r"^  [\w-]+:$", workflow.split("\njobs:", 1)[1], flags=re.M):
            self.assertLessEqual(job.count("uses: actions/checkout@"), 1)

    def test_source_asset(self):
        assets = json.loads((ROOT / ".releaserc.json").read_text())["plugins"]
        pattern = "release-assets/tessera-*-core-source.tar.gz"
        self.assertIn(pattern, next(c["assets"] for name, c in
                      (p for p in assets if isinstance(p, list)) if name == "@semantic-release/github"))
        self.assertIn(pattern, (HERE / "write-checksums.sh").read_text())

    @unittest.skipUnless(ARCHIVE, "pass the generated archive to inspect it")
    def test_core_files(self):
        with tarfile.open(ARCHIVE) as archive:
            for member in archive:
                self.assertNotIn("crates/tessera-pro", member.name)
            root = ARCHIVE.name.removesuffix(".tar.gz")
            for name in ("Cargo.toml", "Cargo.lock"):
                data = archive.extractfile(f"{root}/{name}").read()
                self.assertNotIn(b"tessera-official", data)
                self.assertNotIn(b"crates/tessera-pro", data)


if __name__ == "__main__":
    unittest.main()
