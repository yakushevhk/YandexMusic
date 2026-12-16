//! Нативная интеграция «Сейчас играет» и media-клавиш через souvlaki.
//! На Linux это MPRIS, на macOS — MediaPlayer/Now Playing, на Windows — SMTC.

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub struct MediaIntegration {
    controls: MediaControls,
    events: Receiver<MediaControlEvent>,
}

impl MediaIntegration {
    pub fn new() -> Option<Self> {
        // В headless/limited Linux-сессии session bus может отсутствовать. souvlaki
        // в zbus-режиме паникует в фоновом потоке при таком подключении, поэтому
        // интеграцию заранее отключаем, а обычный плеер продолжает работать.
        #[cfg(target_os = "linux")]
        {
            let bus_available = std::env::var("XDG_RUNTIME_DIR")
                .map(|dir| std::path::Path::new(&dir).join("bus").exists())
                .unwrap_or(false);
            if !bus_available {
                return None;
            }
        }
        #[cfg(target_os = "windows")]
        {
            // souvlaki требует HWND для SMTC, а gpui-kit пока не отдаёт его наружу.
            // Лучше корректно работать без системной интеграции, чем падать при запуске.
            return None;
        }
        let config = PlatformConfig {
            display_name: "YandexFast",
            dbus_name: "yandexfast",
            hwnd: None,
        };
        let mut controls = MediaControls::new(config).ok()?;
        let (tx, events) = channel();
        controls
            .attach(move |event| {
                let _ = tx.send(event);
            })
            .ok()?;
        Some(Self { controls, events })
    }

    pub fn drain_events(&self) -> Vec<MediaControlEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            events.push(event);
        }
        events
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_track(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        cover_url: Option<&str>,
        duration: f64,
        paused: bool,
        position: f64,
    ) {
        let position = (position.max(0.0) * 1000.0).round() as u64;
        let playback = if paused {
            MediaPlayback::Paused {
                progress: Some(MediaPosition(Duration::from_millis(position))),
            }
        } else {
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_millis(position))),
            }
        };
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(title),
            artist: Some(artist),
            album: Some(album),
            cover_url,
            duration: Some(Duration::from_secs_f64(duration.max(0.0))),
        });
        let _ = self.controls.set_playback(playback);
    }

    pub fn update_playback(&mut self, paused: bool, position: f64) {
        let position = (position.max(0.0) * 1000.0).round() as u64;
        let playback = if paused {
            MediaPlayback::Paused {
                progress: Some(MediaPosition(Duration::from_millis(position))),
            }
        } else {
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_millis(position))),
            }
        };
        let _ = self.controls.set_playback(playback);
    }

    pub fn stopped(&mut self) {
        let _ = self.controls.set_playback(MediaPlayback::Stopped);
    }
}
