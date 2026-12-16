//! Точка входа неофициального десктоп-клиента YandexFast на Rust + GPUI.
//!
//! YandexFast — публичный open-source проект энтузиастов. Он не является продуктом,
//! сервисом или официальной сборкой Яндекса, не аффилирован с Яндексом и не одобрен им.
//! Вопросы и ошибки направляйте владельцу репозитория через GitHub Issues.

mod api;
mod app;
mod global_hotkeys;
mod local;
mod media;
mod player;
mod text;
mod tray;
mod updater;

fn main() {
    app::run();
}
