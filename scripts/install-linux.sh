#!/bin/sh
# Локальная сборка и установка YandexFast на Linux в ~/.local
set -eu
if [ -n "${YANDEXFAST_UPDATE_PUBLIC_KEY:-}" ]; then
    key_len=${#YANDEXFAST_UPDATE_PUBLIC_KEY}
    case "$YANDEXFAST_UPDATE_PUBLIC_KEY" in
        *[!0-9a-fA-F]*)
            echo "YANDEXFAST_UPDATE_PUBLIC_KEY must contain exactly 64 hex characters" >&2
            exit 1
            ;;
    esac
    if [ "$key_len" -ne 64 ]; then
        echo "YANDEXFAST_UPDATE_PUBLIC_KEY must contain exactly 64 hex characters" >&2
        exit 1
    fi
fi
cargo install --path . --locked --root "$HOME/.local"
mkdir -p "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps"
cp packaging/linux/yandexfast.desktop "$HOME/.local/share/applications/"
cp packaging/linux/yandexfast.svg "$HOME/.local/share/icons/hicolor/scalable/apps/yandexfast.svg"
if [ -n "${YANDEXFAST_UPDATE_PUBLIC_KEY:-}" ]; then
    echo "Установлено с публичным ключом обновлений (установка подписанных обновлений включена)."
else
    echo "Установлено в режиме проверки обновлений (без YANDEXFAST_UPDATE_PUBLIC_KEY установка обновлений запрещена)."
fi
echo "Запустите ~/.local/bin/yandexfast или откройте YandexFast из меню приложений."
