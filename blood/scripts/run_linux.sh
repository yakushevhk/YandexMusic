#!/bin/sh
# Run the built Blood prototype with the verified local wgpu-native library and synthetic fixtures.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
WORK=${BLOOD_WORK:-/var/tmp/opencode-blood-work}
TOOLS=${BLOOD_TOOLCHAIN_DIR:-/var/tmp/opencode-blood-toolchain}
BIN=${BLOOD_BIN:-$WORK/out/yandexmusic-blood}
WGPU_LIB=${BLOOD_WGPU_LIB:-$TOOLS/wgpu-v29.0.1.1/lib}
export LD_LIBRARY_PATH="$WGPU_LIB${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export BLOOD_MUSIC_FIXTURE_DIR=${BLOOD_MUSIC_FIXTURE_DIR:-$ROOT/fixtures}
exec "$BIN" "$@"
