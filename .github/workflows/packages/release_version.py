#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Synchronize package and AppStream versions to a selected release.

The release version is `x.y.z` or a prerelease `x.y.z-<id>.<n>` (`0.1.0-alpha.1`).
Cargo, the Cargo lock and AppStream carry it as is. Native recipes cannot: a
pacman `pkgver` may not hold a hyphen (`0.1.0_alpha.1`), and Debian and RPM sort
a prerelease below its release only with a tilde (`0.1.0~alpha.1`).
"""

import argparse
import os
import re
import subprocess
from datetime import date, datetime, timezone
from pathlib import Path

VERSION = re.compile(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z]+\.\d+)?\Z")
# `git describe` appends `-<commits>-g<hash>` when HEAD is past the tag.
DESCRIBE_SUFFIX = re.compile(r"-\d+-g[0-9a-f]+\Z")

# The workspace crates that other crates depend on are declared once, in the
# root `[workspace.dependencies]`, as `name = { version = "x.y.z", path = ... }`.
# Cargo and cargo-deny need that version to equal the package version, so a
# release rewrites it together with `[workspace.package].version`.
INTERNAL_DEPENDENCY = r'^(tessera-[\w-]+\s*=\s*\{\s*version\s*=\s*")[^"]+(")'
# `pro/` reaches its own crates at `crates/` and the public ones at `core/crates/`.
INTERNAL_PATH_DEPENDENCY = r'^tessera-[\w-]+\s*=.*\bpath\s*=\s*"(?:\.\./|core/)?crates/'
# `Cargo.lock` records the version of every path crate (no `source` line);
# `--locked` fails once the manifests move and the lock does not.
LOCK_ENTRY = r'^(name = "(tessera-[\w-]+)"\nversion = ")[^"]+("\n(?!source = ))'
# Each Cargo workspace the release builds: the public root and the closed `pro/`
# workspace, which has its own manifest and lock and depends on `core/crates` by path.
# The official build stamps the product version into `pro/` too: its manifest pins
# the public crates at the release version, and its MCP server reports that version.
WORKSPACES = ("", "pro")
# In the official tree `pro/core` is a second checkout of this tree (a submodule
# clone, see release/prepare-official-tree.sh); Pro builds the public crates from it.
PRO_CORE = "pro/core"


def normalize_version(raw_version: str) -> str:
    cleaned = raw_version.strip().removeprefix("refs/tags/").removeprefix("v")
    if not VERSION.fullmatch(cleaned):
        raise ValueError("release version must be x.y.z or x.y.z-<id>.<n> semver")
    return cleaned


def is_prerelease(version: str) -> bool:
    return "-" in version


def pacman_version(version: str) -> str:
    """`pkgver` for PKGBUILDs: pacman forbids a hyphen in it."""
    return version.replace("-", "_")


def tilde_version(version: str) -> str:
    """Debian and RPM upstream version: `~` sorts a prerelease before its release."""
    return version.replace("-", "~")


def resolve_tag_from_git(root: Path) -> str:
    for cmd in (
        ["git", "describe", "--tags", "--exact-match"],
        ["git", "describe", "--tags"],
    ):
        try:
            tag = subprocess.check_output(
                cmd,
                cwd=root,
                text=True,
                stderr=subprocess.DEVNULL,
            ).strip()
            if tag:
                return DESCRIBE_SUFFIX.sub("", tag)
        except (subprocess.SubprocessError, OSError):
            continue
    raise ValueError("unable to resolve release version from git tag")


def _replace_once(
    path: Path, source: str, pattern: str, replacement: str, history: bool
) -> str:
    matches = list(re.finditer(pattern, source, flags=re.MULTILINE))
    # AppStream and the Debian changelog deliberately contain history; only their
    # first (current) entry is rewritten. Other manifests must have one field only.
    if not history and len(matches) != 1:
        raise ValueError(f"expected exactly one version field in {path}")
    updated, count = re.subn(pattern, replacement, source, count=1, flags=re.MULTILINE)
    if count != 1:
        raise ValueError(f"expected exactly one version field in {path}")
    return updated


def _replace_counted(
    path: Path, source: str, pattern: str, replacement: str, expected: int
) -> str:
    """Rewrite every match of `pattern`, and only when there are `expected`.

    A different count means a dependency or a lock entry changed shape and the
    pattern no longer sees it, so the release stops instead of shipping a
    manifest whose versions disagree.
    """
    updated, count = re.subn(pattern, replacement, source, flags=re.MULTILINE)
    if count != expected:
        raise ValueError(
            f"expected {expected} workspace version fields in {path}, found {count}"
        )
    return updated


def release_date(raw: str | None = None) -> date:
    """The release date: `raw` (ISO), else SOURCE_DATE_EPOCH, else today (UTC)."""
    if raw:
        return date.fromisoformat(raw)
    epoch = os.environ.get("SOURCE_DATE_EPOCH")
    if epoch:
        return datetime.fromtimestamp(int(epoch), timezone.utc).date()
    return datetime.now(timezone.utc).date()


def synchronize(
    root: Path, version: str | None = None, when: date | None = None
) -> str:
    when = when or release_date()
    if version is None:
        raw_tag = resolve_tag_from_git(root)
        version = normalize_version(raw_tag)
    else:
        version = normalize_version(version)
    core = root / PRO_CORE
    # Same tree, same version: Pro's pins and `tessera --version` read this copy.
    if (core / "Cargo.toml").is_file() and core.resolve() != root.resolve():
        synchronize(core, version, when)

    pkgver = pacman_version(version)
    native = tilde_version(version)
    # A rerun meets the tilde form a previous run wrote.
    native_pattern = r"\d+\.\d+\.\d+(?:~[0-9A-Za-z]+\.\d+)?"
    release_type = "development" if is_prerelease(version) else "stable"
    manifest_edits = [
        (".github/workflows/packages/arch/PKGBUILD.worktree", r"^pkgver=.*$", f"pkgver={pkgver}", False),
        (".github/workflows/packages/arch/PKGBUILD.bin", r"^pkgver=.*$", f"pkgver={pkgver}", False),
        (
            ".github/workflows/packages/rpm/tessera-source.spec",
            r"^Version:\s+.*$",
            f"Version:        {native}",
            False,
        ),
        (
            ".github/workflows/packages/debian/changelog",
            rf"^(tessera \(){native_pattern}(-\d+\).*)$",
            rf"\g<1>{native}\g<2>",
            True,
        ),
        (
            ".github/workflows/packages/debian/changelog",
            r"^( -- .*>  )\w{3}, \d{2} \w{3} \d{4}",
            rf"\g<1>{when:%a, %d %b %Y}",
            True,
        ),
        (
            ".github/workflows/packages/rpm/tessera-source.spec",
            rf"^\* \w{{3}} \w{{3}} \d{{2}} \d{{4}}( .* - ){native_pattern}(-\d+)$",
            rf"* {when:%a %b %d %Y}\g<1>{native}\g<2>",
            False,
        ),
        (
            "crates/tessera-app/data/app.tesseratiling.Tessera.metainfo.xml",
            r'(<release\s+version=")[^"]+("\s+date=")[^"]+("\s+type=")\w+',
            rf"\g<1>{version}\g<2>{when.isoformat()}\g<3>{release_type}",
            True,
        ),
    ]
    contents = {}
    for relative, pattern, replacement, history in manifest_edits:
        path = root / relative
        source = contents.get(path, path.read_text(encoding="utf-8"))
        contents[path] = _replace_once(path, source, pattern, replacement, history)

    # A lock records its own members and, for `pro/`, the public crates it reaches by path.
    path_crates = {
        manifest.parent.name
        for workspace in WORKSPACES
        for manifest in (root / workspace / "crates").glob("*/Cargo.toml")
    }
    for workspace in WORKSPACES:
        base = root / workspace
        if not (base / "Cargo.toml").is_file():
            continue
        # Every member inherits [workspace.package].version, so one edit covers all
        # crates; a literal version would silently skip the release.
        members = sorted((base / "crates").glob("*/Cargo.toml"))
        for manifest in members:
            if "version.workspace = true" not in manifest.read_text(encoding="utf-8").splitlines():
                raise ValueError(f"{manifest} must use version.workspace = true")
        path = base / "Cargo.toml"
        source = _replace_once(
            path,
            path.read_text(encoding="utf-8"),
            r'^(version\s*=\s*")[^"]+(")',
            rf"\g<1>{version}\g<2>",
            False,
        )
        contents[path] = _replace_counted(
            path,
            source,
            INTERNAL_DEPENDENCY,
            rf"\g<1>{version}\g<2>",
            len(re.findall(INTERNAL_PATH_DEPENDENCY, source, flags=re.MULTILINE)),
        )
        lock = base / "Cargo.lock"
        if lock.is_file():
            source = lock.read_text(encoding="utf-8")
            recorded = {m.group(2) for m in re.finditer(LOCK_ENTRY, source, flags=re.MULTILINE)}
            unknown = sorted(recorded - path_crates)
            missing = sorted({m.parent.name for m in members} - recorded)
            if unknown or missing:
                raise ValueError(f"{lock}: unknown path crates {unknown}, missing members {missing}")
            contents[lock] = _replace_counted(
                lock, source, LOCK_ENTRY, rf"\g<1>{version}\g<3>", len(recorded)
            )
    # Stage every replacement before touching any source file. Atomic replace
    # prevents a failed write from leaving a truncated manifest behind.
    staged = {}
    try:
        for path, content in contents.items():
            temporary = path.with_name(f".{path.name}.release-tmp")
            temporary.write_text(content, encoding="utf-8")
            staged[path] = temporary
        for path, temporary in staged.items():
            temporary.replace(path)
    finally:
        for temporary in staged.values():
            temporary.unlink(missing_ok=True)
    return version


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "version",
        nargs="?",
        default=None,
        help="semantic-release version or tag, e.g. 1.2.3, 0.1.0-alpha.1 (or resolved from git tag)",
    )
    parser.add_argument(
        "--tag",
        dest="tag",
        default=None,
        help="release tag to parse version from, e.g. 1.2.3 or 0.1.0-alpha.1",
    )
    parser.add_argument(
        "--date", default=None, help="release date YYYY-MM-DD (default: SOURCE_DATE_EPOCH or today)"
    )
    parser.add_argument(
        "--print-version",
        action="store_true",
        help="print the normalized semver without modifying manifests",
    )
    parser.add_argument(
        "--root", type=Path, default=Path(__file__).resolve().parents[3]
    )
    args = parser.parse_args()
    target_root = args.root.resolve()
    raw = args.tag or args.version
    if not raw:
        raw = resolve_tag_from_git(target_root)
    normalized = normalize_version(raw)
    if args.print_version:
        print(normalized)
        return
    synchronize(target_root, normalized, release_date(args.date))


if __name__ == "__main__":
    main()
