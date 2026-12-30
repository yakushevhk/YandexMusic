#!/bin/sh
# Download and verify pinned upstream Blood 0.0.26 macOS-arm64 + wgpu-native
# v29.0.1.1 macOS-aarch64 into a private local directory. Does not run curl|sh,
# does not install globally, does not write to /usr/local, does not require root.
#
# Hashes verified against the upstream GitHub releases on 2026-12-30:
#   blood 0.0.26 SHA256SUMS.txt sha256: 52d9e93dadad7a858957e3ec37fc831cbd6251f8b777c04eb5026dcd41285f61
#   (the sums file itself carries the same hash as the linux pin in setup_toolchain.sh,
#    and its blood-0.0.26-macos-arm64.tar.gz line is pinned below)
set -eu

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
    echo "setup_toolchain_macos.sh must run on Apple-silicon macOS (Darwin/arm64); current host: $(uname -s)/$(uname -m)" >&2
    exit 2
fi

DIR=${1:-${BLOOD_TOOLCHAIN_DIR:-$HOME/.local/share/blood/toolchains}}
BLOOD_VER=0.0.26
BLOOD_ARCHIVE="blood-${BLOOD_VER}-macos-arm64.tar.gz"
BLOOD_SHA="d057a989731a975d68da322a5cee546b72dff5a0553ae9a7df0bf3cdbe2bf028"
BLOOD_SUMS_SHA="52d9e93dadad7a858957e3ec37fc831cbd6251f8b777c04eb5026dcd41285f61"
WGPU_VER=29.0.1.1
WGPU_ARCHIVE="wgpu-macos-aarch64-release.zip"
WGPU_SHA="a5797a37b1adf720bcd5dcffb291edbbd5b7b14be0a3874c28e6393a655a7a3e"

die() { printf 'setup_toolchain_macos: %s\n' "$*" >&2; exit 1; }
check_sha() {
    file=$1
    want=$2
    got=$(shasum -a 256 "$file" | awk '{print $1}')
    [ "$got" = "$want" ] || die "sha256 mismatch for $file: got $got want $want"
}

mkdir -p "$DIR/downloads"
cd "$DIR/downloads"

if [ ! -f "$BLOOD_ARCHIVE" ]; then
    curl -fsSL --retry 3 -o "$BLOOD_ARCHIVE" \
        "https://github.com/anomalyco/blood/releases/download/v${BLOOD_VER}/${BLOOD_ARCHIVE}"
fi
if [ ! -f "blood-${BLOOD_VER}-SHA256SUMS.txt" ]; then
    curl -fsSL --retry 3 -o "blood-${BLOOD_VER}-SHA256SUMS.txt" \
        "https://github.com/anomalyco/blood/releases/download/v${BLOOD_VER}/SHA256SUMS.txt"
fi
check_sha "blood-${BLOOD_VER}-SHA256SUMS.txt" "$BLOOD_SUMS_SHA"
check_sha "$BLOOD_ARCHIVE" "$BLOOD_SHA"
grep "  ${BLOOD_ARCHIVE}\$" "blood-${BLOOD_VER}-SHA256SUMS.txt" > /dev/null || die "release checksum file lacks $BLOOD_ARCHIVE"

if tar -tzf "$BLOOD_ARCHIVE" | grep -Eq '(^/|(^|/)\.\.(/|$))'; then
    die "refusing unsafe archive member in $BLOOD_ARCHIVE"
fi
if [ ! -x "$DIR/blood-${BLOOD_VER}-macos-arm64/blood" ]; then
    mkdir -p "$DIR/blood-${BLOOD_VER}-macos-arm64"
    tar -xzf "$BLOOD_ARCHIVE" -C "$DIR/blood-${BLOOD_VER}-macos-arm64"
fi
[ -x "$DIR/blood-${BLOOD_VER}-macos-arm64/blood" ] || die "missing extracted Blood compiler"
[ -s "$DIR/blood-${BLOOD_VER}-macos-arm64/std-store/sysroot.k2" ] || die "missing Blood std-store"
"$DIR/blood-${BLOOD_VER}-macos-arm64/blood" --version

if [ ! -f "$WGPU_ARCHIVE" ]; then
    curl -fsSL --retry 3 -o "$WGPU_ARCHIVE" \
        "https://github.com/gfx-rs/wgpu-native/releases/download/v${WGPU_VER}/${WGPU_ARCHIVE}"
fi
check_sha "$WGPU_ARCHIVE" "$WGPU_SHA"
if [ ! -f "$DIR/wgpu-v${WGPU_VER}-macos-arm64/include/webgpu/webgpu.h" ]; then
    mkdir -p "$DIR/wgpu-v${WGPU_VER}-macos-arm64"
    unzip -q -o "$WGPU_ARCHIVE" -d "$DIR/wgpu-v${WGPU_VER}-macos-arm64"
fi
[ -f "$DIR/wgpu-v${WGPU_VER}-macos-arm64/include/webgpu/webgpu.h" ] || die "missing wgpu-native headers"
[ -f "$DIR/wgpu-v${WGPU_VER}-macos-arm64/lib/libwgpu_native.dylib" ] || die "missing libwgpu_native.dylib"

printf 'toolchain ready: %s/blood-%s-macos-arm64/blood and %s/wgpu-v%s-macos-arm64\n' "$DIR" "$BLOOD_VER" "$DIR" "$WGPU_VER"
