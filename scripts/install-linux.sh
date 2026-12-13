#!/bin/sh
set -eu
cargo install --path . --locked --root "$HOME/.local"
mkdir -p "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps"
cp packaging/linux/yandexfast.desktop "$HOME/.local/share/applications/"
cp packaging/linux/yandexfast.svg "$HOME/.local/share/icons/hicolor/scalable/apps/yandexfast.svg"
echo "Installed. Run ~/.local/bin/yandexfast or open YandexFast from the applications menu."
