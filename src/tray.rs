//! System tray / menu bar integration.
//!
//! Linux uses the pure-Rust KSNI backend, so the client does not depend on
//! GTK/libappindicator being installed. If the desktop has no tray service,
//! integration simply stays disabled and the main window remains fully usable.

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub struct TrayIntegration {
    icon: TrayIcon,
    track_item: MenuItem,
    toggle_item: MenuItem,
    previous_item: MenuItem,
    next_item: MenuItem,
    like_item: MenuItem,
    dislike_item: MenuItem,
    show_item: MenuItem,
    quit_item: MenuItem,
    language: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Toggle,
    Next,
    Previous,
    Like,
    Dislike,
    Show,
    Quit,
}

fn tray_labels(
    language: &str,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    match language {
        "en" => (
            "Play / Pause",
            "Previous track",
            "Next track",
            "Like",
            "Dislike",
            "Show YandexFast",
            "Quit",
        ),
        "kk" => (
            "Үзіліс / ойнату",
            "Алдыңғы трек",
            "Келесі трек",
            "Ұнады",
            "Ұнамады",
            "YandexFast көрсету",
            "Шығу",
        ),
        "uz" => (
            "Pauza / ijro",
            "Oldingi trek",
            "Keyingi trek",
            "Yoqtirish",
            "Yoqtirmaslik",
            "YandexFast ko‘rsatish",
            "Chiqish",
        ),
        _ => (
            "Пауза / играть",
            "Предыдущий трек",
            "Следующий трек",
            "Нравится",
            "Не нравится",
            "Показать YandexFast",
            "Выйти",
        ),
    }
}

impl TrayIntegration {
    pub fn new(language: &str) -> Option<Self> {
        let menu = Menu::new();
        let (
            toggle_label,
            previous_label,
            next_label,
            like_label,
            dislike_label,
            show_label,
            quit_label,
        ) = tray_labels(language);
        let track_item = MenuItem::with_id("track", "YandexFast", false, None);
        let toggle = MenuItem::with_id("toggle", toggle_label, true, None);
        let previous = MenuItem::with_id("previous", previous_label, true, None);
        let next = MenuItem::with_id("next", next_label, true, None);
        let like = MenuItem::with_id("like", like_label, true, None);
        let dislike = MenuItem::with_id("dislike", dislike_label, true, None);
        let show = MenuItem::with_id("show", show_label, true, None);
        let quit = MenuItem::with_id("quit", quit_label, true, None);
        menu.append_items(&[
            &track_item,
            &toggle,
            &previous,
            &next,
            &like,
            &dislike,
            &show,
            &quit,
        ])
        .ok()?;

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("YandexFast")
            .with_icon(tray_icon_image())
            .build()
            .ok()?;
        Some(Self {
            icon,
            track_item,
            toggle_item: toggle,
            previous_item: previous,
            next_item: next,
            like_item: like,
            dislike_item: dislike,
            show_item: show,
            quit_item: quit,
            language: language.to_string(),
        })
    }

    pub fn set_language(&mut self, language: &str) {
        if self.language == language {
            return;
        }
        self.language = language.to_string();
        let (
            toggle_label,
            previous_label,
            next_label,
            like_label,
            dislike_label,
            show_label,
            quit_label,
        ) = tray_labels(language);
        self.toggle_item.set_text(toggle_label);
        self.previous_item.set_text(previous_label);
        self.next_item.set_text(next_label);
        self.like_item.set_text(like_label);
        self.dislike_item.set_text(dislike_label);
        self.show_item.set_text(show_label);
        self.quit_item.set_text(quit_label);
    }

    pub fn update_track(
        &mut self,
        title: &str,
        artist: &str,
        paused: bool,
        position: f64,
        duration: f64,
    ) {
        let state = match (self.language.as_str(), paused) {
            ("en", true) => "Paused",
            ("en", false) => "Playing",
            ("kk", true) => "Үзіліс",
            ("kk", false) => "Ойналуда",
            ("uz", true) => "Pauza",
            ("uz", false) => "Ijroda",
            (_, true) => "Пауза",
            (_, false) => "Играет",
        };
        let progress = if duration > 1.0 {
            format!(" · {:.0}%", (position / duration).clamp(0.0, 1.0) * 100.0)
        } else {
            String::new()
        };
        self.track_item
            .set_text(format!("{artist} — {title}{progress}"));
        let _ = self.icon.set_tooltip(Some(format!(
            "YandexFast — {state}: {artist} — {title}{progress}"
        )));
    }

    pub fn stopped(&mut self) {
        let _ = self.icon.set_tooltip(Some("YandexFast"));
    }

    pub fn drain_actions(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let action = match event.id.as_ref() {
                "toggle" => Some(TrayAction::Toggle),
                "next" => Some(TrayAction::Next),
                "previous" => Some(TrayAction::Previous),
                "like" => Some(TrayAction::Like),
                "dislike" => Some(TrayAction::Dislike),
                "show" => Some(TrayAction::Show),
                "quit" => Some(TrayAction::Quit),
                _ => None,
            };
            if let Some(action) = action {
                actions.push(action);
            }
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                actions.push(TrayAction::Show);
            }
        }
        actions
    }
}

fn tray_icon_image() -> Icon {
    const SIZE: usize = 32;
    let mut rgba = vec![0_u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let radius = (dx * dx + dy * dy).sqrt();
            let inside = radius <= 14.5;
            let triangle_width = (14.0 - (y as f32 - 16.0).abs()).max(0.0) * 0.72;
            let triangle =
                x as f32 >= 12.0 && x as f32 <= 12.0 + triangle_width && (9..=23).contains(&y);
            let offset = (y * SIZE + x) * 4;
            if triangle {
                rgba[offset] = 10;
                rgba[offset + 1] = 10;
                rgba[offset + 2] = 10;
                rgba[offset + 3] = 255;
            } else if inside {
                rgba[offset] = 244;
                rgba[offset + 1] = 205;
                rgba[offset + 2] = 38;
                rgba[offset + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32).expect("generated tray icon is valid RGBA")
}
