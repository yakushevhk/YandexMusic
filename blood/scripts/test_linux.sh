#!/bin/sh
# Run Blood checks and tests as unprivileged nobody in the same isolated setup as build_linux.sh.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
WORK=${BLOOD_WORK:-/var/tmp/opencode-blood-work}
TOOLS=${BLOOD_TOOLCHAIN_DIR:-/var/tmp/opencode-blood-toolchain}
BLOOD=${BLOOD_BIN:-$TOOLS/blood-0.0.26/blood}
WGPU=${BLOOD_WGPU_DIR:-$TOOLS/wgpu-v29.0.1.1}
BUILD_HOME=${BLOOD_BUILD_HOME:-$WORK/home}
LOCK=${BLOOD_BUILD_LOCK:-/var/tmp/opencode-owner-fixes-build.lock}

[ -x "$BLOOD" ] || { echo "missing Blood 0.0.26 binary: $BLOOD" >&2; exit 1; }
if [ -z "${BLOOD_BUILD_LOCK_HELD:-}" ] && command -v flock >/dev/null 2>&1; then
    export BLOOD_BUILD_LOCK_HELD=1
    exec flock "$LOCK" "$0" "$@"
fi
mkdir -p "$WORK/out" "$BUILD_HOME"
AVAIL=$(df -B1 --output=avail "$WORK" | tail -1 | tr -d ' ')
[ "$AVAIL" -ge 2147483648 ] || { echo "free disk below 2 GiB on $WORK" >&2; exit 1; }
CLANG_BIN=${BLOOD_CLANG:-$(command -v clang || command -v clang-19 || printf clang)}
cat > "$WORK/wgpu-clang" <<EOF
#!/bin/sh
exec $CLANG_BIN -DUI_LINUX_HAS_WGPU=1 -I/usr/local/include -L/usr/local/lib "\$@"
EOF
chmod 0755 "$WORK/wgpu-clang"

export ROOT WORK TOOLS BLOOD WGPU BUILD_HOME
export CARGO_BUILD_JOBS=2
export BLOOD_JOBS=2

if [ "$(id -u)" = "0" ]; then
    chown -R 65534:65534 "$BUILD_HOME" "$WORK/wgpu-clang"
    # Tests run as unprivileged nobody: every ancestor of the checkout must be
    # traversable. CI runners keep /home/runner mode 750, which otherwise makes
    # the package loader fail with errno 13 while inspecting parent directories.
    _ancestor="$ROOT"
    while [ "$_ancestor" != "/" ] && [ -n "$_ancestor" ]; do
        chmod o+x "$_ancestor" 2>/dev/null || true
        _ancestor=$(dirname "$_ancestor")
    done
    chmod -R a+rX "$ROOT"
    setpriv --reuid=65534 --regid=65534 --clear-groups env \
        HOME="$BUILD_HOME" XDG_CACHE_HOME="$BUILD_HOME/.cache" XDG_CONFIG_HOME="$BUILD_HOME/.config" \
        PATH="$(dirname "$BLOOD"):/usr/bin:/bin" "$BLOOD" pkg fetch
    unshare -m -n sh -c '
        set -eu
        mount --make-rprivate /
        mount --bind "$WGPU/include" /usr/local/include
        mount --bind "$WGPU/lib" /usr/local/lib
        cd "$ROOT"
        run_blood() {
            setpriv --reuid=65534 --regid=65534 --clear-groups --bounding-set=-all --inh-caps=-all --ambient-caps=-all --no-new-privs env \
                HOME="$BUILD_HOME" XDG_CACHE_HOME="$BUILD_HOME/.cache" XDG_CONFIG_HOME="$BUILD_HOME/.config" \
                BLOOD_CC="$WORK/wgpu-clang" BLOOD_OFFLINE=1 CARGO_BUILD_JOBS=2 BLOOD_JOBS=2 \
                PATH="$(dirname "$BLOOD"):/usr/bin:/bin" \
                "$BLOOD" "$@"
        }
        run_blood check --frozen
        run_blood lint --frozen
        run_blood test --frozen "$@"
    ' sh "$@"
else
    cd "$ROOT"
    BLOOD_CC="$WORK/wgpu-clang" "$BLOOD" check --frozen
    BLOOD_CC="$WORK/wgpu-clang" "$BLOOD" lint --frozen
    BLOOD_CC="$WORK/wgpu-clang" "$BLOOD" test --frozen "$@"
fi
