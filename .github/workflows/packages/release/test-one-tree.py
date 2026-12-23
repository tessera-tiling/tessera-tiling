#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Offline release contracts. Optionally inspect a generated source archive."""
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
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

    def assert_notices(self, folder):
        for name in ("THIRD_PARTY_LICENSES.txt", "LICENSE-EXCEPTION.md"):
            self.assertEqual((folder / name).read_bytes(), (ROOT / name).read_bytes())

    def test_native_recipes(self):
        self.assertIn(b"LICENSE-EXCEPTION.md", (ROOT / "THIRD_PARTY_LICENSES.txt").read_bytes())
        for path in ("debian/rules", "rpm/tessera-source.spec"):
            with self.subTest(recipe=path):
                self.assertIn("notices.list", (HERE.parent / path).read_text())
        self.assertIn("package.py", (HERE.parent / "arch/PKGBUILD.worktree").read_text())
        self.assertIn("payload/usr/. /app/", next((HERE.parent / "flatpak").glob("*.yml")).read_text())

    def test_app_resources(self):
        with tempfile.TemporaryDirectory() as folder:
            resources = Path(folder) / "Contents/Resources"
            resources.mkdir(parents=True)
            subprocess.run(["bash", "-ec", """
                script_dir=$1
                . "$script_dir/bundle-common.sh"
                plutil() { :; }
                bundle_install_metadata "$2" 1.0.0
            """, "bundle", HERE.parent / "macos", folder], check=True)
            self.assert_notices(resources)

    def test_portable_payloads(self):
        from unittest.mock import patch

        sys.path.insert(0, str(HERE.parent))
        self.addCleanup(sys.path.pop, 0)
        import portable

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for binary in ("tessera", "libtessera_ui_plugin_gtk.so", "libtessera_ui_plugin_qt.so"):
                (root / binary).write_bytes(b"core")
            for binary in ("tessera-official", "tessera-layout-worker"):
                (root / binary).write_bytes(b"official")
            for official in (False, True):
                settings = portable.package.OFFICIAL_PACKAGES if official else root / "absent"
                if official and not settings.exists():
                    continue  # Exported core sources have no official edition.
                with patch.object(portable.package, "OFFICIAL_PACKAGES", settings):
                    for flavor in portable.FLAVORS:
                        with self.subTest(official=official, flavor=flavor):
                            dest = root / str(official) / flavor
                            files = portable.stage(flavor, dest, root)
                            self.assertIn("usr/bin/tessera", files)
                            self.assertEqual("usr/bin/tessera-layout-worker" in files, official)
                            licenses = dest / "usr/share/licenses/tessera"
                            expected = ROOT / ("crates/tessera-pro/EULA.txt" if official else "LICENSE")
                            self.assertEqual((licenses / "LICENSE").read_bytes(), expected.read_bytes())
                            self.assert_notices(licenses)
                            if flavor == "tarball":
                                subprocess.run(["bash", "-ec", """
                                    . "$1"
                                    cd "$2"
                                    pkgdir=$PWD/out
                                    pkgname=tessera-tiling-bin
                                    _license
                                """, "arch", HERE.parent / "arch/PKGBUILD.bin", dest], check=True)
                                self.assert_notices(dest / "out/usr/share/licenses/tessera-tiling-bin")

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
