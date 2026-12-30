#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Opt-in, no CI job runs it: compares build time and cache cost of cargo (dependency cache, default
# linker), the same plus sccache, and the same plus mold. Run it natively from the checkout root inside
# the CI image (.github/workflows/containers/base-debian-trixie) with mold, sccache and zstd installed:
#   .github/scripts/bench-linux-build.sh [cargo|sccache|mold]...
# BENCH_DIR (default: a new directory under TMPDIR) keeps the logs and results.tsv; it must be empty.
set -euo pipefail

[ "$(uname -s)" = Linux ] || {
    echo "bench-linux-build: Linux only" >&2; exit 2
}
[ $# -gt 0 ] || set -- cargo sccache mold
for tool in cargo zstd readelf; do command -v "$tool" >/dev/null || {
    echo "missing $tool" >&2; exit 2
}; done
for variant; do
    case $variant in
    cargo) ;;
    sccache | mold) command -v "$variant" >/dev/null || {
        echo "missing $variant" >&2; exit 2
    } ;;
    *)
        echo "unknown variant: $variant" >&2; exit 2
        ;;
    esac
done

dir=${BENCH_DIR:-$(mktemp -d)}
mkdir -p "$dir"
[ -z "$(ls -A "$dir")" ] || {
    echo "BENCH_DIR is not empty: $dir" >&2; exit 2
}
dir=$(cd "$dir" && pwd)

# The environment of the linux-build job in ci.yml; anything else that changes a build is cleared.
export CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR="$dir/target" RUSTC_WRAPPER=
unset CARGO_ENCODED_RUSTFLAGS RUSTFLAGS SCCACHE_GHA_ENABLED
export SCCACHE_DIR="$dir/sccache" SCCACHE_SERVER_UDS="$dir/sccache.sock" # a private server, never the user's
trap 'command -v sccache >/dev/null && sccache --stop-server >/dev/null 2>&1 || true' EXIT

now() { date +%s.%N; }
record() { printf '%s\t%s\t%s\n' "$variant" "$1" "$2" | tee -a "$dir/results.tsv"; }
timed() { # timed <measure> <command>...
    local measure=$1 start log="$dir/$variant-$1.log"
    shift
    start=$(now)
    "$@" >"$log" 2>&1 || {
        tail -n 40 "$log" >&2; exit 1
    }
    record "$measure" "$(echo "$start $(now)" | awk '{printf "%.1f", $2 - $1}')"
}
build() { timed "$1" cargo build --locked --profile test -p tessera-app --bin tessera; }

# Downloads are the same for every variant and stay out of the times.
cargo fetch --locked
{
    rustc -vV
    cargo -V
    uname -m
    nproc
    git rev-parse HEAD 2>/dev/null || true
} | tee "$dir/environment.txt"

for variant; do
    export RUSTC_WRAPPER=
    unset RUSTFLAGS
    case $variant in
    sccache)
        sccache --version | tee -a "$dir/environment.txt"
        sccache --start-server >/dev/null
        export RUSTC_WRAPPER=sccache
        ;;
    mold)
        mold --version | tee -a "$dir/environment.txt"
        export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
        # x86_64 defaults to rustc's own LLD, which has to be switched off first.
        [ "$(uname -m)" != x86_64 ] || RUSTFLAGS="-C linker-features=-lld $RUSTFLAGS"
        ;;
    esac
    rm -rf "$CARGO_TARGET_DIR"

    build cold_seconds
    # What linked the binary, so that a variant that silently kept the default linker shows.
    linker=$(readelf -p .comment "$CARGO_TARGET_DIR/debug/tessera" | grep -oE '(mold|LLD) [0-9.]+' | head -n 1 || true)
    record linker "${linker:-system default}"
    [ "$variant" != mold ] || [[ $linker == mold* ]] || {
        echo "mold did not link" >&2; exit 1
    }

    # The dependency cache as setup-rust keeps it: target/ without the workspace's own artifacts.
    cargo clean --workspace --locked >/dev/null 2>&1
    timed cache_pack_seconds tar -C "$dir" -I 'zstd -T0' -cf "$dir/$variant.tar.zst" target
    record cache_bytes "$(stat -c %s "$dir/$variant.tar.zst")"
    rm -rf "$CARGO_TARGET_DIR"
    timed cache_unpack_seconds tar -C "$dir" -I zstd -xf "$dir/$variant.tar.zst"
    build deps_warm_seconds
    rm "$dir/$variant.tar.zst"

    if [ "$variant" = sccache ]; then
        record sccache_bytes "$(du -sb "$SCCACHE_DIR" | cut -f1)"
        rm -rf "$CARGO_TARGET_DIR"
        build sccache_only_seconds # no target/ restored, only the compiler cache
        sccache --show-stats >"$dir/sccache-stats.txt"
        sccache --stop-server >/dev/null
    fi
done
rm -rf "$CARGO_TARGET_DIR"
echo "results: $dir/results.tsv"
