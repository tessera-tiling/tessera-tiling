#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""write-checksums.sh names deb and rpm files the way GitHub serves them (`~` becomes `.`).

Run: python3 .github/workflows/packages/release/test_write_checksums.py
"""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "write-checksums.sh"


class WriteChecksums(unittest.TestCase):
    def test_tilde_is_renamed_and_manifest_verifies_by_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            art = root / "artifacts" / "linux"
            art.mkdir(parents=True)
            (art / "tessera_1.0.0~alpha.1-1_amd64.deb").write_text("deb")
            (art / "tessera-1.0.0~alpha.1-1.fc43.x86_64.rpm").write_text("rpm")
            (art / "tessera-1.0.0-alpha.1-linux-x86_64.tar.gz").write_text("tgz")
            env = {**os.environ, "RUNNER_TEMP": str(root)}
            subprocess.run(["bash", str(SCRIPT)], cwd=root, env=env, check=True, capture_output=True)
            manifest = (root / "SHA256SUMS").read_text()
            self.assertNotIn("~", manifest)
            self.assertIn("tessera_1.0.0.alpha.1-1_amd64.deb", manifest)
            self.assertTrue((art / "tessera-1.0.0.alpha.1-1.fc43.x86_64.rpm").exists())
            self.assertFalse((art / "tessera_1.0.0~alpha.1-1_amd64.deb").exists())
            subprocess.run(
                ["shasum", "-a", "256", "-c", str(root / "SHA256SUMS")], cwd=art, check=True, capture_output=True
            )


if __name__ == "__main__":
    unittest.main()
