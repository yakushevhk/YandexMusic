#!/bin/sh
# Локальная сборка и установка YandexFast на Linux в ~/.local
set -eu
cargo install --path . --locked --root "$HOME/.local"
mkdir -p "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps"
cp packaging/linux/yandexfast.desktop "$HOME/.local/share/applications/"
cp packaging/linux/yandexfast.svg "$HOME/.local/share/icons/hicolor/scalable/apps/yandexfast.svg"
echo "Установлено. Запустите ~/.local/bin/yandexfast или откройте YandexFast из меню приложений."
