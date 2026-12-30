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
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/Fonts" "$app/Contents/Resources/Icons" "$app/Contents/Resources/Vibe/frames"
cp Info.plist "$app/Contents/"
cp fonts/*.ttf "$app/Contents/Resources/Fonts/"
cp assets/icons/icons.png "$app/Contents/Resources/Icons/"
cp assets/vibe/vibe_animation_fallback_*.mp4 assets/vibe/vibe_animation_fallback_*.jpeg "$app/Contents/Resources/Vibe/"
cp assets/vibe/frames/*.png "$app/Contents/Resources/Vibe/frames/"
# shellcheck disable=SC2086
blood $args build bloodmusic.main --opt 1 --lto thin -o "$app/Contents/MacOS/yandexmusic-blood"
codesign --force --sign - "$app"
echo "built $app"
