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

    def test_core_payload_includes_app_fallback_icons(self):
        import tempfile

        sys.path.insert(0, str(HERE.parent))
        self.addCleanup(sys.path.pop, 0)
        import package

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "tessera").write_bytes(b"core")
            dest = root / "payload"
            package.stage(dest, root, package.build_license("tessera-app"))
            for name in ("browser", "calculator", "editor", "folder", "music", "terminal", "window"):
                icon = f"tessera-app-{name}-symbolic.svg"
                actual = dest / "usr/share/icons/hicolor/scalable/apps" / icon
                expected = ROOT / "crates/tessera-ui/assets/icons" / icon
                self.assertEqual(actual.read_bytes(), expected.read_bytes(), icon)

    def test_every_package_kind_shows_the_entry_on_each_supported_desktop(self):
        import configparser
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
                # deb, rpm and Arch take this payload.
                portable.package.stage(root / "native", root, portable.package.build_license("tessera-app"))
                for flavor in portable.FLAVORS:
                    portable.stage(flavor, root / flavor, root)
            for kind, copies in (("native", 1), ("tarball", 1), ("appimage", 2), ("flatpak", 1)):
                entries = sorted((root / kind).rglob("app.tesseratiling.Tessera.desktop"))
                self.assertEqual(len(entries), copies, kind)
                for path in entries:
                    parser = configparser.ConfigParser(interpolation=None)
                    parser.read(path, encoding="utf-8")
                    entry = parser["Desktop Entry"]
                    shown = entry["OnlyShowIn"].split(";")
                    for desktop, wanted in (("GNOME", True), ("KDE", True), ("XFCE", True), ("MATE", False)):
                        with self.subTest(kind=kind, desktop=desktop):
                            self.assertEqual(desktop in shown, wanted)
                    for key in ("NoDisplay", "Hidden", "NotShowIn"):
                        self.assertNotIn(key, entry, kind)
                    for key in ("Comment", "Comment[pt_BR]"):
                        self.assertNotIn("xfce", entry[key].lower(), kind)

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

    def test_the_release_page_gets_the_macos_files_and_their_signature(self):
        import tempfile

        plugins = json.loads((ROOT / ".releaserc.json").read_text())["plugins"]
        body = next(p[1] for p in plugins if p[0] == "@semantic-release/github")["releaseBodyTemplate"]
        self.assertIn("The files follow", body)
        for signing, notarized, wanted in (
            ("developer-id", "true", "is notarized by Apple"),
            ("developer-id", "false", "but it is not notarized by Apple"),
            ("adhoc", "false", "ad-hoc signature"),
            ("adhoc", "true", None),
        ):
            with self.subTest(signing=signing, notarized=notarized), tempfile.TemporaryDirectory() as folder:
                page, record = Path(folder, "page.md"), Path(folder, "BUILD-INFO.txt")
                page.write_text(body)
                record.write_text(f"version=1\nsigning={signing}\nnotarized={notarized}\n")
                command = [sys.executable, HERE / "macos-text.py", "9.9.9", record, page]
                run = subprocess.run(command, capture_output=True, text=True)
                self.assertEqual(run.returncode == 0, wanted is not None, run.stderr)
                once = page.read_text()
                if wanted is None:
                    self.assertEqual(once, body)
                    continue
                self.assertIn(wanted, once)
                self.assertIn("/9.9.9/tessera-9.9.9-macos-universal.dmg", once)
                self.assertNotIn("The files follow", once)
                subprocess.run(command, check=True)
                self.assertEqual(page.read_text(), once)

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

    def editions(self, tree):
        """The macOS scripts in `tree`, first as the core edition and then as the official one."""
        import shutil

        scripts = tree / ".github/workflows/packages/macos"
        shutil.copytree(HERE.parent / "macos", scripts)
        shutil.copyfile(HERE.parent / "notices.list", scripts.parent / "notices.list")
        for name in ("LICENSE", "THIRD_PARTY_LICENSES.txt", "LICENSE-EXCEPTION.md"):
            (tree / name).symlink_to(ROOT / name)
        yield "core", scripts
        if (ROOT / "crates/tessera-pro/packaging.env").exists():
            (tree / "crates").symlink_to(ROOT / "crates")
            yield "official", scripts

    def test_app_resources(self):
        import subprocess
        import tempfile

        with tempfile.TemporaryDirectory() as folder:
            tree = Path(folder)
            for edition, scripts in self.editions(tree):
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

    def test_the_worker_is_signed_before_the_program_that_holds_it(self):
        """A signature of the main program inside the app covers the app, so it fails on an unsigned worker."""
        import os
        import subprocess
        import tempfile

        with tempfile.TemporaryDirectory() as folder:
            tree = Path(folder)
            tools, built, signed = tree / "tools", tree / "built", tree / "signed"
            tools.mkdir()
            built.mkdir()
            for path, text in ((tools / "codesign", 'for last; do :; done; [ "$1" = --verify ] || echo "${last##*/}" >>"$SIGNED"'),
                               (tools / "plutil", 'echo tessera'), (built / "tessera", ""), (built / "tessera-layout-worker", "")):
                path.write_text(f"#!/bin/sh\n{text}\n")
                path.chmod(0o755)
            kept = {k: v for k, v in os.environ.items() if k not in ("CODESIGN_IDENTITY", "TESSERA_BUNDLE_ID", "TESSERA_LICENSE_FILE")}
            for edition, scripts in self.editions(tree):
                with self.subTest(edition=edition):
                    signed.unlink(missing_ok=True)
                    subprocess.run(["bash", scripts / "bundle-app.sh", "1.0.0", built, tree / edition], check=True, stdout=subprocess.DEVNULL,
                                   env=kept | {"PATH": f"{tools}:{kept['PATH']}", "SIGNED": str(signed), "TESSERA_CODESIGN_IDENTITY": "0" * 40})
                    worker = ["tessera-layout-worker"] if edition == "official" else []
                    self.assertEqual(signed.read_text().split(), [*worker, "tessera", "Tessera.app"])

    def test_the_publish_check_reads_the_notices_of_each_archive(self):
        import os
        import subprocess
        import tempfile
        import zipfile

        version, native = "1.0.0-alpha.1", "1.0.0~alpha.1"
        notices = ("THIRD_PARTY_LICENSES.txt", "LICENSE-EXCEPTION.md")
        with tempfile.TemporaryDirectory() as folder:
            dist = Path(folder) / "artifacts/dist"
            dist.mkdir(parents=True)
            (dist / "BUILD-INFO.txt").write_text(f"version={version}\n")
            for name in (f"tessera_{native}-1_amd64.deb", f"tessera_{native}-1_arm64.deb", f"tessera-{native}-1.x86_64.rpm",
                         f"tessera-{native}-1.aarch64.rpm"):
                (dist / name).touch()

            def zipped(stem, prefix, names):
                with zipfile.ZipFile(dist / f"{stem}.zip", "w") as output:
                    output.writestr("content", "")
                    for name in names:
                        output.write(ROOT / name, f"{prefix}/{name}")

            for arch in ("x86_64", "aarch64"):
                stem = f"tessera-{version}-windows-{arch}"
                zipped(stem, stem, notices)
                (dist / f"{stem}.msi").touch()
                stem = f"tessera-{version}-linux-{arch}"
                with tarfile.open(dist / f"{stem}.tar.gz", "w:gz") as output:
                    for name in notices:
                        output.add(ROOT / name, f"{stem}/usr/share/licenses/tessera/{name}")
                for kind in ("AppImage", "flatpak"):
                    (dist / f"{stem}.{kind}").touch()
            stem = f"tessera-{version}-windows-x86_64"
            for names in (notices, notices[:1]):
                zipped(stem, stem, names)
                run = subprocess.run(["bash", HERE / "verify-artifacts.sh"], cwd=folder, capture_output=True, text=True,
                                     env=os.environ | {"RELEASE_VERSION": version})
                self.assertEqual(run.returncode == 0, names == notices, run.stderr)
            self.assertIn(f"{stem}.zip: missing or changed LICENSE-EXCEPTION.md", run.stderr)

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

    def test_a_package_with_a_test_double_is_refused(self):
        import tempfile
        import zipfile

        def checked(artifact):
            return subprocess.run(["bash", HERE / "check-test-doubles.sh", artifact], capture_output=True, text=True)

        with tempfile.TemporaryDirectory() as folder:
            package = Path(folder) / "package"
            program = package / "usr/lib/tessera/plugin.so"
            program.parent.mkdir(parents=True)
            self.assertIn("no file to check", checked(package).stderr)
            for text in ("", "fixture.active", "TESSERA_TEST_LOSS"):
                program.write_bytes(b"\x7fELF\0" + text.encode() + b"\0\xff" * 100000)
                portable = Path(folder) / "tessera-1-linux-x86_64.tar.gz"
                with tarfile.open(portable, "w:gz") as output:
                    output.add(package, portable.name.removesuffix(".tar.gz"))
                archive = Path(folder) / "tessera-1-windows-x86_64.zip"
                with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as output:
                    output.write(program, "tessera-1/tessera.exe")
                for artifact in (package, portable, archive):
                    with self.subTest(text=text, artifact=artifact.name):
                        run = checked(artifact)
                        self.assertEqual(run.returncode == 0, not text, run.stderr)
                        self.assertIn(text, run.stderr)
            for artifact in (portable, archive):
                artifact.write_bytes(artifact.read_bytes()[:100])
                self.assertNotEqual(checked(artifact).returncode, 0, f"{artifact.name}, cut short")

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
