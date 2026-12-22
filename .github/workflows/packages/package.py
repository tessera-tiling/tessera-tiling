#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Local-only native packages. Run --help for reproducible commands."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[3]
# UI provider plugins: each one is its own package holding one shared library in the
# fixed directory the loader reads (`platform::ui_plugin`). The library is named for the plugin, not for the crate.
PLUGIN_DIR = "usr/lib/tessera"
PROVIDERS = {"tessera-ui-gtk": "gtk", "tessera-ui-qt": "qt"}
# The licence file and SPDX expression of each build, when TESSERA_LICENSE_FILE and
# TESSERA_LICENSE_SPDX do not override them: the core is GPL; the official build's
# licence is named in OFFICIAL_PACKAGES, which every official recipe reads.
LICENSES = {
    "tessera-app": ("LICENSE", "GPL-3.0-or-later", "https://github.com/tessera-tiling/tessera-tiling/blob/main/LICENSE"),
    "official": None,
}
# The packages of the official build, named in the extension's own tree.
OFFICIAL_PACKAGES = ROOT / "pro/packaging.env"
METAINFO = "crates/tessera-app/data/app.tesseratiling.Tessera.metainfo.xml"
# The licence field of each recipe that names one, rewritten to the build's SPDX expression.
LICENSE_FIELDS = {
    ".github/workflows/packages/debian/copyright": (r"(?m)^(License:[ \t]*).*$", r"\g<1>{}"),
    ".github/workflows/packages/rpm/tessera-source.spec": (r"(?m)^(License:[ \t]*).*$", r"\g<1>{}"),
    ".github/workflows/packages/arch/PKGBUILD.bin": (r"(?m)^license=\(.*\)$", "license=('{}')"),
    ".github/workflows/packages/arch/PKGBUILD.worktree": (r"(?m)^license=\(.*\)$", "license=('{}')"),
    ".github/workflows/packages/winget/TesseraTiling.Tessera.locale.en-US.yaml": (
        r"(?m)^(License:[ \t]*).*$",
        r"\g<1>{}",
    ),
    METAINFO: (r"<project_license>[^<]*</project_license>", "<project_license>{}</project_license>"),
}
# The licence URL of each recipe that names one, rewritten to the build's licence URL.
LICENSE_URL_FIELDS = {
    ".github/workflows/packages/winget/TesseraTiling.Tessera.locale.en-US.yaml": (
        r"(?m)^(LicenseUrl:[ \t]*).*$",
        r"\g<1>{}",
    ),
}


def official_packages():
    """The `KEY=value` lines of OFFICIAL_PACKAGES."""
    lines = OFFICIAL_PACKAGES.read_text(encoding="utf-8").splitlines()
    return dict(line.split("=", 1) for line in lines if line and not line.startswith("#"))


def build_license(package, environ=os.environ):
    """The licence file and SPDX expression of `package`'s build."""
    if LICENSES[package] is None:
        official = official_packages()
        file, spdx = official["TESSERA_OFFICIAL_LICENSE"], official["TESSERA_OFFICIAL_SPDX"]
    else:
        file, spdx, _ = LICENSES[package]
    return (
        Path(environ.get("TESSERA_LICENSE_FILE") or ROOT / file),
        environ.get("TESSERA_LICENSE_SPDX") or spdx,
    )


def build_license_url(package):
    """The URL of the licence of `package`'s build."""
    if LICENSES[package] is None:
        return official_packages()["TESSERA_OFFICIAL_LICENSE_URL"]
    return LICENSES[package][2]


def build_notices(package):
    """The third-party notices `package`'s build ships: the official build's own when
    OFFICIAL_PACKAGES names one, else the core's."""
    official = official_packages() if LICENSES[package] is None else {}
    return ROOT / official.get("TESSERA_OFFICIAL_THIRD_PARTY", "THIRD_PARTY_LICENSES.txt")


def relicense(path, field, value, fields=LICENSE_FIELDS):
    """Rewrites the licence field (or, with LICENSE_URL_FIELDS, the licence URL) of the
    recipe `field` at `path` to `value`."""
    pattern, replacement = fields[field]
    text, count = re.subn(pattern, replacement.format(value), path.read_text(encoding="utf-8"))
    if count == 0:
        raise ValueError(f"{path} has no licence field")
    path.write_text(text, encoding="utf-8")


def plugin_path(plugin):
    return f"{PLUGIN_DIR}/libtessera_ui_plugin_{plugin}.so"


def provider_files(binaries):
    """The plugin file each provider package ships; raises if one was not built."""
    found = {}
    for package, plugin in PROVIDERS.items():
        name = Path(plugin_path(plugin)).name
        if not (binaries / name).is_file():
            raise FileNotFoundError(
                f"{package} needs {binaries / name}; build the UI provider crates first"
            )
        found[package] = [plugin_path(plugin)]
    return found


def stage_providers(dest_root, binaries):
    """Copies each provider plugin under `dest_root`; returns the files per provider package."""
    found = provider_files(binaries)
    for files in found.values():
        for relative in files:
            target = dest_root / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(binaries / Path(relative).name, target)
            target.chmod(0o755)
    return found


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def version():
    with (ROOT / "Cargo.toml").open("rb") as source:
        workspace = tomllib.load(source)["workspace"]["package"]
    value = workspace["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z]+\.\d+)?", value):
        raise ValueError("native packages require an x.y.z or x.y.z-<id>.<n> version")
    # Debian and RPM sort a prerelease before its release only with a tilde: 0.1.0~alpha.1.
    return value.replace("-", "~")


def stage(destination, binaries, license, systemd=True, worker=False, notices=ROOT / "THIRD_PARTY_LICENSES.txt"):
    # Refuse overlays: stale payload files must never enter an artifact.
    destination.mkdir(parents=True, exist_ok=False)

    def install(source, target, mode=0o644):
        target = destination / target
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        target.chmod(mode)

    # Only the official build ships the layout worker: its crate is Pro.
    for binary in ("tessera", "tessera-layout-worker") if worker else ("tessera",):
        source = official_packages().get("TESSERA_OFFICIAL_BIN", binary) if worker and binary == "tessera" else binary
        install(binaries / source, f"usr/bin/{binary}", 0o755)
    license_file, spdx = license
    install(license_file, "usr/share/licenses/tessera/LICENSE")
    install(notices, "usr/share/licenses/tessera/THIRD_PARTY_LICENSES.txt")
    install(
        ROOT / "crates/tessera-app/data/app.tesseratiling.Tessera.desktop",
        "usr/share/applications/app.tesseratiling.Tessera.desktop",
    )
    install(ROOT / METAINFO, "usr/share/metainfo/app.tesseratiling.Tessera.metainfo.xml")
    relicense(destination / "usr/share/metainfo/app.tesseratiling.Tessera.metainfo.xml", METAINFO, spdx)
    install(
        ROOT / "crates/tessera-ui/assets/icons/app.tesseratiling.Tessera.svg",
        "usr/share/icons/hicolor/scalable/apps/app.tesseratiling.Tessera.svg",
    )
    for name, category in (
        ("tessera-window", "apps"),
        ("app.tesseratiling.Tessera-areas-symbolic", "apps"),
        ("app.tesseratiling.Tessera-application-symbolic", "apps"),
        ("app.tesseratiling.Tessera-layouts-symbolic", "apps"),
        ("app.tesseratiling.Tessera-rules-symbolic", "apps"),
        ("app.tesseratiling.Tessera-spacing-symbolic", "apps"),
        ("app.tesseratiling.Tessera-shortcuts-symbolic", "apps"),
        ("app.tesseratiling.Tessera-mouse-symbolic", "apps"),
        ("app.tesseratiling.Tessera-about-symbolic", "apps"),
        ("tessera-tray", "status"),
        ("tessera-tray-disabled", "status"),
    ):
        install(
            ROOT / f"crates/tessera-ui/assets/icons/{name}.svg",
            f"usr/share/icons/hicolor/scalable/{category}/{name}.svg",
        )
    if systemd and (ROOT / "crates/tessera-app/data/tessera.service").exists():
        install(
            ROOT / "crates/tessera-app/data/tessera.service",
            "usr/lib/systemd/user/tessera.service",
        )
    # Deliberately do not install an enabled XDG autostart entry or service links.
    # build.rs keeps these committed files equal to the generated man page and completions.
    data = ROOT / "crates/tessera-app/data"
    for source, target in {
        "tessera.1": "usr/share/man/man1/tessera.1",
        "completions/tessera.bash": "usr/share/bash-completion/completions/tessera",
        "completions/_tessera": "usr/share/zsh/site-functions/_tessera",
        "completions/tessera.fish": "usr/share/fish/vendor_completions.d/tessera.fish",
    }.items():
        install(data / source, target)
    return sorted(
        str(path.relative_to(destination))
        for path in destination.rglob("*")
        if path.is_file()
    )


# Runtime Depends per UI provider, mirroring .github/workflows/packages/debian/control (names
# confirmed on packages.debian.org/trixie). The providers load these at run time
# (libadwaita by dlopen, the QML modules by the QML engine), so dpkg-shlibdeps
# cannot see them and they are declared by hand.
DEB_PROVIDER_DEPENDS = {
    "tessera-ui-gtk": ("libgtk-4-1 (>= 4.18)",),
    "tessera-ui-qt": (
        "qml6-module-qtquick",
        "qml6-module-qtquick-layouts",
        "qml6-module-qtquick-controls",
        "qml6-module-org-kde-kirigami",
        "qml6-module-qt-labs-qmlmodels",
        "qml6-module-org-kde-kirigamiaddons-formcard",
        "qml6-module-org-kde-kquickcontrols",
        "qt6-svg-plugins",
    ),
}
DEB_PROVIDER_RECOMMENDS = {
    "tessera-ui-gtk": "libadwaita-1-0 (>= 1.5)",
    "tessera-ui-qt": "qml6-module-org-kde-layershell",
}

# The virtual package every UI provider provides. The base package only recommends a
# provider (the GTK one, or any that provides this), never requires one: providers are
# independent packages the app finds at run time.
UI_VIRTUAL = "tessera-ui"


def dependency_name(entry):
    """The package name of a dependency entry: `libgtk-4-1 (>= 4.18)` is `libgtk-4-1`."""
    return re.split(r"[ (:=<>]", entry, 1)[0].strip()


def merge_dependencies(static, shlibdeps):
    """The recipe's own entries first, then the shared-library entries whose package is
    not named yet. The static list pins the versions the recipe guarantees (the provider's
    toolkit floor); `dpkg-shlibdeps` adds the libraries the plugin really links — what
    `${shlibs:Depends}` adds to the same stanza in .github/workflows/packages/debian/control."""
    merged = list(static)
    named = {dependency_name(entry) for entry in merged}
    for entry in (item.strip() for item in shlibdeps.split(",") if item.strip()):
        name = dependency_name(entry)
        if name and name not in named:
            merged.append(entry)
            named.add(name)
    return merged


def deb(payload, output, package_version, maintainer, license_file, providers_root, providers=None, notices=ROOT / "THIRD_PARTY_LICENSES.txt"):
    # Debian's zsh fpath has vendor-completions, not site-functions (RPM/Arch keep the latter).
    completion = payload / "usr/share/zsh/site-functions/_tessera"
    if completion.exists():
        vendor = payload / "usr/share/zsh/vendor-completions"
        vendor.mkdir(parents=True, exist_ok=True)
        completion.rename(vendor / "_tessera")
        completion.parent.rmdir()
    # dpkg-shlibdeps derives runtime ABI requirements, not Rust build dependencies.
    arch = subprocess.check_output(["dpkg", "--print-architecture"], text=True).strip()
    with tempfile.TemporaryDirectory(prefix="tessera-deb-") as temporary:
        work = Path(temporary)
        (work / "debian").mkdir()
        (work / "debian/control").write_text(
            "Source: tessera\n\nPackage: tessera\nArchitecture: any\nDescription: Tiling\n"
        )
        deps = (
            subprocess.check_output(
                [
                    "dpkg-shlibdeps",
                    "-O",
                ]
                + ["-e" + str(path) for path in sorted((payload / "usr/bin").iterdir())],
                cwd=work,
                text=True,
            )
            .strip()
            .removeprefix("shlibs:Depends=")
        )
        # The provider plugins are shared objects too: dpkg-shlibdeps derives the libraries
        # each one really links, which the static list above cannot know.
        provider_shlibs = {}
        if providers:
            for pkg_name, rel_files in providers.items():
                provider_shlibs[pkg_name] = (
                    subprocess.check_output(
                        ["dpkg-shlibdeps", "-O"]
                        + ["-e" + str(providers_root / rel) for rel in rel_files],
                        cwd=work,
                        text=True,
                    )
                    .strip()
                    .removeprefix("shlibs:Depends=")
                )
    control = payload / "DEBIAN"
    control.mkdir()
    (control / "control").write_text(
        f"Package: tessera\nVersion: {package_version}\nArchitecture: {arch}\n"
        f"Maintainer: {maintainer}\nSection: x11\nPriority: optional\n"
        f"Depends: {deps}\n"
        f"Recommends: tessera-ui-gtk (= {package_version}) | "
        f"{UI_VIRTUAL} (= {package_version})\nSuggests: systemd\n"
        "Description: Tiling application for Linux desktops\n"
        " Asks the session's window manager or compositor to move windows.\n"
    )
    copyright_file = payload / "usr/share/doc/tessera/copyright"
    copyright_file.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(license_file, copyright_file)
    shutil.copyfile(notices, copyright_file.parent / "THIRD_PARTY_LICENSES.txt")
    run(
        "dpkg-deb",
        "--root-owner-group",
        "--build",
        str(payload),
        str(output / f"tessera_{package_version}_{arch}.deb"),
    )
    if providers:
        for pkg_name, rel_files in providers.items():
            with tempfile.TemporaryDirectory(prefix=f"{pkg_name}-deb-") as pkg_temp:
                pkg_dir = Path(pkg_temp) / "payload"
                pkg_dir.mkdir(parents=True)
                for rel in rel_files:
                    src = providers_root / rel
                    dst = pkg_dir / rel
                    dst.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(src, dst)
                    dst.chmod(0o755)
                ctrl_dir = pkg_dir / "DEBIAN"
                ctrl_dir.mkdir()
                provider_depends = ", ".join(
                    (
                        f"tessera (= {package_version})",
                        *merge_dependencies(
                            DEB_PROVIDER_DEPENDS.get(pkg_name, ()),
                            provider_shlibs.get(pkg_name, ""),
                        ),
                    )
                )
                (ctrl_dir / "control").write_text(
                    f"Package: {pkg_name}\nVersion: {package_version}\nArchitecture: {arch}\n"
                    f"Maintainer: {maintainer}\nSection: x11\nPriority: optional\n"
                    f"Depends: {provider_depends}\n"
                    f"Recommends: {DEB_PROVIDER_RECOMMENDS[pkg_name]}\n"
                    f"Provides: {UI_VIRTUAL} (= {package_version})\n"
                    f"Description: UI provider for Tessera ({pkg_name})\n"
                )
                doc_dir = pkg_dir / f"usr/share/doc/{pkg_name}"
                doc_dir.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(license_file, doc_dir / "copyright")
                shutil.copyfile(notices, doc_dir / "THIRD_PARTY_LICENSES.txt")
                run(
                    "dpkg-deb",
                    "--root-owner-group",
                    "--build",
                    str(pkg_dir),
                    str(output / f"{pkg_name}_{package_version}_{arch}.deb"),
                )


def rpm(payload, output, package_version, spdx, temporary, providers_root, providers):
    top = temporary / "rpmbuild"
    for directory in ("SOURCES", "SPECS", "BUILD", "BUILDROOT", "RPMS", "SRPMS"):
        (top / directory).mkdir(parents=True)
    with tarfile.open(top / "SOURCES/tessera-payload.tar.gz", "w:gz") as archive:
        archive.add(payload / "usr", arcname="usr")
        for files in providers.values():
            for rel in files:
                archive.add(providers_root / rel, arcname=rel)
    files = sorted(
        path for path in payload.rglob("*") if path.is_file()
    )
    (top / "SOURCES/tessera-files.list").write_text(
        "".join(
            ("%license " if path.name in ("LICENSE", "THIRD_PARTY_LICENSES.txt") else "")
            + "/"
            + str(path.relative_to(payload))
            + "\n"
            for path in files
        )
    )
    rpm_args = [
        "rpmbuild",
        "-bb",
        "--define",
        f"_topdir {top}",
        "--define",
        f"tessera_version {package_version}",
        "--define",
        f"tessera_spdx {spdx}",
    ]
    for pkg_name, rel_files in providers.items():
        (top / f"SOURCES/{pkg_name}-files.list").write_text(
            "".join(f"/{f}\n" for f in rel_files)
        )
    rpm_args.append(str(ROOT / ".github/workflows/packages/rpm/tessera-prebuilt.spec"))
    run(*rpm_args)
    for artifact in (top / "RPMS").rglob("*.rpm"):
        shutil.copy2(artifact, output / artifact.name)

def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog=(
            "Examples: python3 .github/workflows/packages/package.py stage --binaries target/release --destination /tmp/tessera-stage; "
            "python3 .github/workflows/packages/package.py rpm --output /tmp/tessera-packages; "
            "python3 .github/workflows/packages/package.py deb --maintainer 'Your Name <your-address>' --output /tmp/tessera-packages; "
            "python3 .github/workflows/packages/package.py -p official license (rewrites the licence fields and licence URLs of the recipes and the AppStream file in place). "
            "TESSERA_LICENSE_FILE and TESSERA_LICENSE_SPDX override the build's licence file and SPDX expression. "
            "Run deb on Debian with dpkg-dev and GTK4 runtime/development packages; rpm on Fedora with rpm-build. "
            "Builds use cargo --offline --locked; provision the toolchain, dependencies and Cargo cache beforehand. "
            "No package installation, publication or user service activation is performed."
        ),
    )
    parser.add_argument("format", choices=("stage", "deb", "rpm", "provider-manifest", "license"))
    parser.add_argument(
        "--binaries",
        type=Path,
        help="use existing native release binaries instead of building",
    )
    parser.add_argument(
        "--destination", type=Path, help="new staging directory (stage only)"
    )
    parser.add_argument(
        "--output", type=Path, help="local artifact directory (deb/rpm)"
    )
    parser.add_argument(
        "--maintainer",
        help="real Debian package maintainer, supplied by the local builder",
    )
    parser.add_argument(
        "--without-systemd", action="store_true", help="omit the optional user unit"
    )
    parser.add_argument(
        "-p",
        "--package",
        choices=tuple(LICENSES),
        default="tessera-app",
        help="the build whose tessera and tessera-gui to build: the core or the official build, whose packages pro/packaging.env names",
    )
    args = parser.parse_args()
    package_version = version()
    if args.format == "stage" and not args.destination:
        parser.error("stage requires --destination")
    if args.format in ("deb", "rpm") and not args.output:
        parser.error("deb/rpm require --output")
    if args.format == "deb" and (
        not args.maintainer or "\n" in args.maintainer or "\r" in args.maintainer
    ):
        parser.error("deb requires a real, single-line --maintainer")
    required = {
        "deb": ("dpkg", "dpkg-deb", "dpkg-shlibdeps"),
        "rpm": ("rpmbuild",),
        "stage": (),
        "provider-manifest": (),
        "license": (),
    }
    for executable in required[args.format]:
        if not shutil.which(executable):
            parser.error(f"required native packaging tool unavailable: {executable}")
    license = build_license(args.package)
    if args.format == "license":
        for field in LICENSE_FIELDS:
            relicense(ROOT / field, field, license[1])
        for field in LICENSE_URL_FIELDS:
            relicense(ROOT / field, field, build_license_url(args.package), LICENSE_URL_FIELDS)
        return
    with tempfile.TemporaryDirectory(
        prefix="tessera-package-"
    ) as temporary:
        temporary = Path(temporary)
        official = official_packages() if args.package == "official" else None
        binaries = args.binaries
        if binaries is None:
            target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
            # The official build lives in its own workspace; its binaries land beside the core's.
            workspace = (
                ("--manifest-path", str(ROOT / "pro/Cargo.toml"), "--target-dir", str(target))
                if official
                else ()
            )
            # The base binary carries no UI toolkit: the providers arrive as the
            # plugin libraries the provider packages ship.
            run(
                "cargo",
                "build",
                "--release",
                "--offline",
                "--locked",
                "--bins",
                *workspace,
                "-p",
                official["TESSERA_OFFICIAL_PACKAGE"] if official else args.package,
                "--no-default-features",
                "--features",
                "ui-plugins",
                cwd=ROOT,
            )
            # The worker is built on its own: its `sidecar` default feature is what
            # builds the tessera-layout-worker binary, and `--no-default-features`
            # would drop it. The public build has no worker.
            if official:
                run(
                    "cargo",
                    "build",
                    "--release",
                    "--offline",
                    "--locked",
                    "--bins",
                    "--manifest-path",
                    str(ROOT / "pro/Cargo.toml"),
                    "--target-dir",
                    str(target),
                    "-p",
                    official["TESSERA_WORKER_PACKAGE"],
                    cwd=ROOT,
                )
            run(
                "cargo",
                "build",
                "--release",
                "--offline",
                "--locked",
                "-p",
                "tessera-ui-plugin-gtk",
                "-p",
                "tessera-ui-plugin-qt",
                cwd=ROOT,
            )
            binaries = target / "release"
        payload = args.destination if args.format == "stage" else temporary / "payload"
        notices = build_notices(args.package)
        manifest = stage(payload, binaries.resolve(), license, not args.without_systemd, official is not None, notices)
        providers_root = temporary / "providers"
        providers = stage_providers(providers_root, binaries.resolve())
        if args.format == "stage":
            print(json.dumps(manifest, indent=2))
        elif args.format == "provider-manifest":
            print(json.dumps(providers, indent=2))
        else:
            args.output.mkdir(parents=True, exist_ok=True)
            if args.format == "deb":
                deb(payload, args.output.resolve(), package_version, args.maintainer, license[0], providers_root, providers, notices)
            else:
                rpm(payload, args.output.resolve(), package_version, license[1], temporary, providers_root, providers)

if __name__ == "__main__":
    main()
