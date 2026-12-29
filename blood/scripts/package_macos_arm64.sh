#!/bin/sh
# Stage a local macOS ARM64 archive layout for the Blood prototype.
#
# STATUS: NOT EXECUTED OR VALIDATED on the Linux evidence host. Requires a
# previously built Mach-O arm64 binary from scripts/build_macos_arm64.sh and the
# pinned macOS-arm64 libwgpu_native.dylib. No Linux hash/size/audio claim applies.
set -eu

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
    echo "package_macos_arm64.sh must run on Apple-silicon macOS; current host: $(uname -s)/$(uname -m)" >&2
    exit 2
fi

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
TOOLS=${BLOOD_TOOLCHAIN_DIR:-$HOME/.local/share/blood/toolchains}
BIN=${BLOOD_BIN:-$ROOT/../out-macos/yandexmusic-blood-macos-arm64}
WGPU_LIB=${BLOOD_WGPU_LIB:-$TOOLS/wgpu-v29.0.1.1-macos-arm64/lib/libwgpu_native.dylib}
STAGE=${BLOOD_STAGE:-$ROOT/../out-macos/yandexmusic-blood-macos-arm64-package}
ARCHIVE=${1:-$ROOT/../out-macos/yandexmusic-blood-0.2.0-macos-arm64.tar.gz}
VER=0.2.0

[ -x "$BIN" ] || { echo "missing built macOS binary: $BIN (run scripts/build_macos_arm64.sh)" >&2; exit 1; }
[ -f "$WGPU_LIB" ] || { echo "missing wgpu-native macOS dylib: $WGPU_LIB" >&2; exit 1; }

rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/lib" "$STAGE/fixtures" "$STAGE/fonts" "$STAGE/LICENSES" "$STAGE/docs"
cp "$BIN" "$STAGE/bin/yandexmusic-blood-macos-arm64"
cp "$WGPU_LIB" "$STAGE/lib/libwgpu_native.dylib"
cp "$ROOT"/fixtures/library.json "$ROOT"/fixtures/*.wav "$STAGE/fixtures/"
cp "$ROOT"/fonts/*.ttf "$ROOT/fonts/fonts.conf" "$ROOT/fonts/Inter-LICENSE.txt" "$STAGE/fonts/"
cp "$ROOT/README.md" "$STAGE/README.md"
cp -R "$ROOT/docs/." "$STAGE/docs/"
cp -R "$ROOT/LICENSES/." "$STAGE/LICENSES/"
cp "$ROOT/THIRD_PARTY_NOTICES.md" "$STAGE/THIRD_PARTY_NOTICES.md"
cp "$ROOT/LICENSE" "$STAGE/LICENSE"
cat > "$STAGE/run.sh" <<'RUN'
#!/bin/sh
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
export DYLD_LIBRARY_PATH="$HERE/lib${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}"
export BLOOD_MUSIC_FIXTURE_DIR="$HERE/fixtures"
export FONTCONFIG_FILE="$HERE/fonts/fonts.conf"
cd "$HERE/fonts"
exec "$HERE/bin/yandexmusic-blood-macos-arm64" "$@"
RUN
chmod 0755 "$STAGE/run.sh" "$STAGE/bin/yandexmusic-blood-macos-arm64"
cat > "$STAGE/VERSION.txt" <<VEROUT
yandexmusic_blood $VER (macOS ARM64 source-stage; NOT validated on Linux evidence host)
toolchain: Blood 0.0.26 pinned upstream
wgpu-native: v29.0.1.1 macOS arm64 (owner-supplied verified library required)
scope: local synthetic fixture prototype only; no Yandex service integration
VEROUT
( cd "$STAGE" && find . -type f ! -name SHA256SUMS | sort | xargs shasum -a 256 > SHA256SUMS )
mkdir -p "$(dirname "$ARCHIVE")"
tar -C "$(dirname "$STAGE")" -czf "$ARCHIVE" "$(basename "$STAGE")"
ls -l "$ARCHIVE"
echo "macOS package staged; code-sign/notarize and validate on Apple hardware before distribution."
