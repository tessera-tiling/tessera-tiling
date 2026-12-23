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


class PackageNotices(unittest.TestCase):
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
        import shutil
        import subprocess
        import tempfile

        with tempfile.TemporaryDirectory() as folder:
            tree = Path(folder)
            scripts = tree / ".github/workflows/packages/macos"
            shutil.copytree(HERE.parent / "macos", scripts)
            shutil.copyfile(HERE.parent / "notices.list", scripts.parent / "notices.list")
            for name in ("LICENSE", "THIRD_PARTY_LICENSES.txt", "LICENSE-EXCEPTION.md"):
                (tree / name).symlink_to(ROOT / name)
            for edition in ("core", "official"):
                if edition == "official":
                    if not (ROOT / "crates/tessera-pro/packaging.env").exists():
                        continue
                    (tree / "crates").symlink_to(ROOT / "crates")
                app = tree / edition / "Tessera.app"
                resources = app / "Contents/Resources"
                resources.mkdir(parents=True)
                subprocess.run(["bash", "-ec", """
                    script_dir=$1
                    . "$script_dir/bundle-common.sh"
                    bundle_settings
                    test "$edition" = "$3"
                    plutil() { :; }
                    bundle_install_metadata "$2" 1.0.0
                """, "bundle", scripts, app, edition], check=True)
                self.assert_notices(resources)
                self.check_archive(tree / "tessera-1-macos-universal.zip", resources,
                                   "Tessera.app/Contents/Resources")

    def check_archive(self, archive, folder, prefix):
        import zipfile

        for complete in (True, False):
            with zipfile.ZipFile(archive, "w") as output:
                output.write(folder / "THIRD_PARTY_LICENSES.txt", f"{prefix}/THIRD_PARTY_LICENSES.txt")
                if complete:
                    output.write(folder / "LICENSE-EXCEPTION.md", f"{prefix}/LICENSE-EXCEPTION.md")
            self.check_result(archive, complete)

    def check_result(self, archive, complete):
        import subprocess

        run = subprocess.run(["bash", HERE / "check-notices.sh", archive], capture_output=True)
        self.assertEqual(run.returncode == 0, complete, run.stderr)
        if not complete:
            self.assertIn(b"LICENSE-EXCEPTION.md", run.stderr)

    def test_windows_archive_check(self):
        import tempfile

        with tempfile.TemporaryDirectory() as folder:
            archive = Path(folder) / "tessera-1-windows-x86_64.zip"
            self.check_archive(archive, ROOT, archive.stem)

    def test_portable_notices(self):
        import subprocess
        import tempfile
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
                            portable.stage(flavor, dest, root)
                            licenses = dest / "usr/share/licenses/tessera"
                            self.assert_notices(licenses)
                            if flavor == "tarball":
                                subprocess.run(["bash", "-ec", """
                                    . "$1"
                                    cd "$2"
                                    pkgdir=$PWD/../out
                                    pkgname=tessera-tiling-bin
                                    _license
                                """, "arch", HERE.parent / "arch/PKGBUILD.bin", dest], check=True)
                                self.assert_notices(dest.parent / "out/usr/share/licenses/tessera-tiling-bin")
                                stem = "tessera-1-linux-x86_64"
                                archive = root / f"{stem}.tar.gz"
                                portable.tarball(dest, stem, archive)
                                self.check_result(archive, True)
                                (licenses / "LICENSE-EXCEPTION.md").unlink()
                                portable.tarball(dest, stem, archive)
                                self.check_result(archive, False)


if __name__ == "__main__":
    unittest.main()
