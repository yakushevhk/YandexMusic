#!/usr/bin/env bash
# Сборка универсального .app-пакета YandexFast для macOS (arm64 + x86_64)
set -euo pipefail

cd "$(dirname "$0")/.."

ZIP_PATH="${1:-dist/yandexfast-macos-universal.zip}"
DMG_PATH="${2:-dist/yandexfast-macos-universal.dmg}"
APP_DIR="dist/YandexFast.app"
ZIP_ROOT="dist/ziproot"
DMG_ROOT="dist/dmgroot"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"

rm -rf dist
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$ZIP_ROOT" "$DMG_ROOT"

PREBUILT_AARCH64="${3:-}"
PREBUILT_X86_64="${4:-}"

if [[ -n "$PREBUILT_AARCH64" && -n "$PREBUILT_X86_64" ]]; then
    cp "$PREBUILT_AARCH64" dist/yandexfast-aarch64
    cp "$PREBUILT_X86_64" dist/yandexfast-x86_64
else
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
        rustup target add "$target"
        cargo build --release --locked --bin yandexfast --target "$target"
        if [[ "$target" == "aarch64-apple-darwin" ]]; then
            cp "target/$target/release/yandexfast" dist/yandexfast-aarch64
        else
            cp "target/$target/release/yandexfast" dist/yandexfast-x86_64
        fi
    done
fi

lipo -create \
    dist/yandexfast-aarch64 \
    dist/yandexfast-x86_64 \
    -output "$APP_DIR/Contents/MacOS/yandexfast"
chmod 755 "$APP_DIR/Contents/MacOS/yandexfast"
ARCH_INFO="$(lipo -info "$APP_DIR/Contents/MacOS/yandexfast")"
echo "$ARCH_INFO"
if [[ "$ARCH_INFO" != *arm64* || "$ARCH_INFO" != *x86_64* ]]; then
    echo "Universal binary must contain both arm64 and x86_64" >&2
    exit 1
fi

# После локальной universal-сборки target/ больше не нужен. В CI финальный
# package-job получает готовые per-arch binaries и поэтому не компилирует
# несколько гигабайт dependencies перед созданием DMG.
rm -rf target/aarch64-apple-darwin target/x86_64-apple-darwin

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>yandexfast</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>com.yandexfast.desktop</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>YandexFast</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleURLTypes</key>
    <array>
        <dict>
            <key>CFBundleURLName</key>
            <string>YandexFast Link</string>
            <key>CFBundleURLSchemes</key>
            <array>
                <string>yandexfast</string>
            </array>
        </dict>
    </array>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST

cp README.md LICENSE THIRD_PARTY_LICENSES.html "$APP_DIR/Contents/Resources/"
cp assets/fonts/Inter-LICENSE.txt "$APP_DIR/Contents/Resources/Inter-LICENSE.txt"
plutil -lint "$APP_DIR/Contents/Info.plist"

if command -v qlmanage >/dev/null 2>&1 && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    ICON_BUILD="dist/iconbuild"
    ICONSET="$ICON_BUILD/YandexFast.iconset"
    mkdir -p "$ICONSET"
    qlmanage -t -s 1024 -o "$ICON_BUILD" packaging/linux/yandexfast.svg >/dev/null 2>&1 || true
    if [[ -f "$ICON_BUILD/yandexfast.svg.png" ]]; then
        sips -z 1024 1024 "$ICON_BUILD/yandexfast.svg.png" --out "$ICON_BUILD/icon_1024.png" >/dev/null 2>&1 || true
    fi
    if [[ -f "$ICON_BUILD/icon_1024.png" ]]; then
        for spec in \
            "16 16 icon_16x16.png" \
            "32 32 icon_16x16@2x.png" \
            "32 32 icon_32x32.png" \
            "64 64 icon_32x32@2x.png" \
            "128 128 icon_128x128.png" \
            "256 256 icon_128x128@2x.png" \
            "256 256 icon_256x256.png" \
            "512 512 icon_256x256@2x.png" \
            "512 512 icon_512x512.png" \
            "1024 1024 icon_512x512@2x.png"; do
            set -- $spec
            sips -z "$1" "$2" "$ICON_BUILD/icon_1024.png" --out "$ICONSET/$3" >/dev/null 2>&1 || true
        done
        iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/AppIcon.icns" 2>/dev/null || true
    fi
fi

# Ad-hoc signing is intentionally unsigned by an Apple Developer identity, but a
# signing failure is still a packaging failure: never silently publish an
# unsigned or malformed bundle.
codesign --force --deep --sign - "$APP_DIR"
codesign --verify --deep --strict --verbose=2 "$APP_DIR"
SIGNING_INFO="$(codesign -dv --verbose=2 "$APP_DIR" 2>&1)"
echo "$SIGNING_INFO"
if ! grep -q 'Signature=adhoc' <<<"$SIGNING_INFO"; then
    echo "Expected an ad-hoc signed bundle; notarization is intentionally not claimed" >&2
    exit 1
fi

cat > "$ZIP_ROOT/INSTALL.txt" <<'INSTALL'
YandexFast для macOS (неофициальный клиент на Rust + GPUI)

1. Перенесите YandexFast.app в папку /Applications или любую удобную директорию.
2. Сборка подписана ad-hoc (без нотаризации Apple). При первом запуске нажмите
   правой кнопкой мыши -> «Открыть». Если macOS блокирует запуск, выполните:
   xattr -dr com.apple.quarantine /Applications/YandexFast.app
3. Войдите через ya.ru/device или вставьте OAuth-токен Яндекс Музыки.

Универсальный бинарник: Apple Silicon (arm64) + Intel (x86_64). Минимум macOS 11.0.
INSTALL

cp -R "$APP_DIR" "$ZIP_ROOT/"
mkdir -p "$(dirname "$ZIP_PATH")"
OUTPUT_PATH="$ZIP_PATH"
if [[ "$OUTPUT_PATH" != /* ]]; then
    OUTPUT_PATH="$(pwd)/$OUTPUT_PATH"
fi
rm -f "$OUTPUT_PATH"
(
    cd "$ZIP_ROOT"
    zip -q -r -y "$OUTPUT_PATH" YandexFast.app INSTALL.txt
)
unzip -t "$OUTPUT_PATH" >/dev/null

cp -R "$APP_DIR" "$DMG_ROOT/"
ln -s /Applications "$DMG_ROOT/Applications"

DMG_OUTPUT_PATH="$DMG_PATH"
if [[ "$DMG_OUTPUT_PATH" != /* ]]; then
    DMG_OUTPUT_PATH="$(pwd)/$DMG_OUTPUT_PATH"
fi
rm -f "$DMG_OUTPUT_PATH"
# hdiutil иногда ошибочно падает с ENOSPC, если сам оценивает размер образа,
# даже когда на runner'е свободны десятки гигабайт. Считаем staging payload
# через du (symlink /Applications не разворачивается) и задаём явный запас.
# Незанятые сектора всё равно удаляются UDZO-сжатием, поэтому финальный DMG
# не становится большим из-за этого headroom.
PAYLOAD_KIB="$(du -sk "$DMG_ROOT" | awk '{print $1}')"
DMG_SIZE_MB=$(( PAYLOAD_KIB * 4 / 1024 + 256 ))
echo "DMG payload: ${PAYLOAD_KIB} KiB; explicit image size: ${DMG_SIZE_MB} MiB"
df -h /
hdiutil create \
    -volname YandexFast \
    -srcfolder "$DMG_ROOT" \
    -ov \
    -format UDZO \
    -imagekey zlib-level=9 \
    -size "${DMG_SIZE_MB}m" \
    "$DMG_OUTPUT_PATH" >/dev/null
hdiutil verify "$DMG_OUTPUT_PATH" >/dev/null

if [[ ! -s "$OUTPUT_PATH" || ! -s "$DMG_OUTPUT_PATH" ]]; then
    echo "ZIP/DMG output missing or empty" >&2
    exit 1
fi
echo "Note: package is ad-hoc signed and not notarized; INSTALL.txt discloses the manual first-open step."
echo "Packaged $OUTPUT_PATH"
echo "Packaged $DMG_OUTPUT_PATH"
shasum -a 256 "$OUTPUT_PATH" "$DMG_OUTPUT_PATH"
