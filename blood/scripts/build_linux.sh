#!/bin/sh
# Reproducible release build for the Blood Linux prototype.
# - stages/reads only verified toolchain assets (see setup_toolchain.sh)
# - uses the shared heavy-build flock
# - requires >= 2 GiB free and CARGO_BUILD_JOBS=2 / BLOOD_JOBS=2
# - runs the build as unprivileged nobody inside a private mount+network namespace
#   so verified wgpu-native is visible at /usr/local without any global install.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
WORK=${BLOOD_WORK:-/var/tmp/opencode-blood-work}
TOOLS=${BLOOD_TOOLCHAIN_DIR:-/var/tmp/opencode-blood-toolchain}
BLOOD=${BLOOD_BIN:-$TOOLS/blood-0.0.26/blood}
WGPU=${BLOOD_WGPU_DIR:-$TOOLS/wgpu-v29.0.1.1}
OUT=${1:-$WORK/out/yandexmusic-blood}
BUILD_HOME=${BLOOD_BUILD_HOME:-$WORK/home}
LOCK=${BLOOD_BUILD_LOCK:-/var/tmp/opencode-owner-fixes-build.lock}

[ -x "$BLOOD" ] || { echo "missing Blood 0.0.26 binary: $BLOOD (run scripts/setup_toolchain.sh)" >&2; exit 1; }
[ -f "$WGPU/include/webgpu/webgpu.h" ] || { echo "missing wgpu-native prefix: $WGPU" >&2; exit 1; }
[ -f "$WGPU/lib/libwgpu_native.so" ] || { echo "missing libwgpu_native.so in $WGPU" >&2; exit 1; }
[ -f "$ROOT/package.lock" ] || { echo "missing pinned package.lock" >&2; exit 1; }

if [ -z "${BLOOD_BUILD_LOCK_HELD:-}" ] && command -v flock >/dev/null 2>&1; then
    export BLOOD_BUILD_LOCK_HELD=1
    exec flock "$LOCK" "$0" "$@"
fi

mkdir -p "$WORK/out" "$BUILD_HOME" "$(dirname "$OUT")"
AVAIL=$(df -B1 --output=avail "$WORK" | tail -1 | tr -d ' ')
[ "$AVAIL" -ge 2147483648 ] || { echo "free disk below 2 GiB on $WORK: $AVAIL bytes" >&2; exit 1; }

# Create the wrapper used for the confined ui package compilation.
CLANG_BIN=${BLOOD_CLANG:-$(command -v clang || command -v clang-19 || printf clang)}
cat > "$WORK/wgpu-clang" <<EOF
#!/bin/sh
exec $CLANG_BIN -DUI_LINUX_HAS_WGPU=1 -I/usr/local/include -L/usr/local/lib "\$@"
EOF
chmod 0755 "$WORK/wgpu-clang"

export ROOT WORK TOOLS BLOOD WGPU OUT BUILD_HOME
export CARGO_BUILD_JOBS=2
export BLOOD_JOBS=2

if [ "$(id -u)" = "0" ]; then
    chown -R 65534:65534 "$BUILD_HOME" "$(dirname "$OUT")" "$WORK/wgpu-clang"
    # Fetch locked package sources as the unprivileged build user before compiling offline.
    setpriv --reuid=65534 --regid=65534 --clear-groups env \
        HOME="$BUILD_HOME" \
        XDG_CACHE_HOME="$BUILD_HOME/.cache" \
        XDG_CONFIG_HOME="$BUILD_HOME/.config" \
        PATH="$(dirname "$BLOOD"):/usr/bin:/bin" \
        "$BLOOD" pkg fetch
    unshare -m -n sh -c '
        set -eu
        mount --make-rprivate /
        mount --bind "$WGPU/include" /usr/local/include
        mount --bind "$WGPU/lib" /usr/local/lib
        cd "$ROOT"
        exec setpriv --reuid=65534 --regid=65534 --clear-groups --bounding-set=-all --inh-caps=-all --ambient-caps=-all --no-new-privs env \
            HOME="$BUILD_HOME" \
            XDG_CACHE_HOME="$BUILD_HOME/.cache" \
            XDG_CONFIG_HOME="$BUILD_HOME/.config" \
            BLOOD_CC="$WORK/wgpu-clang" \
            BLOOD_OFFLINE=1 \
            CARGO_BUILD_JOBS=2 \
            BLOOD_JOBS=2 \
            PATH="$(dirname "$BLOOD"):/usr/bin:/bin" \
            "$BLOOD" build --frozen --release --opt=z bloodmusic.main -o "$OUT"
    '
else
    # Non-root: requires wgpu-native already visible under /usr/local.
    [ -f /usr/local/include/webgpu/webgpu.h ] && [ -f /usr/local/lib/libwgpu_native.so ] || {
        echo "non-root build requires wgpu-native v29 in /usr/local/include and /usr/local/lib, or run as root for the private mount namespace wrapper" >&2; exit 1;
    }
    cd "$ROOT"
    BLOOD_CC="$WORK/wgpu-clang" "$BLOOD" pkg fetch
    BLOOD_CC="$WORK/wgpu-clang" "$BLOOD" build --frozen --release --opt=z bloodmusic.main -o "$OUT"
fi
ls -l "$OUT"
