#!/bin/sh
# Stage and archive the built Linux prototype separately from the bare ELF binary.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
WORK=${BLOOD_WORK:-/var/tmp/opencode-blood-work}
TOOLS=${BLOOD_TOOLCHAIN_DIR:-/tmp/opencode/toolchains}
BIN=${BLOOD_BIN:-$WORK/out-followup/yandexmusic-blood}
WGPU_LIB=${BLOOD_WGPU_LIB:-$TOOLS/wgpu-v29.0.1.1/lib/libwgpu_native.so}
STAGE=${BLOOD_STAGE:-$WORK/package-opt/yandexmusic-blood}
ARCHIVE=${1:-$WORK/package-opt/yandexmusic-blood-0.3.0-linux-x86_64.tar.gz}
VER=0.3.0

[ -x "$BIN" ] || { echo "missing built binary: $BIN" >&2; exit 1; }
[ -f "$WGPU_LIB" ] || { echo "missing wgpu library: $WGPU_LIB" >&2; exit 1; }
rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/lib" "$STAGE/fixtures" "$STAGE/fonts" "$STAGE/LICENSES" "$STAGE/docs"
cp "$BIN" "$STAGE/bin/yandexmusic-blood"
cp "$WGPU_LIB" "$STAGE/lib/libwgpu_native.so"
# Only runtime fixtures referenced by library.json (silence-check.wav is a test-only fixture).
cp "$ROOT"/fixtures/library.json "$STAGE/fixtures/"
for wav in "$ROOT"/fixtures/*.wav; do
    [ "$(basename "$wav")" = "silence-check.wav" ] && continue
    cp "$wav" "$STAGE/fixtures/"
done
[ -f "$ROOT/fixtures/queue.json" ] && cp "$ROOT/fixtures/queue.json" "$STAGE/fixtures/"
# Subset Inter faces (hinted; Latin/Cyrillic/punctuation/symbols) + config; license lives in LICENSES/.
cp "$ROOT"/fonts/*.ttf "$ROOT/fonts/fonts.conf" "$STAGE/fonts/"
cp "$ROOT/README.md" "$STAGE/README.md"
if [ -d "$ROOT/docs" ]; then cp -R "$ROOT/docs/." "$STAGE/docs/"; rm -rf "$STAGE/docs/evidence"; fi
if [ -d "$ROOT/LICENSES" ]; then cp -R "$ROOT/LICENSES/." "$STAGE/LICENSES/"; fi
[ -f "$ROOT/THIRD_PARTY_NOTICES.md" ] && cp "$ROOT/THIRD_PARTY_NOTICES.md" "$STAGE/THIRD_PARTY_NOTICES.md"
[ -f "$ROOT/LICENSE" ] && cp "$ROOT/LICENSE" "$STAGE/LICENSE"
cat > "$STAGE/run.sh" <<'RUN'
#!/bin/sh
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
export LD_LIBRARY_PATH="$HERE/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export BLOOD_MUSIC_FIXTURE_DIR="$HERE/fixtures"
export FONTCONFIG_FILE="$HERE/fonts/fonts.conf"
cd "$HERE/fonts"
exec "$HERE/bin/yandexmusic-blood" "$@"
RUN
chmod 0755 "$STAGE/run.sh" "$STAGE/bin/yandexmusic-blood"
cat > "$STAGE/VERSION.txt" <<VEROUT
yandexmusic_blood $VER
toolchain: Blood 0.0.26 (upstream tag v0.0.26, commit 5e39bf1df33b6f948a10ad29dc8060682bf0233d)
wgpu-native: v29.0.1.1 (pinned source rebuild + MemoryUsage hint patch, stripped)
scope: local synthetic fixture prototype only; no Yandex service integration
VEROUT
BIN_SHA=$(sha256sum "$BIN" | awk '{print $1}')
WGPU_SHA=$(sha256sum "$WGPU_LIB" | awk '{print $1}')
BIN_BYTES=$(wc -c < "$BIN" | tr -d ' ')
WGPU_BYTES=$(wc -c < "$WGPU_LIB" | tr -d ' ')
cat > "$STAGE/SBOM.json" <<SBOMOUT
{
  "schema": "spdx-lite-evidence-v1",
  "package": "yandexmusic-blood",
  "version": "$VER",
  "scope": "local synthetic fixture prototype; no network client, credentials, protected media, lyrics or artwork",
  "components": [
    {"name":"yandexmusic-blood","version":"$VER","bytes":$BIN_BYTES,"sha256":"$BIN_SHA"},
    {"name":"wgpu-native","version":"29.0.1.1+memory-usage-hint","bytes":$WGPU_BYTES,"sha256":"$WGPU_SHA","license":"MIT OR Apache-2.0"},
    {"name":"Blood toolchain","version":"0.0.26","license":"MIT","note":"build-time-only pinned upstream toolchain"},
    {"name":"Inter","version":"subset hinted Latin/Cyrillic","license":"SIL OFL-1.1"}
  ],
  "license_files": ["LICENSE", "THIRD_PARTY_NOTICES.md", "LICENSES/"]
}
SBOMOUT
( cd "$STAGE" && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum > SHA256SUMS )
mkdir -p "$(dirname "$ARCHIVE")"
tar -C "$(dirname "$STAGE")" -czf "$ARCHIVE" yandexmusic-blood
BIN_BYTES=$(wc -c < "$BIN" | tr -d ' ')
STAGE_BYTES=$(du -sb "$STAGE" | awk '{print $1}')
ARCHIVE_BYTES=$(wc -c < "$ARCHIVE" | tr -d ' ')
printf 'binary_bytes=%s\nstage_extracted_bytes=%s\narchive_bytes=%s\nstage=%s\narchive=%s\n' \
    "$BIN_BYTES" "$STAGE_BYTES" "$ARCHIVE_BYTES" "$STAGE" "$ARCHIVE"
