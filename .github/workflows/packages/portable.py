#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Portable Linux artifacts: stage the tarball, AppDir and Flatpak payload trees and
write the tarball. `.github/workflows/packages/linux/package-portable.sh` drives it and runs the tools
(appimagetool, flatpak-builder) that need a Linux host."""

import argparse
import gzip
import io
import os
from pathlib import Path
import shutil
import tarfile

import package

APP_ID = "app.tesseratiling.Tessera"
# The flavor decides which provider plugins ship: the Flatpak runs on the GNOME runtime,
# which carries GTK 4 and no Qt, so it ships the GTK plugin only.
FLAVORS = ("tarball", "appimage", "flatpak")
LAUNCHER = package.ROOT / ".github/workflows/packages/linux/launcher.sh"


def stage(flavor, destination, binaries):
    """Stages one flavor into the new directory `destination`; returns its file list."""
    # The systemd unit hardcodes /usr/bin/tessera, which no portable layout has. The portable
    # artifacts carry the layout worker only when the official settings exist.
    official = package.OFFICIAL_PACKAGES.is_file()
    package.stage(
        destination,
        binaries,
        package.build_license("official" if official else "tessera-app"),
        systemd=False,
        worker=official,
        notices=package.build_notices(),
    )
    package.stage_providers(destination, binaries)
    if flavor == "flatpak":
        (destination / package.plugin_path("qt")).unlink()
    else:
        launcher = destination / ("AppRun" if flavor == "appimage" else "tessera")
        shutil.copyfile(LAUNCHER, launcher)
        launcher.chmod(0o755)
    if flavor == "appimage":
        # appimagetool wants the desktop entry, the icon and `.DirIcon` at the AppDir root.
        share = destination / "usr/share"
        shutil.copyfile(
            share / f"applications/{APP_ID}.desktop", destination / f"{APP_ID}.desktop"
        )
        icon = destination / f"{APP_ID}.svg"
        shutil.copyfile(share / f"icons/hicolor/scalable/apps/{APP_ID}.svg", icon)
        (destination / ".DirIcon").symlink_to(icon.name)
        licenses = destination / "usr/share/licenses/tessera"
        for notice in ("LGPL-2.1.txt", "appimage-runtime-notice.txt"):
            shutil.copyfile(LAUNCHER.parent / notice, licenses / notice)
    return sorted(
        str(path.relative_to(destination))
        for path in destination.rglob("*")
        if path.is_file() or path.is_symlink()
    )


def tarball(source, name, output):
    """Writes `source` as `output`, one top directory `name`: sorted entries, root owner,
    every mtime at SOURCE_DATE_EPOCH and a zero gzip timestamp, so the bytes repeat."""
    epoch = int(os.environ.get("SOURCE_DATE_EPOCH", "315532800"))
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as archive:
        for path in [source, *sorted(source.rglob("*"), key=lambda p: str(p.relative_to(source)))]:
            relative = path.relative_to(source)
            entry = archive.gettarinfo(
                str(path), arcname=str(Path(name) / relative)
            )
            entry.uid = entry.gid = 0
            entry.uname = entry.gname = "root"
            entry.mtime = epoch
            entry.mode = 0o755 if path.is_dir() or os.access(path, os.X_OK) else 0o644
            entry.pax_headers = {}
            if entry.isreg():
                with path.open("rb") as stream:
                    archive.addfile(entry, stream)
            else:
                archive.addfile(entry)
    with output.open("wb") as raw, gzip.GzipFile(
        filename="", fileobj=raw, mode="wb", mtime=0, compresslevel=9
    ) as compressed:
        compressed.write(buffer.getvalue())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    staging = commands.add_parser("stage", help="stage one flavor into a new directory")
    staging.add_argument("flavor", choices=FLAVORS)
    staging.add_argument("--binaries", type=Path, required=True)
    staging.add_argument("--destination", type=Path, required=True)
    archive = commands.add_parser("tarball", help="write a reproducible .tar.gz")
    archive.add_argument("--source", type=Path, required=True)
    archive.add_argument("--name", required=True, help="the archive's top directory")
    archive.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.command == "stage":
        files = stage(args.flavor, args.destination, args.binaries.resolve())
        print("\n".join(files))
    else:
        tarball(args.source, args.name, args.output)


if __name__ == "__main__":
    main()
