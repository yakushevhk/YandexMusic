# Как внести вклад (Contributing)

Спасибо за интерес к YandexFast — неофициальному экспериментальному клиенту Яндекс Музыки на Rust + GPUI!

## Подготовка окружения

1. Установите актуальный стабильный инструментарий Rust через [rustup](https://rustup.rs/) (рекомендуется Rust `1.100+` с компонентами `rustfmt` и `clippy`).
2. На Linux (Ubuntu/Debian) установите системные библиотеки для аудио и GPUI (точно такой же набор используется в CI):
   ```bash
   sudo apt-get update && sudo apt-get install -y \
     libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
     libxcb1-dev libwayland-dev libfontconfig1-dev
   ```

## Обязательные проверки перед Pull Request

Перед отправкой PR убедитесь, что локально проходят все проверки:

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
bash -n scripts/*.sh
```

## Гигиена и безопасность

- **Никогда не коммитьте OAuth-токены, файлы из `~/.config/yandexfast`, `~/Library/Application Support/yandexfast`, скриншоты с личными данными аккаунта или локальные архивы с секретами.**
- Не добавляйте обратно функции скачивания треков в локальные файлы.
- Придерживайтесь русского языка в документации и комментариях в коде.

## Кодекс поведения

Участие в проекте регулируется [Кодексом поведения](CODE_OF_CONDUCT.md).

## Сообщения об ошибках и уязвимостях

- Для багов и предложений используйте шаблоны [Отчёт об ошибке](.github/ISSUE_TEMPLATE/bug_report.yml) и [Предложение функции](.github/ISSUE_TEMPLATE/feature_request.yml).
- По вопросам безопасности следуйте инструкциям в [SECURITY.md](SECURITY.md) вместо создания публичного Issue.
