#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""package.sh carries the pinned Windows App Runtime: the .zip holds every listed file and comes
out byte-identical on a rerun, a nupkg or licence whose sha256 differs from the pin is refused,
and the .msi recipe lists the same files as runtime.lock. Without crates/tessera-pro/packaging.env it packages the
core build (GPL LICENSE, root notices, no worker); with it, the official one (its licence, its
notices, the worker).

Run: python3 .github/workflows/packages/windows/test_package.py
"""

import hashlib
import io
import os
import shutil
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
STEM = "tessera-0.0.0-windows-x86_64"
EXES = ("tessera.exe", "tessera-gui.exe")
WORKER = "tessera-layout-worker.exe"
RUNTIME_FILES = (
    "Microsoft.WindowsAppRuntime.dll",
    "af-ZA/Microsoft.ui.xaml.dll.mui",
    "Microsoft.UI.Xaml/Assets/NoiseAsset_256x256_PNG.png",
)


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def zip_of(entries) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as zf:
        for name, data in entries:
            zf.writestr(name, data)
    return buf.getvalue()


class PackageScript(unittest.TestCase):
    """Runs package.sh on prebuilt fake executables and a local fake runtime nupkg."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        # A fake public checkout holding only package.sh and the core licence files.
        self.root = self.dir / "tree"
        script = self.root / ".github/workflows/packages/windows/package.sh"
        script.parent.mkdir(parents=True)
        shutil.copyfile(HERE / "package.sh", script)
        (self.root / "LICENSE").write_text("GPL core licence")
        (self.root / "THIRD_PARTY_LICENSES.txt").write_text("workspace notices")
        (self.root / "LICENSE-EXCEPTION.md").write_bytes(b"fixture\r\n")
        manifest = HERE.parent / "notices.list"
        shutil.copyfile(manifest, script.parent.parent / manifest.name)
        self.bin = self.dir / "bin"
        self.bin.mkdir()
        for exe in EXES:
            (self.bin / exe).write_text(exe)
        msix = zip_of((name, name.encode()) for name in RUNTIME_FILES)
        licence = b"license text"
        nupkg = zip_of(
            [
                ("license.txt", licence),
                ("NOTICE.txt", b"notice text"),
                ("tools/MSIX/win10-x64/Microsoft.WindowsAppRuntime.2.msix", msix),
            ]
        )
        self.nupkg = self.dir / "runtime.nupkg"
        self.nupkg.write_bytes(nupkg)
        self.nupkg_sha, self.licence_sha = sha256(nupkg), sha256(licence)

    def make_official(self):
        """Nested official package and the worker beside the executables."""
        pro = self.root / "crates/tessera-pro"
        pro.mkdir(parents=True)
        # The real build descriptor names the licence. The copy of the core has none.
        descriptor = Path(__file__).resolve().parents[4] / "crates/tessera-pro/packaging.env"
        licence = "TESSERA_OFFICIAL_LICENSE=crates/tessera-pro/EULA.txt"
        if descriptor.exists():
            lines = descriptor.read_text(encoding="utf-8").splitlines()
            (licence,) = (each for each in lines if each.startswith("TESSERA_OFFICIAL_LICENSE="))
        (pro / "packaging.env").write_text(
            "TESSERA_OFFICIAL_PACKAGE=example-official\n"
            "TESSERA_WORKER_PACKAGE=example-worker\n"
            f"{licence}\n"
            "TESSERA_OFFICIAL_SPDX=LicenseRef-Tessera-EULA\n"
        )
        (pro / "LICENSE").write_text("licence of the source")
        (pro / "EULA.txt").write_text("Tessera EULA")
        (pro / "THIRD_PARTY_LICENSES.txt").write_text("Pro notices")
        (self.bin / WORKER).write_text(WORKER)

    def lock(self, nupkg_sha: str, licence_sha: str) -> Path:
        lines = [
            "package Fake",
            "version 1.0.0",
            f"nupkg_sha256 {nupkg_sha}",
            f"license_sha256 {licence_sha}",
            f"notice_sha256 {sha256(b'notice text')}",
            "msix tools/MSIX/win10-{arch}/Microsoft.WindowsAppRuntime.2.msix",
            *(f"file {name}" for name in RUNTIME_FILES),
        ]
        path = self.dir / "runtime.lock"
        path.write_text("\n".join(lines) + "\n")
        return path

    def package(self, lock: Path, out: str) -> subprocess.CompletedProcess:
        env = {
            **os.environ,
            "BIN_DIR": str(self.bin),
            "VERSION": "0.0.0",
            "WITH_MSI": "0",
            "SOURCE_DATE_EPOCH": "1700000000",
            "RUNTIME_LOCK": str(lock),
            "RUNTIME_NUPKG": str(self.nupkg),
        }
        return subprocess.run(
            ["bash", str(self.root / ".github/workflows/packages/windows/package.sh"), str(self.dir / out)],
            env=env,
            capture_output=True,
            text=True,
        )

    def zip_path(self, out: str) -> Path:
        return self.dir / out / f"{STEM}.zip"

    def test_zip_holds_every_listed_file_and_is_identical_across_runs(self):
        lock = self.lock(self.nupkg_sha, self.licence_sha)
        for out in ("first", "second"):
            run = self.package(lock, out)
            self.assertEqual(run.returncode, 0, run.stderr)
        first = self.zip_path("first").read_bytes()
        self.assertEqual(first, self.zip_path("second").read_bytes())
        with zipfile.ZipFile(io.BytesIO(first)) as zf:
            names = set(zf.namelist())
        for name in (*RUNTIME_FILES, *EXES):
            self.assertIn(f"{STEM}/{name}", names)

    def test_refuses_a_nupkg_or_licence_with_another_sha256(self):
        other = "0" * 64
        for nupkg_sha, licence_sha, what in (
            (other, self.licence_sha, "nupkg"),
            (self.nupkg_sha, other, "licence"),
        ):
            with self.subTest(what):
                run = self.package(self.lock(nupkg_sha, licence_sha), what)
                self.assertNotEqual(run.returncode, 0, f"a different {what} sha256 was accepted")
                self.assertIn("sha256", run.stderr)
                self.assertFalse(self.zip_path(what).exists(), f"a zip came out for a bad {what}")
    def test_zip_carries_the_verified_runtime_notice(self):
        lock = self.lock(self.nupkg_sha, self.licence_sha)
        run = self.package(lock, "notice")
        self.assertEqual(run.returncode, 0, run.stderr)
        with zipfile.ZipFile(self.zip_path("notice")) as zf:
            self.assertEqual(
                zf.read(f"{STEM}/WindowsAppRuntime-LICENSE.txt"),
                b"license text",
            )

    def shipped(self, out):
        run = self.package(self.lock(self.nupkg_sha, self.licence_sha), out)
        self.assertEqual(run.returncode, 0, run.stderr)
        with zipfile.ZipFile(self.zip_path(out)) as zf:
            return {name.removeprefix(f"{STEM}/"): zf.read(name) for name in zf.namelist()}

    def test_core_build_ships_the_gpl_licence_and_no_worker(self):
        files = self.shipped("core")
        self.assertEqual(files["LICENSE"], b"GPL core licence")
        self.assertEqual(files["THIRD_PARTY_LICENSES.txt"], b"workspace notices")
        self.assertEqual(files["LICENSE-EXCEPTION.md"], b"fixture\r\n")
        self.assertNotIn(WORKER, files)

    def test_core_ignores_a_stale_worker(self):
        (self.bin / WORKER).write_text(WORKER)
        self.test_core_build_ships_the_gpl_licence_and_no_worker()

    def test_official_build_ships_the_eula_the_worker_and_workspace_notices(self):
        self.make_official()
        files = self.shipped("official")
        self.assertEqual(files["LICENSE"], b"Tessera EULA", "zip LICENSE is not the EULA")
        self.assertEqual(files["THIRD_PARTY_LICENSES.txt"], b"workspace notices")
        self.assertEqual(files["LICENSE-EXCEPTION.md"], b"fixture\r\n")
        self.assertEqual(files[WORKER], WORKER.encode())

    def test_official_build_refuses_a_missing_worker(self):
        self.make_official()
        (self.bin / WORKER).unlink()
        run = self.package(self.lock(self.nupkg_sha, self.licence_sha), "noworker")
        self.assertNotEqual(run.returncode, 0)
        self.assertIn(f"missing {(self.bin / WORKER).as_posix()}", run.stderr.replace("\\", "/"))



class PinnedRuntime(unittest.TestCase):
    def test_the_installer_shows_the_tessera_logo(self) -> None:
        wxs = (HERE / "tessera.wxs").read_text()
        for variable, name, size in (
            ("WixUIDialogBmp", "installer-dialog.bmp", (493, 312)),
            ("WixUIBannerBmp", "installer-banner.bmp", (493, 58)),
        ):
            self.assertIn(f'Id="{variable}" Value="$(sys.SOURCEFILEDIR){name}"', wxs)
            bmp = (HERE / name).read_bytes()
            self.assertEqual(bmp[:2], b"BM")
            self.assertEqual(tuple(int.from_bytes(bmp[i : i + 4], "little") for i in (18, 22)), size)

    def test_msi_recipe_covers_the_pinned_runtime(self):
        lock = (HERE / "runtime.lock").read_text()
        files = [line[len("file ") :] for line in lock.splitlines() if line.startswith("file ")]
        self.assertEqual(len(files), 206, "the pinned runtime has 206 files")
        self.assertIn("version 2.6.4", lock)
        wxs = (HERE / "tessera.wxs").read_text()
        for notice in (HERE.parent / "notices.list").read_text().splitlines():
            self.assertIn(f'Name="{notice}"', wxs.split("<?endif?>")[-1])
        for name in files:
            source = "$(var.RuntimeDir)\\" + name.replace("/", "\\") + '"'
            self.assertIn(source, wxs, name)
        self.assertIn('$(var.RuntimeDir)\\WindowsAppRuntime-LICENSE.txt"', wxs)
        # Only the official build (-d Worker=1) installs the layout worker.
        worker = wxs.index("tessera-layout-worker.exe")
        self.assertGreater(worker, wxs.rindex("<?ifdef Worker?>", 0, worker))
        self.assertLess(worker, wxs.index("<?endif?>", worker))
        icon = HERE / ".." / ".." / ".." / ".." / "crates" / "tessera-ui" / "assets" / "icons" / "tessera.ico"
        self.assertIn(
            'SourceFile="$(sys.SOURCEFILEDIR)..\\..\\..\\..\\crates\\tessera-ui\\assets\\icons\\tessera.ico"',
            wxs,
        )
        self.assertTrue(icon.resolve().is_file())

class WingetManifests(unittest.TestCase):
    """The winget templates fill cleanly: same sed as the release workflow."""
    VERSION = "9.9.9"
    SHA = "a" * 64

    def filled(self, name):
        text = (HERE.parent / "winget" / name).read_text()
        return (
            text.replace("@VERSION@", self.VERSION)
            .replace("@MSI_X64_SHA256@", self.SHA)
            .replace("@MSI_ARM64_SHA256@", self.SHA)
        )

    def test_templates_fill_without_markers_and_keep_required_keys(self):
        names = (
            "TesseraTiling.Tessera.yaml",
            "TesseraTiling.Tessera.installer.yaml",
            "TesseraTiling.Tessera.locale.en-US.yaml",
        )
        filled = {name: self.filled(name) for name in names}
        for name, text in filled.items():
            self.assertNotRegex(text, r"@[A-Z0-9_]+@", name)
            self.assertIn("PackageIdentifier: TesseraTiling.Tessera", text)
            self.assertIn(f"PackageVersion: {self.VERSION}", text)
        installer = filled["TesseraTiling.Tessera.installer.yaml"]
        self.assertIn("ManifestType: installer", installer)
        for arch, asset in (("x64", "windows-x86_64"), ("arm64", "windows-aarch64")):
            self.assertIn(f"Architecture: {arch}", installer)
            self.assertIn(
                f"releases/download/{self.VERSION}/tessera-{self.VERSION}-{asset}.msi",
                installer,
            )
        self.assertEqual(installer.count(self.SHA), 2, "both MSI shas filled")


if __name__ == "__main__":
    unittest.main()
