#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build, bundle and package Tessera for macOS in one idempotent step.
# Usage: package.sh [--install] [--bundle-only] [out-dir]   (default out-dir: <repo>/target/dist)
#   Builds both slices (app + sidecar worker), fuses them with lipo, checks the
#   binaries report the Cargo.toml version, assembles Tessera.app (bundle-app.sh),
#   writes the .zip and .dmg (package-artifacts.sh) and checks them
#   (verify-artifacts.sh). Every run rebuilds the outputs from scratch and the
#   .zip is byte-reproducible (SOURCE_DATE_EPOCH, default: the HEAD commit time);
#   the .dmg never is (the image tool). The out-dir must be empty or hold only a
#   previous run's outputs, so a mistyped path is never wiped.
#   --install      also replaces /Applications/Tessera.app with the new bundle.
#   --bundle-only  stops after Tessera.app: the release job notarizes it, then
#                  runs package-artifacts.sh and verify-artifacts.sh itself.
#   TESSERA_PACKAGE_PROFILE=debug  packages debug binaries (CI exercises the
#                  packaging on every change); the default is release, whose
#                  universal binaries are stripped with `strip -x`.
#   Signing follows bundle-app.sh: CODESIGN_IDENTITY, TESSERA_CODESIGN_IDENTITY
#   or ad hoc (the Accessibility grant must then be renewed after each build).
set -euo pipefail

install=0
bundle_only=0
while [ "${1:-}" = --install ] || [ "${1:-}" = --bundle-only ]; do
    case $1 in
    --install) install=1 ;;
    --bundle-only) bundle_only=1 ;;
    esac
    shift
done
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$script_dir/../../../.." && pwd)
out_dir=${1:-$root/target/dist}
case $out_dir in /*) ;; *) out_dir=$PWD/$out_dir ;; esac
profile=${TESSERA_PACKAGE_PROFILE:-release}
case $profile in
release) profile_flag=(--release) ;;
debug) profile_flag=() ;;
*)
    echo "TESSERA_PACKAGE_PROFILE must be release or debug, got $profile" >&2
    exit 2
    ;;
esac

if [ -d "$out_dir" ]; then
    for entry in "$out_dir"/* "$out_dir"/.[!.]*; do
        [ -e "$entry" ] || continue
        case ${entry##*/} in
        Tessera.app | tessera-*-macos-universal.zip | tessera-*-macos-universal.dmg) ;;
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
[ "$(uname -s)" = Darwin ] || {
    echo "package.sh needs macOS (lipo, codesign, hdiutil)" >&2
    exit 3
}

target_dir=${CARGO_TARGET_DIR:-$root/target}
universal="$target_dir/universal"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}
export SOURCE_DATE_EPOCH

# A packed dSYM needs debug info to split: the release profile has none, so without this the
# release step "Archive the debug symbols (dSYM)" finds no .dSYM bundle.
if [ -n "${CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO:-}" ]; then
    export CARGO_PROFILE_RELEASE_DEBUG=${CARGO_PROFILE_RELEASE_DEBUG:-line-tables-only}
fi

# The official build's package names: TESSERA_OFFICIAL_PACKAGE, TESSERA_WORKER_PACKAGE.
# shellcheck source=/dev/null
. "$root/pro/packaging.env"
cd "$root"
for triple in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build ${profile_flag[@]+"${profile_flag[@]}"} --locked --manifest-path pro/Cargo.toml -p "$TESSERA_OFFICIAL_PACKAGE" \
        --target-dir "$target_dir" --target "$triple"
    cargo build ${profile_flag[@]+"${profile_flag[@]}"} --locked --manifest-path pro/Cargo.toml -p "$TESSERA_WORKER_PACKAGE" \
        --features sidecar --target-dir "$target_dir" --target "$triple"
done
rm -rf "$universal"
mkdir -p "$universal"
for exe in tessera tessera-layout-worker; do
    input=$exe
    if [ "$exe" = tessera ]; then input=${TESSERA_OFFICIAL_BIN:-tessera}; fi
    lipo -create -output "$universal/$exe" \
        "$target_dir/aarch64-apple-darwin/$profile/$input" \
        "$target_dir/x86_64-apple-darwin/$profile/$input"
    if [ "$profile" = release ]; then strip -x "$universal/$exe"; fi
done
reported=$("$universal/tessera" --version | awk '{print $NF}')
[ "$reported" = "$version" ] || {
    echo "tessera reports version $reported, Cargo.toml has $version" >&2
    exit 1
}

rm -rf "$out_dir"
"$script_dir/bundle-app.sh" "$version" "$universal" "$out_dir"
if [ "$bundle_only" -eq 0 ]; then
    "$script_dir/package-artifacts.sh" "$version" "$out_dir/Tessera.app" "$out_dir"
    "$script_dir/verify-artifacts.sh" "$version" "$out_dir"
fi

if [ "$install" -eq 1 ]; then
    # Copy beside the old bundle and swap by rename: a failed copy leaves the installed app intact.
    new=/Applications/.Tessera.app.new
    old=/Applications/.Tessera.app.old
    rm -rf "$new" "$old"
    ditto "$out_dir/Tessera.app" "$new"
    if [ -e /Applications/Tessera.app ]; then mv /Applications/Tessera.app "$old"; fi
    mv "$new" /Applications/Tessera.app
    rm -rf "$old"
    echo "installed /Applications/Tessera.app ($version)"
    # Put the CLI on the PATH of new terminals; idempotent, never fatal. TESSERA_PATHS_D is a test seam.
    paths_file="${TESSERA_PATHS_D:-/etc/paths.d}/tessera"
    want=/Applications/Tessera.app/Contents/MacOS
    if [ "$(cat "$paths_file" 2>/dev/null)" = "$want" ]; then
        :
    elif [ -n "${TESSERA_PATHS_D:-}" ]; then
        printf '%s\n' "$want" >"$paths_file"
    elif printf '%s\n' "$want" | sudo tee "$paths_file" >/dev/null; then
        echo "wrote $paths_file: open a new terminal to use 'tessera'"
    else
        echo "warning: sudo declined; 'tessera' is not on PATH. Run: echo $want | sudo tee $paths_file" >&2
    fi
fi
