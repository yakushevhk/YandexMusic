#!/bin/sh
# Build and ad-hoc sign the native macOS app.
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.blood/bin:$PATH"
app=build/YandexMusic.app
args=""
case "${1:-}" in
    clean)
        store=$(mktemp -d)
        trap 'rm -rf "$store"' EXIT
        export BLOOD_OBJ_CACHE=0
        args="--db $store"
        ;;
    "") ;;
    *) echo "usage: build.sh [clean]" >&2; exit 2 ;;
esac
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp Info.plist "$app/Contents/"
cp -R fonts "$app/Contents/Resources/" 2>/dev/null || true
# shellcheck disable=SC2086
blood $args build bloodmusic.main --opt 1 --lto thin -o "$app/Contents/MacOS/yandexmusic-blood"
codesign --force --sign - "$app"
echo "built $app"
