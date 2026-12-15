//! Точка входа неофициального десктоп-клиента YandexFast на Rust + GPUI.
//! Проект создан для тестирования и демонстрации возможностей Rust в нативных GUI-приложениях.

mod api;
mod app;
mod player;
mod text;
mod updater;

fn main() {
    app::run();
}
