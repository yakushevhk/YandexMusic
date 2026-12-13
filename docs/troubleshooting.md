# Решение проблем (Troubleshooting)

## macOS блокирует запуск неподписанного приложения

Сборка подписана ad-hoc (без нотаризации Apple Developer). Откройте `YandexFast.app` через правый клик → **Открыть** или выполните в терминале:

```bash
xattr -dr com.apple.quarantine /Applications/YandexFast.app
```

## Windows SmartScreen показывает предупреждение

Бинарник не подписан коммерческим сертификатом. Нажмите **Подробнее** (**More info**) → **Выполнить в любом случае** (**Run anyway**).

## Ошибка сборки на Linux (отсутствуют заголовки ALSA / X11 / Wayland / fontconfig)

Установите полный набор системных пакетов для сборки (идентично CI):

```bash
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libxcb1-dev libwayland-dev libfontconfig1-dev
```

## Ошибка компиляции `trim_prefix_suffix` в `gpui`

Обновите стабильный Rust до версии `1.100.1+`:

```bash
rustup update stable
```

## Сообщение «Аудио-устройство недоступно»

Возникает, если в системе нет активного устройства вывода звука (например, в headless VM или при отключённой звуковой карте). Подключите аудиоустройство и повторите запуск трека — приложение инициализирует вывод звука лениво при воспроизведении.

## Ошибка авторизации или истёкший токен

Откройте **Настройки** → выйдите из аккаунта и авторизуйтесь повторно через `ya.ru/device` (либо удалите файл `token` из каталога конфигурации, указанного в [docs/authentication.md](authentication.md)).
