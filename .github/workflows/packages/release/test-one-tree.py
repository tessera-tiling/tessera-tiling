#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Offline release contracts. Optionally inspect a generated source archive."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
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

    def test_core_portable_payloads(self):
        import tempfile
        from unittest.mock import patch

        sys.path.insert(0, str(HERE.parent))
        self.addCleanup(sys.path.pop, 0)
        import portable

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for binary in ("tessera", "libtessera_ui_plugin_gtk.so", "libtessera_ui_plugin_qt.so"):
                (root / binary).write_bytes(b"core")
            with patch.object(portable.package, "OFFICIAL_PACKAGES", root / "absent"):
                for flavor in portable.FLAVORS:
                    dest = root / flavor
                    files = portable.stage(flavor, dest, root)
                    self.assertIn("usr/bin/tessera", files)
                    self.assertNotIn("usr/bin/tessera-layout-worker", files)
                    self.assertEqual((dest / "usr/share/licenses/tessera/LICENSE").read_bytes(),
                                     (ROOT / "LICENSE").read_bytes())

    def test_portable_step_reads_the_version_of_the_shipped_binary(self):
        import tempfile

        for shipped, code in (("9.9.9", 0), ("9.9.8", 1)):
            with self.subTest(shipped=shipped), tempfile.TemporaryDirectory() as folder:
                linux = Path(folder, ".github/workflows/packages/linux")
                linux.mkdir(parents=True)
                shutil.copy(HERE.parent / "linux/build-portable.sh", linux)
                # Like the official build, it leaves no target/release/tessera behind.
                fake = linux / "package-portable.sh"
                fake.write_text(f"""#!/usr/bin/env bash
set -e
stem=tessera-9.9.9-linux-$(uname -m)
mkdir -p "$1" "stage/$stem/usr/bin"
printf '#!/bin/sh\\necho tessera {shipped}\\n' >"stage/$stem/usr/bin/tessera"
chmod +x "stage/$stem/usr/bin/tessera"
tar -C stage -czf "$1/$stem.tar.gz" "$stem"
""")
                fake.chmod(0o755)
                run = subprocess.run(["bash", linux / "build-portable.sh"], cwd=folder, capture_output=True,
                                     env={**os.environ, "RELEASE_VERSION": "9.9.9"}, text=True)
                self.assertEqual(run.returncode, code, run.stderr)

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
