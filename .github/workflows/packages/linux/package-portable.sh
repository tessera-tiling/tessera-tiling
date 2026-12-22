#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build the portable Linux artifacts of Tessera in one idempotent step: a tarball, an
# AppImage and a Flatpak bundle. The native deb/rpm/Arch packages are .github/workflows/packages/linux/package.sh.
# Usage: package-portable.sh [out-dir]   (default out-dir: <repo>/target/dist-portable)
#   Writes tessera-<version>-linux-<arch>.{tar.gz,AppImage,flatpak} into out-dir. <version> is
#   the workspace version in Cargo.toml; <arch> is `uname -m` (x86_64 or aarch64).
#   Every run rebuilds the outputs from scratch. The out-dir must be empty or hold only a
#   previous run's outputs, so a mistyped path is never wiped.
#   The tarball is byte-reproducible (sorted entries, root owner, every mtime at
#   SOURCE_DATE_EPOCH, default: the HEAD commit time); the AppImage and the Flatpak are not.
#   The tarball and the AppImage carry the base, the worker and both UI provider plugins and
#   link the host's GTK 4 (>= 4.18) and libadwaita (>= 1.5) like the native packages do; they
#   bundle no library. The Flatpak runs on the GNOME runtime and ships the GTK provider only.
# Environment:
#   FORMATS=tarball,appimage,flatpak  artifacts to build (default: all three). A format
#                          whose tool is missing (appimagetool, flatpak-builder, flatpak)
#                          fails the run; it is never skipped silently.
#   BIN_DIR=<dir>          skip the build and package the tessera and tessera-layout-worker
#                          binaries and the two libtessera_ui_plugin_*.so found there
#   VERSION=<x.y.z>        override the Cargo.toml version
#   ARCH=<arch>            override `uname -m`
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$script_dir/../../../.." && pwd)
out_dir=${1:-$root/target/dist-portable}
case $out_dir in /*) ;; *) out_dir=$PWD/$out_dir ;; esac
version=${VERSION:-$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)}
arch=${ARCH:-$(uname -m)}
stem="tessera-${version}-linux-${arch}"
app_id=app.tesseratiling.Tessera

formats=${FORMATS:-tarball,appimage,flatpak}
for format in ${formats//,/ }; do
    case $format in
    tarball) ;;
    appimage) tool=appimagetool ;;
    flatpak) tool=flatpak-builder ;;
    *)
        echo "unknown format $format (tarball, appimage, flatpak)" >&2
        exit 2
        ;;
    esac
    [ "$format" = tarball ] || command -v "$tool" >/dev/null || {
        echo "FORMATS names $format but $tool is not installed" >&2
        exit 3
    }
    [ "$format" != flatpak ] || command -v flatpak >/dev/null || {
        echo "FORMATS names flatpak but flatpak (build-bundle) is not installed" >&2
        exit 3
    }
done

if [ -d "$out_dir" ]; then
    for entry in "$out_dir"/* "$out_dir"/.[!.]*; do
        [ -e "$entry" ] || continue
        case ${entry##*/} in
        tessera-*-linux-*.tar.gz | tessera-*-linux-*.AppImage | tessera-*-linux-*.flatpak) ;;
        *)
            echo "refusing to clear $out_dir: it holds ${entry##*/}, not only package-portable.sh outputs" >&2
            exit 2
            ;;
        esac
    done
elif [ -e "$out_dir" ] || [ -L "$out_dir" ]; then
    echo "refusing to clear $out_dir: it is not a directory" >&2
    exit 2
fi

: "${SOURCE_DATE_EPOCH:=$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 315532800)}"
export SOURCE_DATE_EPOCH

work=$(mktemp -d "${TMPDIR:-/tmp}/tessera-portable.XXXXXX")
trap 'rm -rf "$work"' EXIT

if [ -n "${BIN_DIR:-}" ]; then
    bin_dir=$BIN_DIR
else
    bin_dir=${CARGO_TARGET_DIR:-$root/target}/release
    cd "$root"
    # shellcheck source=/dev/null
    . "$root/crates/tessera-pro/packaging.env"
    # The base links no UI toolkit; the worker is built on its own because its `sidecar`
    # default feature is what builds the binary; the providers are the plugin libraries.
    cargo build --release --locked --bins -p "$TESSERA_OFFICIAL_PACKAGE" \
        --target-dir "${CARGO_TARGET_DIR:-$root/target}" --no-default-features --features ui-plugins
    cargo build --release --locked --bins -p "$TESSERA_WORKER_PACKAGE" \
        --target-dir "${CARGO_TARGET_DIR:-$root/target}"
    cargo build --release --locked -p tessera-ui-plugin-gtk -p tessera-ui-plugin-qt
fi

portable() { python3 "$root/packages/portable.py" "$@"; }

rm -rf "$out_dir"
mkdir -p "$out_dir"

for format in ${formats//,/ }; do
    case $format in
    tarball)
        portable stage tarball --binaries "$bin_dir" --destination "$work/tarball" >/dev/null
        bash "$script_dir/../check-edition.sh" official "$work/tarball/usr/bin/tessera"
        portable tarball --source "$work/tarball" --name "$stem" --output "$out_dir/$stem.tar.gz"
        ;;
    appimage)
        portable stage appimage --binaries "$bin_dir" --destination "$work/AppDir" >/dev/null
        bash "$script_dir/../check-edition.sh" official "$work/AppDir/usr/bin/tessera"
        # --no-appstream: the metainfo is validated by the packaging CI job, not here.
        ARCH=$arch appimagetool --no-appstream "$work/AppDir" "$out_dir/$stem.AppImage"
        ;;
    flatpak)
        mkdir -p "$work/flatpak"
        cp "$root/packages/flatpak/$app_id.yml" "$work/flatpak/"
        portable stage flatpak --binaries "$bin_dir" --destination "$work/flatpak/payload" \
            >/dev/null
        bash "$script_dir/../check-edition.sh" official "$work/flatpak/payload/usr/bin/tessera"
        # State dir beside the build dir: flatpak-builder hardlinks between them, which fails
        # across filesystems (the default `$PWD/.flatpak-builder` sits on the CI bind mount).
        # The state directory is disposable. Avoid a FUSE mount for cache hardlinks.
        flatpak-builder --disable-rofiles-fuse --force-clean --user --arch="$arch" --repo="$work/repo" \
            --state-dir="$work/flatpak-state" \
            "$work/flatpak-build" "$work/flatpak/$app_id.yml"
        flatpak build-bundle --arch="$arch" "$work/repo" "$out_dir/$stem.flatpak" "$app_id"
        ;;
    esac
done

echo "packaged ${formats//,/ } $version into $out_dir"
