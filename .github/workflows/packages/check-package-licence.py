#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Check the selected edition against metadata and contents of finished packages."""

import argparse
import hashlib
import re
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path
from xml.etree import ElementTree

sys.dont_write_bytecode = True
import package


def lines(text, prefix):
    return [line.removeprefix(prefix).strip() for line in text.splitlines() if line.startswith(prefix)]


def run(*args):
    return subprocess.check_output(args)


class Edition:
    def __init__(self, name):
        self.official = name == "official"
        self.package = "official" if self.official else "tessera-app"
        licence, self.spdx = package.build_license(self.package)
        self.licence = licence.read_bytes()

    def label(self, actual, field):
        if actual != [self.spdx]:
            raise ValueError(f"{field}: expected {self.spdx}, found {', '.join(actual) or 'no licence'}")

    def payload(self, actual, has_worker, *, base=True):
        if base and actual != self.licence:
            raise ValueError("packaged LICENSE differs from the selected edition")
        if has_worker != (base and self.official):
            raise ValueError("layout worker does not match the selected edition and package")

    def appstream(self, xml):
        value = ElementTree.fromstring(xml).findtext("project_license")
        self.label([value] if value else [], "AppStream project_license")


def arch(edition, artifact):
    def member(name):
        return run("bsdtar", "-xOf", artifact, name)

    metadata = member(".PKGINFO").decode()
    edition.label(lines(metadata, "license = "), ".PKGINFO licence")
    base = lines(metadata, "pkgname = ") == ["tessera-tiling"]
    paths = run("bsdtar", "-tf", artifact).decode().splitlines()
    edition.payload(
        member("usr/share/licenses/tessera/LICENSE") if base else None,
        "usr/bin/tessera-layout-worker" in paths,
        base=base,
    )


def extracted(edition, kind, artifact, root):
    if kind in ("deb", "rpm", "appimage", "flatpak"):
        # Flatpak's /files directory already corresponds to /usr.
        usr = root if kind == "flatpak" else root / "usr"
        base = True
        if kind == "deb":
            name = run("dpkg-deb", "-f", artifact, "Package").decode().strip()
            base = name == "tessera"
            copyright = (usr / f"share/doc/{name}/copyright").read_bytes()
            if copyright != edition.licence:
                edition.label(lines(copyright.decode(), "License: "), "Debian copyright licence")
        elif kind == "rpm":
            name, licence = run("rpm", "-qp", "--qf", "%{NAME}\n%{LICENSE}\n", artifact).decode().splitlines()
            base = name == "tessera"
            edition.label([licence], "RPM License")
        if base and not (usr / "bin/tessera").is_file():
            raise ValueError("missing bin/tessera")
        if kind in ("appimage", "flatpak"):
            edition.appstream((usr / "share/metainfo/app.tesseratiling.Tessera.metainfo.xml").read_bytes())
        licence, worker = usr / "share/licenses/tessera/LICENSE", usr / "bin/tessera-layout-worker"
    else:
        notice, binary = {
            "msi": ("LICENSE.txt", "tessera-layout-worker.exe"),
            "macos": ("Contents/Resources/LICENSE", "Contents/MacOS/tessera-layout-worker"),
        }[kind]
        licence, worker = root / notice, root / binary
        base = True
        if kind == "msi":
            title = next(line.strip() for line in edition.licence.splitlines() if line.strip() and line.isascii())
            if title not in run("msiinfo", "export", artifact, "Control"):
                raise ValueError("MSI agreement dialog does not name the selected licence")
    edition.payload(licence.read_bytes() if base else None, worker.exists() or worker.is_symlink(), base=base)


def archive(edition, kind, artifact):
    name = artifact.name
    if kind == "windows-zip":
        with zipfile.ZipFile(artifact) as bundle:
            stem = name.removesuffix(".zip")
            edition.payload(bundle.read(f"{stem}/LICENSE"), f"{stem}/tessera-layout-worker.exe" in bundle.namelist())
    else:
        with tarfile.open(artifact, "r:gz") as bundle:
            stem = name.removesuffix(".tar.gz")
            licence = bundle.extractfile(f"{stem}/usr/share/licenses/tessera/LICENSE").read()
            info = bundle.extractfile(f"{stem}/usr/share/metainfo/app.tesseratiling.Tessera.metainfo.xml").read()
            edition.appstream(info)
            edition.payload(licence, f"{stem}/usr/bin/tessera-layout-worker" in bundle.getnames())


def winget(edition, locale, artifacts):
    text = locale.read_text()
    edition.label(lines(text, "License: "), "WinGet License")
    if lines(text, "LicenseUrl: ") != [package.build_license_url(edition.package)]:
        raise ValueError("WinGet LicenseUrl does not match the selected edition")
    installer = locale.with_name(locale.name.replace(".locale.en-US.", ".installer."))
    pairs = re.findall(r"(?m)^[ \t]+InstallerUrl: (\S+)\n[ \t]+InstallerSha256: ([0-9a-f]{64})$", installer.read_text())
    for arch in ("x86_64", "aarch64"):
        matches = [(url.rsplit("/", 1)[-1], checksum) for url, checksum in pairs if url.endswith(f"-windows-{arch}.msi")]
        if len(matches) != 1:
            raise ValueError(f"WinGet: expected one installer URL and checksum for {arch}")
        name, checksum = matches[0]
        candidates = list(artifacts.rglob(name))
        if len(candidates) != 1:
            raise ValueError(f"WinGet: expected one artifact named {name}")
        with candidates[0].open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != checksum:
                raise ValueError(f"WinGet: wrong checksum for {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("edition", choices=("core", "official"))
    parser.add_argument("kind", choices=("arch", "deb", "rpm", "appimage", "flatpak", "linux-tar", "windows-zip", "msi", "macos", "winget", "appstream", "aur"))
    parser.add_argument("artifact", type=Path)
    parser.add_argument("root", type=Path, nargs="?")
    args = parser.parse_args()
    try:
        edition = Edition(args.edition)
        if args.kind == "arch":
            arch(edition, args.artifact)
        elif args.kind in ("linux-tar", "windows-zip"):
            archive(edition, args.kind, args.artifact)
        elif args.kind == "appstream":
            edition.appstream(args.artifact.read_bytes())
        elif args.kind == "aur":
            edition.label(lines(args.artifact.read_text(), "\tlicense = "), "AUR .SRCINFO licence")
        elif args.kind == "winget" and args.root is not None:
            winget(edition, args.artifact, args.root)
        elif args.root is not None:
            extracted(edition, args.kind, args.artifact, args.root)
        else:
            parser.error(f"{args.kind} requires the extracted package root")
    except (ValueError, OSError, KeyError, ElementTree.ParseError, subprocess.CalledProcessError) as exc:
        parser.exit(1, f"{args.artifact}: {exc}\n")
    print(f"ok {args.artifact}: {args.edition} licence")


if __name__ == "__main__":
    main()
