#!/bin/sh
# Build the pinned wgpu-native v29.0.1.1 Linux x86_64 shared library with the
# upstream-documented MemoryHints::MemoryUsage change (README "Linux: use less GPU memory"),
# then strip symbols. Output defaults to $BLOOD_WORK/wgpu-native-hint/lib/libwgpu_native.so.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
WORK=${BLOOD_WORK:-/var/tmp/opencode-blood-work}
SRC=${BLOOD_WGPU_SRC:-/tmp/opencode/wgpu-native-src}
OUT=${1:-$WORK/wgpu-native-hint}
TOOLS=${BLOOD_TOOLCHAIN_DIR:-/tmp/opencode/toolchains}
LOCK=${BLOOD_BUILD_LOCK:-/var/tmp/opencode-owner-fixes-build.lock}
TAG=v29.0.1.1
PATCH="$ROOT/scripts/wgpu-native-memory-usage.patch"

if [ ! -d "$SRC/.git" ]; then
    rm -rf "$SRC"
    git clone --depth 1 --branch "$TAG" https://github.com/gfx-rs/wgpu-native.git "$SRC"
fi
if ! grep -q 'MemoryHints::MemoryUsage' "$SRC/src/conv.rs"; then
    git -C "$SRC" apply "$PATCH"
fi
if [ ! -f "$SRC/ffi/webgpu-headers/webgpu.h" ]; then
    HDR="$TOOLS/wgpu-v29.0.1.1/include/webgpu/webgpu.h"
    [ -f "$HDR" ] || { echo "missing $HDR (or wgpu-native ffi submodule)" >&2; exit 1; }
    mkdir -p "$SRC/ffi/webgpu-headers"
    cp "$HDR" "$SRC/ffi/webgpu-headers/webgpu.h"
    [ -f "$TOOLS/wgpu-v29.0.1.1/include/webgpu/wgpu.h" ] && cp "$TOOLS/wgpu-v29.0.1.1/include/webgpu/wgpu.h" "$SRC/ffi/webgpu-headers/wgpu.h" || true
fi
if [ -z "${BLOOD_BUILD_LOCK_HELD:-}" ] && command -v flock >/dev/null 2>&1; then
    export BLOOD_BUILD_LOCK_HELD=1
    exec flock "$LOCK" "$0" "$@"
fi
mkdir -p "$OUT/lib"
( cd "$SRC" && CARGO_BUILD_JOBS=2 cargo build --release --locked )
strip --strip-unneeded "$SRC/target/release/libwgpu_native.so" -o "$OUT/lib/libwgpu_native.so"
chmod 0755 "$OUT/lib/libwgpu_native.so"
wc -c "$OUT/lib/libwgpu_native.so"
sha256sum "$OUT/lib/libwgpu_native.so"
