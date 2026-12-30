#!/bin/sh
# Reproducible macOS ARM64 build entrypoint for the Blood prototype.
#
# STATUS: NOT EXECUTED OR VALIDATED on the Linux evidence host (no macOS SDK,
# Mach-O linker, AudioToolbox headers or arm64 runtime available there). This
# script intentionally refuses to run on non-Darwin hosts and has no fallback
# that could pretend to produce a macOS binary on Linux.
#
# Prerequisites on an Apple-silicon Mac:
#   - Xcode command line tools (SDK + AudioToolbox/CoreFoundation frameworks)
#   - pinned Blood 0.0.26 macOS-arm64 toolchain in BLOOD_TOOLCHAIN_DIR
#   - pinned wgpu-native v29.0.1.1 macOS arm64 libwgpu_native.dylib in BLOOD_WGPU_DIR
#   - package sources fetched with BLOOD_OFFLINE=1 after a trusted fetch
set -eu

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
    echo "build_macos_arm64.sh must run on Apple-silicon macOS (Darwin/arm64); current host: $(uname -s)/$(uname -m)" >&2
    echo "Linux evidence only validates src/audio_linux.c; macOS ARM64 remains BLOCKED until run on a Mac." >&2
    exit 2
fi

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
TOOLS=${BLOOD_TOOLCHAIN_DIR:-$HOME/.local/share/blood/toolchains}
BLOOD=${BLOOD_BIN:-$TOOLS/blood-0.0.26-macos-arm64/blood}
WGPU=${BLOOD_WGPU_DIR:-$TOOLS/wgpu-v29.0.1.1-macos-arm64}
OUT=${1:-$ROOT/../out-macos/yandexmusic-blood-macos-arm64}

[ -x "$BLOOD" ] || { echo "missing pinned Blood macOS-arm64 binary: $BLOOD" >&2; exit 1; }
[ -f "$WGPU/lib/libwgpu_native.dylib" ] || { echo "missing pinned wgpu-native macOS library: $WGPU/lib/libwgpu_native.dylib" >&2; exit 1; }
command -v clang >/dev/null 2>&1 || { echo "missing Xcode command line clang" >&2; exit 1; }

# Native AudioToolbox/CoreFoundation linkage is selected by package.blood's macos:
# Link block; only the platform audio bridge differs from Linux.
mkdir -p "$(dirname "$OUT")"
cd "$ROOT"
# Package dependencies (ui host) need a verified one-time fetch; re-running is a cheap no-op.
BLOOD_CC="${BLOOD_CC:-clang}" "$BLOOD" pkg fetch
BLOOD_OFFLINE=1 CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2} BLOOD_JOBS=${BLOOD_JOBS:-2} \
    BLOOD_CC="${BLOOD_CC:-clang}" \
    "$BLOOD" check --frozen --all-errors
BLOOD_OFFLINE=1 CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2} BLOOD_JOBS=${BLOOD_JOBS:-2} \
    BLOOD_CC="${BLOOD_CC:-clang}" \
    "$BLOOD" test --frozen
BLOOD_OFFLINE=1 CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2} BLOOD_JOBS=${BLOOD_JOBS:-2} \
    BLOOD_CC="${BLOOD_CC:-clang}" \
    "$BLOOD" build --frozen --release bloodmusic.main -o "$OUT"
file "$OUT"
shasum -a 256 "$OUT"
echo "Built $OUT; validate AudioQueue playback/pause silence and capture native macOS screenshots before claiming parity."
