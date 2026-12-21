#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build and package Tessera for the Linux distribution this runs on, in one idempotent step.
# Usage: package.sh [out-dir]   (default out-dir: <repo>/target/dist)
#   Debian/Ubuntu (dpkg-buildpackage): tessera, tessera-ui-gtk and tessera-ui-qt .deb.
#   Fedora (rpmbuild, .github/workflows/packages/rpm/tessera-source.spec): the .rpm set.
#   Arch (makepkg, .github/workflows/packages/arch/PKGBUILD.worktree): the .pkg.tar.zst set.
#   Packages the working tree (tracked and untracked, non-ignored files), so a version
#   synchronized by .github/workflows/packages/release_version.py is packaged as is. Every run rebuilds
#   from scratch in /var/tmp/tessera-package-linux and the packages are expected to be
#   byte-reproducible (SOURCE_DATE_EPOCH, default: the HEAD commit time; build paths
#   remapped out of the binaries). The out-dir must be empty or hold only a previous
#   run's outputs, so a mistyped path is never wiped.
#   TESSERA_PACKAGE_FORMAT=deb|rpm|pacman picks the format; by default the one packaging
#   tool the host has. Cargo must have network or a warm cache for `cargo fetch --locked`.
#   The Arch build runs makepkg as the `tessera-builder` user (created when running as root).
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$script_dir/../../../.." && pwd)
out_dir=${1:-$root/target/dist}
case $out_dir in /*) ;; *) out_dir=$PWD/$out_dir ;; esac

if [ -d "$out_dir" ]; then
    for entry in "$out_dir"/* "$out_dir"/.[!.]*; do
        [ -e "$entry" ] || continue
        case ${entry##*/} in
        tessera_*.deb | tessera-ui-*_*.deb | tessera-*.rpm | tessera-*.pkg.tar.*) ;;
        *)
            echo "refusing to clear $out_dir: it holds ${entry##*/}, not only package.sh outputs" >&2
            exit 2
            ;;
        esac
    done
elif [ -e "$out_dir" ] || [ -L "$out_dir" ]; then
    echo "refusing to clear $out_dir: it is not a directory" >&2
    exit 2
fi

format=${TESSERA_PACKAGE_FORMAT:-}
if [ -z "$format" ]; then
    found=()
    command -v dpkg-buildpackage >/dev/null && found+=(deb)
    command -v rpmbuild >/dev/null && found+=(rpm)
    command -v makepkg >/dev/null && found+=(pacman)
    [ "${#found[@]}" -eq 1 ] || {
        echo "package.sh needs exactly one of dpkg-buildpackage, rpmbuild, makepkg (found: ${found[*]:-none}); set TESSERA_PACKAGE_FORMAT=deb|rpm|pacman" >&2
        exit 3
    }
    format=${found[0]}
fi

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
# A semver prerelease (0.1.0-alpha.1) is 0.1.0~alpha.1 for Debian and RPM (the tilde sorts it
# before 0.1.0) and 0.1.0_alpha.1 for pacman (pkgver may not hold a hyphen).
tilde='~' # a variable: bash 3.2 keeps the backslash of an escaped \~ in the replacement
native=${version//-/$tilde}
pkgver=${version//-/_}
# The recipe's own version must be the Cargo.toml one, or the artifact is mislabeled.
case $format in
deb) grep -q "^tessera (${native}-" "$root/packages/debian/changelog" ;;
rpm) grep -qx "Version: *${native}" "$root/packages/rpm/tessera-source.spec" ;;
pacman) grep -qx "pkgver=${pkgver}" "$root/packages/arch/PKGBUILD.worktree" ;;
*)
    echo "unknown TESSERA_PACKAGE_FORMAT: $format" >&2
    exit 3
    ;;
esac || {
    echo "the $format recipe is not at Cargo.toml version $version; run .github/workflows/packages/release_version.py $version" >&2
    exit 4
}

# `-c safe.directory`: the container runs as root while the checkout may belong to another uid.
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -c safe.directory="$root" -C "$root" log -1 --format=%ct)}
export SOURCE_DATE_EPOCH
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}
# A fixed path: rustc bakes env!("CARGO_MANIFEST_DIR") and Cargo's path-based package ids
# into the binaries and --remap-path-prefix does not cover them, so a checkout-dependent
# build directory would give different bytes per checkout. One run at a time per host.
work=${TESSERA_PACKAGE_WORK:-/var/tmp/tessera-package-linux}
if [ -e "$work" ] && [ ! -e "$work/.tessera-package-linux" ]; then
    echo "refusing to clear $work: not a previous package.sh work dir (TESSERA_PACKAGE_WORK)" >&2
    exit 2
fi
# Own target dir: the package build turns features on and must never overwrite target/release.
export CARGO_TARGET_DIR=$work/target
# Same bytes from any checkout path.
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--remap-path-prefix=$work=/build/tessera --remap-path-prefix=$CARGO_HOME=/build/cargo"
# The same for the C and C++ the build scripts compile (assert() embeds __FILE__ in .rodata); rustc's
# flag never reaches cc.
prefix_map="-ffile-prefix-map=$work=/build/tessera -ffile-prefix-map=$CARGO_HOME=/build/cargo"
export CFLAGS="${CFLAGS:+$CFLAGS }$prefix_map"
export CXXFLAGS="${CXXFLAGS:+$CXXFLAGS }$prefix_map"

cd "$root"
rm -rf "$work"
mkdir -p "$work"
touch "$work/.tessera-package-linux"
cargo fetch --locked
# The official build's Pro workspace (release/prepare-official-tree.sh); the core build has none.
if [ -f pro/packaging.env ]; then cargo fetch --locked --manifest-path pro/Cargo.toml; fi

# The working tree's files (deleted-but-tracked ones skipped), as one NUL-separated list.
# The recipes build Pro from pro/ and its `core` submodule (release/prepare-official-tree.sh),
# separate checkouts the core repository's ls-files never lists, so each adds its own files.
tree_files() {
    local repo prefix file
    for repo in . pro pro/core; do
        [ "$repo" = . ] || [ -e "$root/$repo/.git" ] || continue
        prefix=${repo#.}
        prefix=${prefix:+$prefix/}
        git -c safe.directory='*' -C "$root/$repo" ls-files -z --cached --others --exclude-standard |
            while IFS= read -r -d '' file; do
                file=$prefix$file
                # A submodule's gitlink is a directory: its files come from its own pass.
                if [ -d "$root/$file" ] && [ ! -L "$root/$file" ]; then continue; fi
                if [ -e "$root/$file" ] || [ -L "$root/$file" ]; then printf '%s\0' "$file"; fi
            done
    done
}

stage_tree() {
    mkdir "$work/src"
    tree_files | tar -C "$root" --null -T - -cf - | tar -C "$work/src" -xf -
}

case $format in
deb)
    stage_tree
    rm -rf "$work/src/debian"
    cp -a "$root/packages/debian" "$work/src/debian"
    # Tests run in the CI gate, not in the package build.
    (cd "$work/src" && DEB_BUILD_OPTIONS=nocheck dpkg-buildpackage -b -us -uc -d)
    rm -rf "$out_dir"
    "$script_dir/../collect-debs.sh" "$work" "$out_dir" "$native"
    "$script_dir/../check-provider-debs.sh" "$out_dir"
    ;;
rpm)
    sources=$work/rpmbuild/SOURCES
    mkdir -p "$sources"
    # Source0 and %autosetup name the tarball and its top directory after the spec's Version.
    tree_files | LC_ALL=C tar -C "$root" --null -T - -cf - --transform "s,^,tessera-$native/," \
        --mtime="@$SOURCE_DATE_EPOCH" --owner=0 --group=0 --numeric-owner --mode=go-w |
        gzip -n >"$sources/tessera-$native.tar.gz"
    # The layout worker ships only with pro/packaging.env staged; an empty -f list
    # fails rpmbuild, so the spec gates it behind the `worker` bcond (same known-empty
    # precedent as _debugsource_packages above). The flag is what selects the branch:
    # rpm 6 (Fedora 43) leaves the bcond default out of the `with` macro, so the flag
    # must always be passed.
    worker_flag=(--without worker)
    if [ -f pro/packaging.env ]; then worker_flag=(--with worker); fi
    rpmbuild -bb --nodeps "${worker_flag[@]}" --undefine=_debugsource_packages --define "_topdir $work/rpmbuild" "$root/packages/rpm/tessera-source.spec"
    rm -rf "$out_dir"
    mkdir -p "$out_dir"
    find "$work/rpmbuild/RPMS" -name '*.rpm' -exec cp {} "$out_dir" \;
    ;;
pacman)
    as_builder=()
    if [ "$(id -u)" -eq 0 ]; then
        # makepkg refuses root: it builds as an unprivileged user that can read the toolchain.
        id -u tessera-builder >/dev/null 2>&1 || useradd --create-home tessera-builder
        chmod 755 "$HOME"
        chmod -R a+rX "$CARGO_HOME" "${RUSTUP_HOME:-$HOME/.rustup}" 2>/dev/null || true
        as_builder=(runuser -u tessera-builder --)
    fi
    stage_tree
    mkdir -p "$work/arch/out"
    cp "$root/packages/arch/PKGBUILD.worktree" "$work/arch/PKGBUILD"
    [ "${#as_builder[@]}" -eq 0 ] || chown -R tessera-builder "$work/arch" "$work/src"
    (
        cd "$work/arch"
        # makepkg overwrites RUSTFLAGS from /etc/makepkg.conf.d/rust.conf, which would drop the path remap;
        # cargo reads CARGO_ENCODED_RUSTFLAGS (0x1f separated) first and makepkg leaves it alone. The two
        # makepkg defaults are repeated here. gold's dynamic symbol order follows the random order cxx-qt-build
        # emits the Qt link libraries in, so the Qt plugin differed between builds; GNU ld did not (8 of 8).
        rustflags="$RUSTFLAGS -C force-frame-pointers=yes -C debuginfo=2 -C link-arg=-fuse-ld=bfd"
        # makepkg.conf also overwrites CFLAGS and CXXFLAGS, so a config of our own appends the prefix map to
        # the distro flags after they are sourced (the .d drop-ins included, as makepkg would).
        {
            echo 'source /etc/makepkg.conf'
            # shellcheck disable=SC2016
            echo 'for c in /etc/makepkg.conf.d/*.conf; do [ -r "$c" ] && source "$c"; done'
            printf 'CFLAGS+=" %s"\nCXXFLAGS+=" %s"\n' "$prefix_map" "$prefix_map"
        } >"$work/arch/makepkg.conf"
        "${as_builder[@]}" env TESSERA_SOURCE_DIR="$work/src" PKGDEST="$work/arch/out" \
            CARGO_ENCODED_RUSTFLAGS="$(printf '%s' "$rustflags" | tr ' ' '\037')" \
            makepkg --config "$work/arch/makepkg.conf" --nodeps --noconfirm --force -p PKGBUILD
    )
    rm -rf "$out_dir"
    mkdir -p "$out_dir"
    cp "$work/arch/out"/tessera-*.pkg.tar.* "$out_dir"
    ;;
esac
rm -rf "$work"
echo "packaged $format $version into $out_dir"
