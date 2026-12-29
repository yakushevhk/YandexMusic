#!/bin/sh
# Download and verify pinned upstream Blood 0.0.26 + wgpu-native v29.0.1.1
# into a private local directory. Does not run curl|sh, does not install globally,
# does not write to /usr/local, and does not require root.
set -eu

DIR=${1:-${BLOOD_TOOLCHAIN_DIR:-/var/tmp/opencode-blood-toolchain}}
BLOOD_VER=0.0.26
BLOOD_ARCHIVE="blood-${BLOOD_VER}-linux-x86_64.tar.gz"
BLOOD_SHA="48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6"
BLOOD_SUMS_SHA="52d9e93dadad7a858957e3ec37fc831cbd6251f8b777c04eb5026dcd41285f61"
WGPU_VER=29.0.1.1
WGPU_ARCHIVE="wgpu-linux-x86_64-release.zip"
WGPU_SHA="95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a"

die() { printf 'setup_toolchain: %s\n' "$*" >&2; exit 1; }
check_sha() {
    file=$1
    want=$2
    got=$(sha256sum "$file" | awk '{print $1}')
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
if [ ! -x "$DIR/blood-${BLOOD_VER}/blood" ]; then
    mkdir -p "$DIR/blood-${BLOOD_VER}"
    tar -xzf "$BLOOD_ARCHIVE" -C "$DIR/blood-${BLOOD_VER}"
fi
[ -x "$DIR/blood-${BLOOD_VER}/blood" ] || die "missing extracted Blood compiler"
[ -s "$DIR/blood-${BLOOD_VER}/std-store/sysroot.k2" ] || die "missing Blood std-store"
"$DIR/blood-${BLOOD_VER}/blood" --version

if [ ! -f "$WGPU_ARCHIVE" ]; then
    curl -fsSL --retry 3 -o "$WGPU_ARCHIVE" \
        "https://github.com/gfx-rs/wgpu-native/releases/download/v${WGPU_VER}/${WGPU_ARCHIVE}"
fi
check_sha "$WGPU_ARCHIVE" "$WGPU_SHA"
if [ ! -f "$DIR/wgpu-v${WGPU_VER}/include/webgpu/webgpu.h" ]; then
    mkdir -p "$DIR/wgpu-v${WGPU_VER}"
    unzip -q -o "$WGPU_ARCHIVE" -d "$DIR/wgpu-v${WGPU_VER}"
fi
[ -f "$DIR/wgpu-v${WGPU_VER}/include/webgpu/webgpu.h" ] || die "missing wgpu-native headers"
[ -f "$DIR/wgpu-v${WGPU_VER}/lib/libwgpu_native.so" ] || die "missing libwgpu_native.so"

cat > "$DIR/wgpu-clang" <<'EOF'
#!/bin/sh
# Blood's ui package confines fetched packages to the package root plus system header
# roots (/usr/include, /usr/local/include). build_linux.sh mounts the verified local
# wgpu-native prefix at /usr/local/{include,lib} in a private mount namespace.
exec clang -DUI_LINUX_HAS_WGPU=1 -I/usr/local/include -L/usr/local/lib "$@"
EOF
chmod 0755 "$DIR/wgpu-clang"
printf 'toolchain ready: %s/blood-%s/blood and %s/wgpu-v%s\n' "$DIR" "$BLOOD_VER" "$DIR" "$WGPU_VER"
