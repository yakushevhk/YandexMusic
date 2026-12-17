//! Локальные данные клиента: история прослушивания, статистика, закладки и недавние поиски.
//!
//! Это не попытка воспроизвести закрытую серверную статистику Яндекса: всё считается
//! только локально на устройстве и хранится в ~/.config/yandexfast.

use crate::api::{config_dir, Track};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub track: Track,
    pub played_at: u64,
    pub position: f64,
    pub completed: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ListeningStats {
    pub total_seconds: u64,
    pub completed_plays: u64,
    pub skips: u64,
    pub seconds_by_artist: HashMap<String, u64>,
    #[serde(default)]
    pub seconds_by_day: HashMap<String, u64>,
    pub seconds_by_track: HashMap<String, u64>,
    pub plays_by_track: HashMap<String, u64>,
}

impl ListeningStats {
    pub fn add_listen(&mut self, track: &Track, seconds: f64, completed: bool, skipped: bool) {
        let seconds = seconds.max(0.0).round() as u64;
        if seconds > 0 {
            self.total_seconds = self.total_seconds.saturating_add(seconds);
            let day = chrono::Local::now().format("%Y-%m-%d").to_string();
            let day_seconds = self.seconds_by_day.entry(day).or_default();
            *day_seconds = day_seconds.saturating_add(seconds);
            let track_seconds = self.seconds_by_track.entry(track.id.clone()).or_default();
            *track_seconds = track_seconds.saturating_add(seconds);
            for artist in &track.artists {
                let artist_seconds = self.seconds_by_artist.entry(artist.clone()).or_default();
                *artist_seconds = artist_seconds.saturating_add(seconds);
            }
        }
        if completed {
            self.completed_plays = self.completed_plays.saturating_add(1);
            let plays = self.plays_by_track.entry(track.id.clone()).or_default();
            *plays = plays.saturating_add(1);
        }
        if skipped {
            self.skips = self.skips.saturating_add(1);
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn data_path(name: &str) -> PathBuf {
    config_dir().join(name)
}

fn load_json<T>(name: &str) -> T
where
    T: for<'de> Deserialize<'de> + Default,
{
    fs::read_to_string(data_path(name))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_json<T: Serialize>(name: &str, value: &T) {
    let _ = fs::create_dir_all(config_dir());
    if let Ok(text) = serde_json::to_string_pretty(value) {
        let _ = fs::write(data_path(name), text);
    }
}

pub fn load_history() -> Vec<HistoryEntry> {
    load_json("history.json")
}

pub fn push_history(
    history: &mut Vec<HistoryEntry>,
    track: &Track,
    position: f64,
    completed: bool,
) {
    if track.id.is_empty() {
        return;
    }
    history.retain(|entry| entry.track.id != track.id);
    history.insert(
        0,
        HistoryEntry {
            track: track.clone(),
            played_at: now_unix(),
            position,
            completed,
        },
    );
    history.truncate(300);
    save_json("history.json", history);
}

pub fn load_stats() -> ListeningStats {
    load_json("stats.json")
}

pub fn save_stats(stats: &ListeningStats) {
    save_json("stats.json", stats);
}

pub fn load_recent_searches() -> Vec<String> {
    load_json("recent-searches.json")
}

pub fn push_recent_search(searches: &mut Vec<String>, query: &str) {
    let query = query.trim();
    if query.len() < 2 {
        return;
    }
    searches.retain(|item| !item.eq_ignore_ascii_case(query));
    searches.insert(0, query.to_string());
    searches.truncate(12);
    save_json("recent-searches.json", searches);
}

pub fn clear_activity() {
    save_json("history.json", &Vec::<HistoryEntry>::new());
    save_json("stats.json", &ListeningStats::default());
    save_json("recent-searches.json", &Vec::<String>::new());
}

pub fn load_bookmarks() -> HashMap<String, Vec<f64>> {
    load_json("bookmarks.json")
}

pub fn save_bookmarks(bookmarks: &HashMap<String, Vec<f64>>) {
    save_json("bookmarks.json", bookmarks);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_accumulate_without_negative_values() {
        let track = Track {
            id: "1".into(),
            artists: vec!["Artist".into()],
            ..Default::default()
        };
        let mut stats = ListeningStats::default();
        stats.add_listen(&track, 12.4, true, false);
        stats.add_listen(&track, 2.6, false, true);
        assert_eq!(stats.total_seconds, 15);
        assert_eq!(stats.completed_plays, 1);
        assert_eq!(stats.skips, 1);
        assert_eq!(stats.seconds_by_artist["Artist"], 15);
    }
}
