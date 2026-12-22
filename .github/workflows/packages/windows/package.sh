#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build and package Tessera for Windows in one idempotent step: a portable .zip
# and (unless WITH_MSI=0) an .msi. Git Bash on the runner; the packaging half also
# runs on macOS and Linux against prebuilt executables (BIN_DIR).
# Usage: package.sh [out-dir]   (default out-dir: <repo>/target/dist)
#   Builds tessera.exe (console CLI), tessera-gui.exe (GUI subsystem: Start Menu shortcut,
#   Run value, relaunch) and, in the official build, the layout worker for <WIN_ARCH>-pc-windows-msvc, then writes
#   tessera-<version>-windows-<WIN_ARCH>.{zip,msi} into out-dir. <version> is the
#   workspace version in Cargo.toml (.github/workflows/packages/release_version.py sets it for a release).
#   Every run rebuilds the outputs from scratch. The out-dir must be empty or hold
#   only a previous run's outputs, so a mistyped path is never wiped.
#   The zip is byte-reproducible (sorted entries, no host metadata, every mtime at
#   SOURCE_DATE_EPOCH, default: the HEAD commit time); the .msi is not (WiX stamps
#   a fresh PackageCode/ProductCode and the build time into each build).
# Environment:
#   PROFILE=release|debug  cargo profile to build (default: release)
#   BIN_DIR=<dir>          skip the build and package the tessera.exe, tessera-gui.exe
#                          and (official build) tessera-layout-worker.exe found there
#   VERSION=<x.y.z[-pre.N]> override the Cargo.toml version; the file names keep it whole,
#                          the MSI ProductVersion takes its numeric x.y.z core
#   WITH_MSI=0             skip the .msi (no WiX needed)
#   RUNTIME_LOCK=<file>    the pinned runtime list (default: runtime.lock next to this script)
#   RUNTIME_NUPKG=<file>   use this local nupkg instead of downloading the pinned one; it
#                          must still match the sha256 in the lock
#   RUNTIME_CACHE=<dir>    where the downloaded nupkg is kept (default: <repo>/target/runtime-cache)
#   WIN_ARCH=x86_64|aarch64  target architecture (default: x86_64); aarch64 builds
#                          aarch64-pc-windows-msvc and passes `-arch arm64` to WiX
#   TESSERA_LICENSE_FILE=<file> ship this licence instead of the one crates/tessera-pro/packaging.env names
# With crates/tessera-pro/packaging.env (release/prepare-official-tree.sh) this packages the official build:
# its packages, licence, third-party notices and the layout worker. Without it, the core build:
# the tessera-app binaries, the GPL LICENSE and THIRD_PARTY_LICENSES.txt, no worker.
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$script_dir/../../../.." && pwd)
exes=(tessera.exe tessera-gui.exe)
if [ -f "$root/crates/tessera-pro/packaging.env" ]; then
    # shellcheck source=/dev/null
    . "$root/crates/tessera-pro/packaging.env"
    package=$TESSERA_OFFICIAL_PACKAGE edition=official licence=$TESSERA_OFFICIAL_LICENSE
    notices=THIRD_PARTY_LICENSES.txt
    exes+=(tessera-layout-worker.exe)
else
    package=tessera-app edition=core licence=LICENSE notices=THIRD_PARTY_LICENSES.txt
fi
licence=${TESSERA_LICENSE_FILE:-$root/$licence}
notices=$root/$notices
out_dir=${1:-$root/target/dist}
case $out_dir in /* | [A-Za-z]:[\\/]*) ;; *) out_dir=$PWD/$out_dir ;; esac
arch=${WIN_ARCH:-x86_64}
case $arch in
x86_64) wix_arch=x64 ;;
aarch64) wix_arch=arm64 ;;
*)
    echo "WIN_ARCH must be x86_64 or aarch64, not $arch" >&2
    exit 2
    ;;
esac
triple=$arch-pc-windows-msvc
profile=${PROFILE:-release}
case $profile in release | debug) ;; *)
    echo "PROFILE must be release or debug, not $profile" >&2
    exit 2
    ;;
esac
version=${VERSION:-$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)}
stem="tessera-${version}-windows-${arch}"

if [ -d "$out_dir" ]; then
    for entry in "$out_dir"/* "$out_dir"/.[!.]*; do
        [ -e "$entry" ] || continue
        case ${entry##*/} in
        tessera-*-windows-*.zip | tessera-*-windows-*.msi | tessera-*-windows-*.wixpdb) ;;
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

# The Microsoft Store alias `python3` on Windows exits 9009 without running: probe.
python=
for candidate in python3 python; do
    if "$candidate" -c 'import zipfile' >/dev/null 2>&1; then
        python=$candidate
        break
    fi
done
[ -n "$python" ] || {
    echo "package.sh needs python3 (or python) for the zip" >&2
    exit 1
}
: "${SOURCE_DATE_EPOCH:=$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 315532800)}"
export SOURCE_DATE_EPOCH

# The Windows App Runtime (WinUI 3) ships beside the executables: fetch the pinned nupkg, refuse a
# different sha256 (nupkg or license.txt), and unpack the files runtime.lock lists. Before the
# build, so a bad pin fails fast.
runtime_lock=${RUNTIME_LOCK:-$script_dir/runtime.lock}
runtime_nupkg=${RUNTIME_NUPKG:-}
if [ -z "$runtime_nupkg" ]; then
    cache=${RUNTIME_CACHE:-$root/target/runtime-cache}
    mkdir -p "$cache"
    runtime_nupkg=$cache/$(sed -n 's/^package //p' "$runtime_lock").$(sed -n 's/^version //p' "$runtime_lock").nupkg
    if [ ! -f "$runtime_nupkg" ]; then
        curl -fsSL --retry 3 -o "$runtime_nupkg.part" "$(sed -n 's/^url //p' "$runtime_lock")"
        mv "$runtime_nupkg.part" "$runtime_nupkg"
    fi
fi
stage_root=$(mktemp -d)
trap 'rm -rf "$stage_root"' EXIT
runtime_dir=$stage_root/runtime
"$python" - "$runtime_lock" "$runtime_nupkg" "$wix_arch" "$runtime_dir" "$licence" <<'PY'
import hashlib, io, os, sys, zipfile

lock_path, nupkg_path, arch, dest, eula_path = sys.argv[1:]
lock = {}
files = []
for line in open(lock_path, encoding="utf-8"):
    line = line.strip()
    if line and not line.startswith("#"):
        key, value = line.split(" ", 1)
        if key == "file":
            files.append(value)
        else:
            lock[key] = value

def sha256(data):
    return hashlib.sha256(data).hexdigest()

data = open(nupkg_path, "rb").read()
if sha256(data) != lock["nupkg_sha256"]:
    sys.exit(f"{nupkg_path}: sha256 {sha256(data)} is not the pinned {lock['nupkg_sha256']}")
nupkg = zipfile.ZipFile(io.BytesIO(data))
license_bytes = nupkg.read("license.txt")
license_hash = sha256(license_bytes)
if license_hash != lock["license_sha256"]:
    sys.exit(f"license.txt sha256 {license_hash} is not the accepted {lock['license_sha256']}")
notice_bytes = nupkg.read("NOTICE.txt")
if sha256(notice_bytes) != lock["notice_sha256"]:
    sys.exit(f"NOTICE.txt sha256 {sha256(notice_bytes)} is not the accepted {lock['notice_sha256']}")
os.makedirs(dest, exist_ok=True)
with open(os.path.join(dest, "WindowsAppRuntime-LICENSE.txt"), "wb") as out:
    out.write(license_bytes)
with open(os.path.join(dest, "WindowsAppRuntime-NOTICE.txt"), "wb") as out:
    out.write(notice_bytes)

def rtf(text):
    body = []
    for ch in text.replace("\r\n", "\n"):
        if ch == "\n":
            body.append("\\par\n")
        elif ch in "\\{}":
            body.append("\\" + ch)
        elif ord(ch) > 127:
            code = ord(ch)
            if code > 0xFFFF:
                code -= 0x10000
                for unit in (0xD800 + (code >> 10), 0xDC00 + (code & 0x3FF)):
                    body.append(f"\\u{unit - 0x10000 if unit > 32767 else unit}?")
            else:
                body.append(f"\\u{code - 0x10000 if code > 32767 else code}?")
        else:
            body.append(ch)
    return "{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Segoe UI;}}\\fs18 " + "".join(body) + "}"

# The MSI license dialog: the Tessera agreement, then the Microsoft terms whose end-user
# agreement the Windows App SDK license requires.
eula = open(eula_path, encoding="utf-8").read()
with open(os.path.join(dest, "Tessera-License.rtf"), "w", encoding="ascii") as out:
    out.write(
        rtf(
            eula.rstrip()
            + "\n\n" + "=" * 70 + "\n\n"
            + "MICROSOFT SOFTWARE LICENSE TERMS FOR THE WINDOWS APP SDK RUNTIME INCLUDED WITH TESSERA\n\n"
            + license_bytes.decode("utf-8-sig")
        )
    )
msix = zipfile.ZipFile(io.BytesIO(nupkg.read(lock["msix"].replace("{arch}", arch))))
for name in files:
    target = os.path.join(dest, *name.split("/"))
    os.makedirs(os.path.dirname(target), exist_ok=True)
    with open(target, "wb") as out:
        out.write(msix.read(name))
PY

if [ -n "${BIN_DIR:-}" ]; then
    bin_dir=$BIN_DIR
else
    bin_dir=${CARGO_TARGET_DIR:-$root/target}/$triple/$profile
    cd "$root"
    flag=
    [ "$profile" = release ] && flag=--release
    # The release job exports RUSTFLAGS, which replaces the target rustflags of .cargo/config.toml,
    # so the static CRT is repeated here.
    export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C target-feature=+crt-static"
    cargo build $flag --locked -p "$package" \
        --target-dir "${CARGO_TARGET_DIR:-$root/target}" --target "$triple"
    if [ "$edition" = official ]; then
        cargo build $flag --locked -p "$TESSERA_WORKER_PACKAGE" --features sidecar \
            --target-dir "${CARGO_TARGET_DIR:-$root/target}" --target "$triple"
    fi
    if [ -n "${TESSERA_OFFICIAL_BIN:-}" ]; then
        mkdir -p "$stage_root/programs"
        cp "$bin_dir/$TESSERA_OFFICIAL_BIN.exe" "$stage_root/programs/tessera.exe"
        cp "$bin_dir/$TESSERA_OFFICIAL_GUI.exe" "$stage_root/programs/tessera-gui.exe"
        cp "$bin_dir/tessera-layout-worker.exe" "$stage_root/programs/"
        bin_dir=$stage_root/programs
    fi
    # Only a Windows host can run the exe: the binary must report the packaged version. Only
    # tessera.exe can: tessera-gui.exe has no console to print to.
    case ${OSTYPE:-} in msys* | cygwin*)
        bash "$script_dir/../check-edition.sh" "$edition" "$bin_dir/tessera.exe"
        reported=$("$bin_dir/tessera.exe" --version | awk '{print $NF}' | tr -d '\r')
        [ "$reported" = "$version" ] || {
            echo "tessera.exe reports $reported, not $version" >&2
            exit 1
        }
        ;;
    esac
fi
for exe in "${exes[@]}"; do
    [ -f "$bin_dir/$exe" ] || {
        echo "missing $bin_dir/$exe" >&2
        exit 1
    }
    # Import names are plain ASCII in the PE import table: a vcruntime/msvcp import means a dynamic CRT.
    if grep -aqiE 'vcruntime[0-9]*(_[0-9])?\.dll|msvcp[0-9]+\.dll' "$bin_dir/$exe"; then
        echo "$bin_dir/$exe imports the VC++ runtime; link the CRT statically (crt-static)" >&2
        exit 1
    fi
done

out_dir=$(mkdir -p "$out_dir" && cd "$out_dir" && pwd)
# A rerun replaces, never updates, what an earlier (or interrupted) run left.
rm -f "$out_dir"/tessera-*-windows-"$arch".zip "$out_dir"/tessera-*-windows-"$arch".msi \
    "$out_dir"/tessera-*-windows-"$arch".wixpdb

"$python" - "$stage_root/$stem.zip" "$stem" "$runtime_dir" "$licence" \
    "$notices" "${exes[@]/#/$bin_dir/}" <<'PY'
import os, sys, time, zipfile

archive, stem, runtime_dir, licence, notices, *files = sys.argv[1:]
entries = {os.path.basename(path): path for path in files}
entries["LICENSE"] = licence
entries["THIRD_PARTY_LICENSES.txt"] = notices
for folder, _, names in os.walk(runtime_dir):
    for name in names:
        path = os.path.join(folder, name)
        entries[os.path.relpath(path, runtime_dir).replace(os.sep, "/")] = path
# Zip timestamps start in 1980; they carry no zone, so UTC keeps them host-independent.
stamp = time.gmtime(max(int(os.environ["SOURCE_DATE_EPOCH"]), 315532800))[:6]
with zipfile.ZipFile(archive, "w") as zf:
    for arcname in sorted(entries):
        info = zipfile.ZipInfo(f"{stem}/{arcname}", stamp)
        info.create_system = 0  # MS-DOS on every host: no Unix mode bits in the entry
        info.compress_type = zipfile.ZIP_DEFLATED
        with open(entries[arcname], "rb") as source:
            zf.writestr(info, source.read(), compresslevel=9)
PY
mv "$stage_root/$stem.zip" "$out_dir/$stem.zip"

if [ "${WITH_MSI:-1}" = 1 ]; then
    # An MSI ProductVersion is numeric (major.minor.build): 0.1.0-alpha.1 installs as 0.1.0.
    worker=()
    [ "$edition" = official ] && worker=(-d Worker=1)
    wix build -arch "$wix_arch" -d "Version=${version%%-*}" -d "BinDir=$bin_dir" -d "RuntimeDir=$runtime_dir" -d "LicenseFile=$licence" -d "ThirdPartyFile=$notices" ${worker[@]+"${worker[@]}"} -ext WixToolset.UI.wixext \
        -pdbtype none -o "$out_dir/$stem.msi" "$script_dir/tessera.wxs"
fi
ls -la "$out_dir"
