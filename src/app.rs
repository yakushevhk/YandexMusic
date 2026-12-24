//! Графический интерфейс неофициального клиента YandexFast на базе Rust и GPUI Kit.
//! Поддерживает стриминг, «Мою волну», поиск, библиотеку, тексты песен и нативное меню macOS.

use crate::api::*;
use crate::global_hotkeys::{GlobalHotkeyAction, GlobalHotkeys};
use crate::local::{self, HistoryEntry, ListeningStats};
use crate::media::MediaIntegration;
use crate::player::{AudioData, PlayerEvent, PlayerHandle};
use crate::text::{
    humanize_error, parse_lrc, parse_lrclib_lyricsfile, plain_lyric_lines, LyricLine,
};
use crate::tray::{TrayAction, TrayIntegration};
use crate::updater::{spawn_update_check, UpdateEvent};
use anyhow::Result;
use gpui_kit::actions;
use gpui_kit::assets::IconName;
use gpui_kit::base::Selectable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputContentType, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::Disableable;
use gpui_kit::component::FocusableExt;
use gpui_kit::component::{Icon, Sizable, StyledExt, Theme, ThemeMode, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rand::seq::SliceRandom;
use rodio::Source as _;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
struct WaveSeekDrag;

impl Render for WaveSeekDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

const ON_YELLOW: gpui_kit::Hsla = gpui_kit::Hsla {
    h: 0.0,
    s: 0.0,
    l: 0.0,
    a: 1.0,
};
const SCRIM_BLACK: gpui_kit::Hsla = gpui_kit::Hsla {
    h: 0.0,
    s: 0.0,
    l: 0.0,
    a: 1.0,
};
const ON_VIVID: gpui_kit::Hsla = gpui_kit::Hsla {
    h: 0.0,
    s: 0.0,
    l: 0.97,
    a: 1.0,
};

static LIGHT_THEME: AtomicBool = AtomicBool::new(false);

fn light_theme() -> bool {
    LIGHT_THEME.load(Ordering::Relaxed)
}

fn color_yellow() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.15556,
        s: 1.0,
        l: 0.5,
        a: 1.0,
    }
}

fn color_yellow_hover() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.15510,
        s: 1.0,
        l: 0.48039,
        a: 1.0,
    }
}

fn color_yellow_pressed() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.15617,
        s: 1.0,
        l: 0.75098,
        a: 1.0,
    }
}

fn color_accent_text() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 1.0 / 6.0,
        s: 1.0,
        l: if light_theme() { 0.28 } else { 0.5 },
        a: 1.0,
    }
}

fn color_black() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.961 } else { 0.0 },
        a: 1.0,
    }
}

fn color_panel() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.961 } else { 0.102 },
        a: 1.0,
    }
}

fn color_panel2() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 1.0 } else { 0.0706 },
        a: 1.0,
    }
}

fn color_border() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.0 } else { 1.0 },
        a: if light_theme() { 0.1 } else { 0.04 },
    }
}

fn color_fg() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.102 } else { 0.9 },
        a: 1.0,
    }
}

fn color_muted() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.4 } else { 1.0 },
        a: if light_theme() { 1.0 } else { 0.5 },
    }
}

fn stream_quality_key(track_id: &str, lossless: bool, efficient: bool) -> String {
    let quality = if lossless {
        "lossless"
    } else if efficient {
        "lq"
    } else {
        "nq"
    };
    format!("{}:{}", track_id, quality)
}

fn playback_quality_badge(stream_quality_label: &str) -> Option<(&'static str, bool)> {
    if stream_quality_label.is_empty() {
        return None;
    }
    let label = stream_quality_label.to_lowercase();
    if label.contains("lossless") || label.contains("flac") {
        Some(("FLAC", true))
    } else if label.contains("lq") {
        Some(("LQ", false))
    } else if label.contains("nq") {
        Some(("NQ", false))
    } else {
        Some(("HQ", false))
    }
}

fn color_dim() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.4 } else { 0.302 },
        a: 1.0,
    }
}

fn color_brand() -> gpui_kit::Hsla {
    color_yellow()
}

static COVER_PREFETCH_IN_FLIGHT: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
static COVER_PATH_CACHE: LazyLock<Mutex<HashMap<String, PathBuf>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static EXTERNAL_URL_EVENTS: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));

const LIKED_TRACKS_PAGE_SIZE: usize = 120;
const OVERLAY_CLICK_GRACE_MS: u64 = 120;

actions!(
    yandexfast,
    [
        TogglePlayback,
        NextTrackAction,
        PreviousTrackAction,
        SeekForwardAction,
        SeekBackwardAction,
        VolumeUpAction,
        VolumeDownAction,
        MuteAction,
        ToggleShuffleAction,
        CycleRepeatAction,
        GoHomeAction,
        GoWaveAction,
        GoLibraryAction,
        GoChartAction,
        GoStationsAction,
        GoSettingsAction,
        LikeCurrentAction,
        TrackRadioAction,
        FocusSearchAction,
        CommandPaletteAction,
        CommandPaletteNextAction,
        CommandPalettePreviousAction,
        MiniPlayerAction,
        ListUpAction,
        ListDownAction,
        ListActivateAction,
        ListPlayNextAction,
        ListQueueEndAction,
        ListLikeAction,
        ShowQueueAction,
        BookmarkCurrentAction,
        CycleSearchFilterAction,
        SpeedDownAction,
        SpeedUpAction,
        CloseOverlayAction,
        QuitApplicationAction,
        HideApplicationAction,
        HideOthersAction,
        MinimizeWindowAction,
        ZoomWindowAction,
        ToggleFullScreenWindowAction,
        CloseWindowAction,
    ]
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Home,
    Search,
    Library,
    NonMusic,
    Wave,
    Stations,
    Chart,
    Settings,
    AlbumDetail,
    ArtistDetail,
    PlaylistDetail,
    Queue,
    Lyrics,
    NowPlaying,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LibraryTab {
    Overview,
    Tracks,
    Playlists,
    Albums,
    Artists,
    Podcasts,
    History,
    Stats,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchFilter {
    All,
    Tracks,
    Albums,
    Artists,
    Playlists,
    Books,
}

#[derive(Clone, Debug)]
enum CardAction {
    Album(String),
    Artist(Artist),
    Playlist(Playlist),
}

#[derive(Clone, Debug)]
enum DetailData {
    Album {
        album: Album,
        tracks: Vec<Track>,
    },
    Artist {
        artist: Artist,
        tracks: Vec<Track>,
        albums: Vec<Album>,
        similar_artists: Vec<Artist>,
    },
    Playlist {
        playlist: Playlist,
        tracks: Vec<Track>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ShortcutHintMode {
    All,
    Navigation,
    Playback,
}

#[derive(Clone)]
enum ContextMenuTarget {
    Track {
        track: Track,
        tracks: TrackRowQueue,
        index: usize,
        wave: bool,
    },
    Album(String),
    Artist(Artist),
    Playlist(Playlist),
    Account,
    PlayerSoundSettings,
}

#[derive(Clone)]
struct ContextMenuState {
    x: f32,
    y: f32,
    target: ContextMenuTarget,
}

#[derive(Clone)]
struct TrackModalState {
    track: Track,
    tracks: TrackRowQueue,
    index: usize,
    wave: bool,
    album: Option<Album>,
    lyrics: Option<String>,
    lyrics_expanded: bool,
    similar_tracks: Vec<Track>,
    details_loading: bool,
}

#[derive(Clone)]
struct NavEntry {
    page: Page,
    detail: Option<DetailData>,
}

#[derive(Clone)]
struct CommandPaletteItem {
    command: String,
    label: String,
    category: &'static str,
}

impl CommandPaletteItem {
    fn action(command: &str, label: &str) -> Self {
        Self {
            command: command.to_string(),
            label: label.to_string(),
            category: "Действие",
        }
    }

    fn object(command: String, label: String, category: &'static str) -> Self {
        Self {
            command,
            label,
            category,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PlaylistExport {
    app: String,
    version: String,
    title: String,
    exported_at: String,
    tracks: Vec<Track>,
}

fn csv_cell(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn playlist_csv(tracks: &[Track]) -> String {
    let mut out = String::from("id,album_id,title,artists,album,duration_ms\n");
    for track in tracks {
        out.push_str(&format!(
            "{},{},{},{},{},{}\n",
            csv_cell(&track.id),
            csv_cell(&track.album_id),
            csv_cell(&track.title),
            csv_cell(&track.artist_line()),
            csv_cell(&track.album_title),
            track.duration_ms
        ));
    }
    out
}

fn localized_account_subscription_summary(
    account: &Account,
    language: InterfaceLanguage,
) -> String {
    if !account.plus {
        return localized_interface_text(language, "Без Plus", "No Plus").into();
    }
    account_subscription_summary(account)
}

fn playlist_text(tracks: &[Track]) -> String {
    tracks
        .iter()
        .map(|track| {
            format!(
                "{} — {} [{}]{}",
                track.artist_line(),
                track.title,
                track.id,
                if track.album_id.is_empty() {
                    String::new()
                } else {
                    format!(" album:{}", track.album_id)
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn account_subscription_summary(account: &Account) -> String {
    if !account.plus {
        return "Без Plus".into();
    }
    let mut parts = Vec::new();
    let product = match account.subscription_product.as_str() {
        "" | "subscription" | "plus" => "Plus".to_string(),
        product => product.replace('_', " "),
    };
    parts.push(product);
    if !account.subscription_expires.is_empty() && !account.subscription_is_fallback {
        let date = account
            .subscription_expires
            .chars()
            .take(10)
            .collect::<String>();
        parts.push(format!("до {date}"));
    }
    if !account.subscription_price.is_empty() && !account.subscription_is_fallback {
        parts.push(account.subscription_price.clone());
    }
    parts.join(" · ")
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    while let Some(ch) = chars.next() {
        if ch == '"' {
            if quoted && chars.peek() == Some(&'"') {
                current.push('"');
                chars.next();
            } else {
                quoted = !quoted;
            }
        } else if ch == ',' && !quoted {
            cells.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    cells.push(current.trim().to_string());
    cells
}

fn track_from_csv_cells(cells: &[String]) -> Option<Track> {
    if cells.len() < 3 || cells[0] == "id" || cells[0].is_empty() {
        return None;
    }
    let artists = cells
        .get(3)
        .map(|value| {
            value
                .split([';', '—'])
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Some(Track {
        id: cells[0].clone(),
        album_id: cells.get(1).cloned().unwrap_or_default(),
        title: cells[2].clone(),
        artists,
        artist_ids: Vec::new(),
        album_title: cells.get(4).cloned().unwrap_or_default(),
        duration_ms: cells
            .get(5)
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0),
        cover_uri: String::new(),
        available: true,
        lyrics_available: false,
        explicit: false,
        content_type: String::new(),
        remember_position: false,
        stream_position_sec: None,
        stream_finished: false,
    })
}

fn parse_playlist_import(
    text: &str,
    fallback_title: &str,
    client: &YandexClient,
) -> Result<(String, Vec<Track>)> {
    if let Ok(export) = serde_json::from_str::<PlaylistExport>(text) {
        return Ok((export.title, export.tracks));
    }
    let first_line = text.lines().next().unwrap_or_default();
    if first_line.starts_with("id,album_id,title") {
        let tracks = text
            .lines()
            .skip(1)
            .filter_map(|line| track_from_csv_cells(&parse_csv_line(line)))
            .collect::<Vec<_>>();
        return Ok((fallback_title.to_string(), tracks));
    }
    let mut tracks = Vec::new();
    for line in text.lines().take(300) {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let id = if line.chars().all(|ch| ch.is_ascii_digit()) {
            Some(line.to_string())
        } else {
            line.split(['[', ']'])
                .nth(1)
                .and_then(|inside| inside.split_whitespace().next())
                .filter(|inside| inside.chars().all(|ch| ch.is_ascii_digit()))
                .map(str::to_string)
                .or_else(|| {
                    parse_yandex_music_link(line).and_then(|link| match link {
                        YandexLink::Track(id) => Some(id),
                        _ => None,
                    })
                })
        };
        let track = id.and_then(|id| client.track(&id).ok()).or_else(|| {
            client
                .search(line)
                .ok()
                .and_then(|results| results.tracks.into_iter().next())
        });
        if let Some(track) = track {
            tracks.push(track);
        }
    }
    Ok((fallback_title.to_string(), tracks))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SleepTimer {
    At(Instant),
    EndOfTrack,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum AnimationQuality {
    #[default]
    Auto,
    Full,
    Balanced,
    Minimal,
    Eco,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum AnimationStyle {
    #[default]
    Nebula,
    Aurora,
    Comet,
    Mist,
    Halo,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PrefetchMode {
    Off,
    #[default]
    Balanced,
    Eager,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum EqPreset {
    #[default]
    #[serde(alias = "flat")]
    Default,
    Custom,
    Classical,
    Club,
    Dance,
    #[serde(alias = "bass")]
    BassBoost,
    BassAndTrebleBoost,
    #[serde(alias = "treble")]
    TrebleBoost,
    Speakers,
    LargeHall,
    Concert,
    Party,
    Pop,
    Reggae,
    Rock,
    Ska,
    Soft,
    SoftRock,
    Techno,
    #[serde(alias = "vocal")]
    LegacyVocal,
}

impl EqPreset {
    const CANONICAL: [Self; 19] = [
        Self::Default,
        Self::Custom,
        Self::Classical,
        Self::Club,
        Self::Dance,
        Self::BassBoost,
        Self::BassAndTrebleBoost,
        Self::TrebleBoost,
        Self::Speakers,
        Self::LargeHall,
        Self::Concert,
        Self::Party,
        Self::Pop,
        Self::Reggae,
        Self::Rock,
        Self::Ska,
        Self::Soft,
        Self::SoftRock,
        Self::Techno,
    ];

    // Частотная сетка повторяет official desktop equalizer: 60/170/310/600,
    // 1k/3k/6k/12k/14k/16k. DSP использует официальную цепочку lowshelf/peaking/highshelf.
    fn bands_db(self) -> [f32; 10] {
        match self {
            Self::Default | Self::Custom => [0.0; 10],
            Self::Classical => [-0.5, -0.5, -0.5, -0.5, -0.5, -0.5, -3.5, -3.5, -3.5, -4.5],
            Self::Club | Self::LegacyVocal => {
                [-0.5, -0.5, 4.0, 2.5, 2.5, 2.5, 1.5, -0.5, -0.5, -0.5]
            }
            Self::Dance => [4.5, 3.5, 1.0, -0.5, -0.5, -2.5, -3.5, -3.5, -0.5, -0.5],
            Self::BassBoost => [4.0, 4.5, 4.5, 2.5, 0.5, -2.0, -4.0, -5.0, -5.5, -5.5],
            Self::BassAndTrebleBoost => [3.5, 2.5, -0.5, -3.5, -2.0, 0.5, 4.0, 5.5, 6.0, 6.0],
            Self::TrebleBoost => [-4.5, -4.5, -4.5, -2.0, 1.0, 5.5, 8.0, 8.0, 8.0, 8.0],
            Self::Speakers => [2.0, 5.5, 2.5, -1.5, -1.0, 0.5, 2.0, 4.5, 6.0, 7.0],
            Self::LargeHall => [5.0, 5.0, 2.5, 2.5, -0.5, -2.0, -2.0, -2.0, -0.5, -0.5],
            Self::Concert => [-2.0, -0.5, 2.0, 2.5, 2.5, 2.5, 2.0, 1.0, 1.0, 1.0],
            Self::Party => [3.5, 3.5, -0.5, -0.5, -0.5, -0.5, -0.5, -0.5, 3.5, 3.5],
            Self::Pop => [-0.5, 2.0, 3.5, 4.0, 2.5, -0.5, -1.0, -1.0, -0.5, -0.5],
            Self::Reggae => [-0.5, -0.5, -0.5, -2.5, -0.5, 3.0, 3.0, -0.5, -0.5, -0.5],
            Self::Rock => [4.0, 2.0, -2.5, -4.0, -1.5, 2.0, 4.0, 5.5, 5.5, 5.5],
            Self::Ska => [-1.0, -2.0, -2.0, -0.5, 2.0, 2.5, 4.0, 4.5, 5.5, 4.5],
            Self::Soft => [2.0, 0.5, -0.5, -1.0, -0.5, 2.0, 4.0, 4.5, 5.5, 6.0],
            Self::SoftRock => [2.0, 2.0, 1.0, -0.5, -2.0, -2.5, -1.5, -0.5, 1.0, 4.0],
            Self::Techno => [4.0, 2.5, -0.5, -2.5, -2.0, -0.5, 4.0, 4.5, 4.5, 4.0],
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PlayerBarVisual {
    #[default]
    Waveform,
    Off,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum PodcastShelfFilter {
    #[default]
    All,
    Podcasts,
    Audiobooks,
}

impl PodcastShelfFilter {
    fn matches(self, content_type: &str) -> bool {
        match self {
            Self::All => true,
            Self::Podcasts => content_type.is_empty() || content_type == "podcast",
            Self::Audiobooks => content_type == "audiobook",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum LibrarySort {
    #[default]
    Added,
    Title,
    ReverseAdded,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum InterfaceLanguage {
    #[default]
    Russian,
    English,
    Kazakh,
    Uzbek,
}

impl InterfaceLanguage {
    fn resolve(saved: &str, legacy_english: bool) -> Self {
        match saved {
            "en" => Self::English,
            "kk" => Self::Kazakh,
            "uz" => Self::Uzbek,
            "ru" => Self::Russian,
            _ if legacy_english => Self::English,
            _ => Self::Russian,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Russian => "ru",
            Self::English => "en",
            Self::Kazakh => "kk",
            Self::Uzbek => "uz",
        }
    }
}

fn kazakh_text(russian: &str) -> Option<&'static str> {
    Some(match russian {
        "Перейти: Для вас" => "Өту: Сіз үшін",
        "Перейти: Моя волна" => "Өту: Менің толқыным",
        "Перейти: Моя коллекция" => "Өту: Менің коллекциям",
        "Перейти: Чарт" => "Өту: Чарт",
        "Перейти: Настройки" => "Өту: Баптаулар",
        "Перейти: Поиск" => "Өту: Іздеу",
        "Показать очередь" => "Кезекті көрсету",
        "Открыть историю прослушивания" => "Тыңдау тарихын ашу",
        "Открыть статистику прослушивания" => {
            "Тыңдау статистикасын ашу"
        }
        "Мини-плеер" => "Мини-плеер",
        "Сейчас играет" => "Қазір ойнатылып жатыр",
        "Далее в очереди" => "Кезектегі келесі тректер",
        "В случайном порядке" => "Кездейсоқ тәртіпте",
        "Текст песни" => "Ән мәтіні",
        "Читать полностью" => "Толық оқу",
        "Синхронный текст" => "Мәтіндік музыканы қосу",
        "Фокус-режим Волны" => "Толқын фокус режимі",
        "Запустить волну" => "Толқынды іске қосу",
        "Пауза / воспроизведение" => "Үзіліс / ойнату",
        "Следующий трек" => "Келесі трек",
        "Предыдущий трек" => "Алдыңғы трек",
        "Лайк текущего трека" => "Ағымдағы трекке лайк",
        "Радио по треку" => "Трек радиосы",
        "Перемешать" => "Араластыру",
        "Повтор" => "Қайталау",
        "Добро пожаловать в YandexFast" => "YandexFast-ке қош келдіңіз",
        "Понятно, начать" => "Түсінікті, бастау",
        "Понятно" => "Түсінікті",
        "Команда не найдена" => "Команда табылмады",
        "Поиск" => "Іздеу",
        "Моя волна" => "Менің толқыным",
        "Станции" => "Станциялар",
        "Для вас" => "Сіз үшін",
        "Для вас и Тренды" => "Сіз үшін және трендтер",
        "Действие" => "Әрекет",
        "Трек" => "Трек",
        "Альбом" => "Альбом",
        "Артист" => "Әртіс",
        "Коллекция" => "Топтама",
        "Обзор" => "Шолу",
        "Мои плейлисты" => "Плейлистерім",
        "Показать все" => "Барлығын көрсету",
        "Моя коллекция" => "Менің коллекциям",
        "У вашей музыки есть цвет" => "Музыкаңыздың түсі бар",
        "Подгружаю остальные треки…" => "Қосымша тректер жүктелуде…",
        "Чарт" => "Чарт",
        "Настроить" => "Баптау",
        "Настройки" => "Баптаулар",
        "Плейлист" => "Плейлист",
        "Плейлисты" => "Плейлисттер",
        "Тренды" => "Трендтер",
        "Продолжить прослушивание" => "Тыңдауды жалғастыру",
        "Мне нравится" => "Маған ұнайды",
        "Слушать Волну" => "Толқынды тыңдау",
        "Открыть плейлист" => "Плейлистті ашу",
        "Умные коллекции" => "Ақылды коллекциялар",
        "Новые релизы" => "Жаңа релиздер",
        "Популярные плейлисты" => "Танымал плейлисттер",
        "Недавние запросы" => "Соңғы сұраулар",
        "Ничего не найдено" => "Ештеңе табылмады",
        "Все" => "Барлығы",
        "Треки" => "Тректер",
        "Альбомы" => "Альбомдар",
        "Артисты" => "Орындаушылар",
        "Книги/подкасты" => "Кітаптар/подкасттер",
        "Подкасты" => "Подкасттер",
        "История" => "Тарих",
        "недавнее прослушивание" => "жақында тыңдалғандар",
        "Статистика" => "Статистика",
        "Моя музыка" => "Менің музыкам",
        "Слушать" => "Тыңдау",
        "Сегодня" => "Бүгін",
        "Вчера" => "Кеше",
        "На этой неделе" => "Осы аптада",
        "Раньше" => "Бұрын",
        "История прослушивания" => "Тыңдау тарихы",
        "Локальная статистика" => "Жергілікті статистика",
        "Динамика по дням" => "Күндер бойынша динамика",
        "Топ артистов" => "Топ орындаушылар",
        "Топ треков" => "Топ тректер",
        "Настроения и жанры" => "Көңіл-күй мен жанрлар",
        "Сейчас ничего не играет" => "Қазір ештеңе ойнамайды",
        "Текст" => "Мәтін",
        "Закрыть" => "Жабу",
        "Очередь" => "Кезек",
        "Очередь пуста" => "Кезек бос",
        "Язык интерфейса" => "Интерфейс тілі",
        "Интерфейс" => "Интерфейс",
        "Светлая тема" => "Жарық тема",
        "Компактная панель" => "Ықшам панель",
        "Компактные треки" => "Ықшам тректер",
        "Подсказки клавиш" => "Жылдам пернелер",
        "Волна в плеере" => "Плеердегі толқын",
        "Настройки звука" => "Дыбыс баптаулары",
        "Оптимальное использует сбалансированный поток; Превосходное — FLAC/FLAC-MP4, когда Яндекс его отдаёт." => "Оңтайлы режим теңдестірілген ағынды қолданады; Керемет режим Яндекс берсе FLAC/FLAC-MP4 пайдаланады.",
        "уровень" => "деңгей",
        "Включить эквалайзер" => "Эквалайзерді қосу",
        "По умолчанию" => "Әдепкі бойынша",
        "Своя настройка" => "Өз баптауы",
        "Классическая музыка" => "Классикалық музыка",
        "Клубная музыка" => "Клубтық музыка",
        "Танцевальная музыка" => "Танцевальная",
        "Усиление НЧ" => "ТЖ күшеюі",
        "Усиление НЧ и ВЧ" => "ТЖ және ЖЖ күшеюі",
        "Усиление ВЧ" => "ЖЖ күшеюі",
        "Колонки ноутбука" => "Ноутбук бағандары",
        "Большой зал" => "Үлкен зал",
        "Концерт" => "Концерт",
        "Вечеринка" => "Сауық кеші",
        "Поп" => "Поп",
        "Регги" => "Регги",
        "Рок" => "Рок-музыка",
        "Ска" => "Ска",
        "Мягкое звучание" => "Жағымды дыбыс",
        "Софт-рок" => "Софт-рок",
        "Техно" => "Техно",
        "Выключить эквалайзер" => "Эквалайзерді сөндіру",
        "Выключить звук" => "Дыбысты өшіру",
        "Включить звук" => "Дыбысты қосу",
        "Превосходное" => "Керемет",
        "Оптимальное" => "Оңтайлы",
        "Экономичное" => "Үнемді",
        "Музыка в lossless и других высококачественных форматах для быстрого интернета и хорошей акустики" => "Lossless және жоғары сапалы басқа форматтардағы музыка — жылдам интернет пен жақсы акустика үшін",
        "Сбалансированный звук для большинства устройств" => "Көптеген құрылғыларға арналған теңдестірілген дыбыс",
        "Стабильное звучание при медленном интернете" => "Интернет баяу болса да, дауысы тұрақты болады",
        "Качество потока" => "Ағын сапасы",
        "Анимации" => "Анимациялар",
        "Авто" => "Авто",
        "Полные" => "Толық",
        "Баланс" => "Теңгерім",
        "Минимум" => "Минимум",
        "Эконом" => "Үнемді",
        "Воспроизведение" => "Ойнату",
        "Эквалайзер" => "Эквалайзер",
        "Ровный" => "Тегіс",
        "Бас" => "Бас",
        "Вокал" => "Вокал",
        "Верх" => "Жоғары жиілік",
        "Плавный переход" => "Жұмсақ өту",
        "Длительность crossfade" => "Crossfade ұзақтығы",
        "Prefetch аудио" => "Аудио prefetch",
        "Выкл" => "Өшірулі",
        "Быстрый" => "Жылдам",
        "Аудиоустройство" => "Аудио құрылғы",
        "Системное" => "Жүйелік",
        "Без таймера" => "Таймерсіз",
        "После трека" => "Тректен кейін",
        "Хранение и приватность" => "Сақтау және құпиялылық",
        "Ничего не играет" => "Ештеңе ойнамайды",
        "Выбери трек, станцию или Волну" => {
            "Трек, станция немесе Толқын таңдаңыз"
        }
        "Серверные Rotor-станции Яндекса с живыми обложками. Выбор карточки сразу запускает её волну." => "Жанды мукабалары бар Яндекс Rotor серверлік станциялары. Карточка таңдалса, толқын бірден іске қосылады.",
        "По настроению" => "Көңіл-күй бойынша",
        "По жанру" => "Жанр бойынша",
        "По активности" => "Белсенділік бойынша",
        "Настроение" => "Көңіл-күй",
        "Жанр" => "Жанр",
        "Активность" => "Белсенділік",
        "Станция" => "Станция",
        "Навигация, команды, onboarding, основные настройки, контекстные меню, tray и подсказки переведены; часть detail-страниц, серверные данные и технические сообщения остаются на русском." => "Навигация, командалар, onboarding, негізгі баптаулар, контекст мәзірлері, tray және анықтамалар аударылған; detail-беттердің бір бөлігі, сервер деректері және техникалық хабарлар орысша қалады.",
        "Порядок боковой панели" => "Бүйір панелінің реті",
        "Стрелки меняют порядок основных разделов; настройка сохраняется локально." => "Стрелкалар негізгі бөлімдер ретін өзгертеді; баптау локальді сақталады.",
        "Компактные режимы убирают лишние обложки и вторую строку, чтобы в окне помещалось больше музыки." => "Ықшам режимдер артық мукабалар мен екінші жолды жасырып, терезеге көбірек музыка сыйдырады.",
        "HQ / быстро" => "HQ / жылдам",
        "Интенсивность фона Волны" => "Толқын фонының қарқындылығы",
        "Уведомления смены трека" => "Трек ауысу хабарландырулары",
        "Точная подсветка слов" => "Сөздерді дәл белгілеу",
        "Настройки: анимации и визуал" => "Баптаулар: анимациялар мен визуал",
        "Настройки: звук и устройство" => "Баптаулар: дыбыс пен құрылғы",
        "Настройки: кэш и приватность" => "Баптаулар: кэш пен құпиялылық",
        "Таймер сна 30 минут" => "Ұйқы таймері 30 минут",
        "Выключить таймер сна" => "Ұйқы таймерін өшіру",
        "Выберите трек для mini player" => "Mini player үшін трек таңдаңыз",
        "Развернуть окно" => "Терезені қалпына келтіру",
        "Быстрый старт: запустите Мою волну, зажмите Cmd/Ctrl для подсказок, откройте Cmd/Ctrl+K для команд, а в книгах используйте ±15 секунд, скорость и закладки." => "Жылдам бастау: Менің толқынымды іске қосыңыз, кеңестер үшін Cmd/Ctrl басып тұрыңыз, командалар үшін Cmd/Ctrl+K ашыңыз, ал кітаптарда ±15 секунд, жылдамдық пен бетбелгілерді пайдаланыңыз.",
        "Волна показывает karaoke-строки, фон подстраивается под обложку, а в библиотеке есть локальная история и статистика. Скачивания треков нет — только стриминг." => "Толқын karaoke жолдарын көрсетеді, фон мұқабаға бейімделеді, ал кітапханада жергілікті тарих пен статистика бар. Тректерді жүктеу жоқ — тек стриминг.",
        "Часто слушаемое" => "Жиі тыңдалатын",
        "Ваши самые повторяемые треки" => "Ең жиі қайталанатын тректеріңіз",
        "Забытые любимые" => "Ұмытылған сүйіктілер",
        "Лайкнутые треки, которые давно не звучали" => "Жақында ойналмаған ұнаған тректер",
        "Вернуться к старому" => "Ескілерге оралу",
        "Треки из истории недели назад и раньше" => "Апта бұрын және одан ертерек тыңдалған тректер",
        "Короткий фокус" => "Қысқа фокус",
        "Компактные треки для рабочего ритма" => "Жұмыс ырғағына арналған қысқа тректер",
        "Для вас и тренды" => "Сіз үшін және трендтер",
        "Discovery mix" => "Discovery mix",
        "Давно не слушали" => "Ұзақ тыңдалмағандар",
        "Собираем для вас" => "Сіз үшін жиналуда",
        "Новое у любимых артистов" => "Сүйікті орындаушылардан жаңалықтар",
        "Чарт прямо сейчас" => "Дәл қазіргі чарт",
        "Волна энергии" => "Энергия толқыны",
        "Волна спокойствия" => "Тыныштық толқыны",
        "Волна счастья" => "Бақыт толқыны",
        "Электронная волна" => "Электронды толқын",
        "Настроить волну" => "Толқынды баптау",
        "ПЕРСОНАЛЬНАЯ СТАНЦИЯ" => "ЖЕКЕ СТАНЦИЯ",
        "Запустите трек, станцию или Волну — следующие композиции появятся здесь. Через правый клик можно добавлять треки следующими или в конец очереди." => "Тректі, станцияны немесе Толқынды іске қосыңыз — келесі композициялар осында пайда болады. Тінтуірдің оң батырмасы арқылы тректерді келесі немесе кезек соңына қоюға болады.",
        "короткое overlap-смешивание при смене треков" => "тректер ауысканда қысқа overlap-араласу",
        "native notification при переходе на новый трек" => "жаңа трек басталғанда жүйелік notification",
        "opt-in LRCLIB: отправляет название, исполнителя, альбом и длительность трека" => "opt-in LRCLIB: трек атауын, орындаушыны, альбом мен ұзақтығын жібереді",
        "15 мин" => "15 мин",
        "30 мин" => "30 мин",
        "60 мин" => "60 мин",
        "Очистка не трогает токен, настройки, закладки и прогресс глав; аудиофайлы не удаляются, потому что клиент их не сохраняет." => "Тазалау токенге, баптауларға, бетбелгілер мен тарау прогрессіне тимейді; аудиофайлдар жойылмайды, өйткені клиент оларды сақтамайды.",
        "Играть следующим" => "Келесі болып ойнату",
        "Добавить в конец очереди" => "Кезек соңына қосу",
        "Убрать лайк" => "Лайкты алып тастау",
        "Лайк" => "Лайк",
        "Открыть альбом" => "Альбомды ашу",
        "Исполнитель" => "Орындаушы",
        "Открыть исполнителя" => "Орындаушыны ашу",
        "Копировать название и исполнителя" => "Атау мен орындаушыны көшіру",
        "Поделиться — копировать ссылку" => "Бөлісу — сілтемені көшіру",
        "Открыть в браузере" => "Браузерде ашу",
        "Открепить" => "Бекітуді алу",
        "Закрепить" => "Бекіту",
        "Радио по исполнителю" => "Орындаушы радиосы",
        "Включить перемешивание" => "Араластыруды қосу",
        "Выключить перемешивание" => "Араластыруды өшіру",
        "Включить повтор очереди" => "Кезекті қайталауды қосу",
        "Повторять один трек" => "Бір тректі қайталау",
        "Выключить повтор" => "Қайталауды өшіру",
        "Назад на 15 секунд" => "15 секунд артқа",
        "Вперёд на 15 секунд" => "15 секунд алға",
        "Радио по текущему треку" => "Ағымдағы трек радиосы",
        "Убрать дизлайк" => "Дизлайкты алу",
        "Не нравится" => "Ұнамайды",
        "Громкость ниже" => "Дыбыс деңгейін төмендету",
        "Громкость выше" => "Дыбыс деңгейін жоғарылату",
        "Настройки аккаунта" => "Аккаунт баптаулары",
        "Скопировать диагностику" => "Диагностиканы көшіру",
        "Открыть аккаунт в браузере" => "Аккаунтты браузерде ашу",
        "Выйти" => "Шығу",
        "В плейлист" => "Плейлистке",
        "Яндекс Музыка без Chromium" => "Chromium-сіз Яндекс Музыка",
        "Войдите через официальный OAuth Device Flow или вставьте готовый OAuth token." => "Ресми OAuth Device Flow арқылы кіріңіз немесе дайын OAuth token қойыңыз.",
        "Независимая open-source сборка для энтузиастов; не аффилирована с Яндексом." => "Энтузиастерге арналған тәуелсіз open-source сборка; Яндекспен байланысты емес.",
        "Подключить" => "Қосылу",
        "Войти через ya.ru/device" => "ya.ru/device арқылы кіру",
        "Код подтверждения" => "Растау коды",
        "OAuth-токен Яндекс Музыки" => "Яндекс Музыка OAuth-токені",
        "Трек, альбом, исполнитель" => "Трек, альбом, орындаушы",
        "Действие, трек, плейлист, настройка… · Ctrl+N/P" => "Әрекет, трек, плейлист, баптау… · Ctrl+N/P",
        "Название плейлиста" => "Плейлист атауы",
        "Новое название" => "Жаңа атау",
        "Описание плейлиста" => "Плейлист сипаттамасы",
        "Путь к PNG/JPEG обложке" => "PNG/JPEG мұқаба жолы",
        "Путь к JSON/CSV/TXT плейлиста" => "JSON/CSV/TXT плейлист жолы",
        "Поиск в списке треков" => "Тректер тізімінен іздеу",
        "Фильтр коллекции" => "Коллекция фильтрі",
        "Открыть папку кеша" => "Кэш қалтасын ашу",
        "Очистить обложки" => "Мұқабаларды тазалау",
        "Очистить историю" => "Тарихты тазалау",
        "Обновления" => "Жаңартулар",
        "Проверить" => "Тексеру",
        "Автообновление" => "Автожаңарту",
        "Перезапустить" => "Қайта іске қосу",
        "При включённом автообновлении приложение само проверяет GitHub Releases, скачивает сборку для текущей платформы, проверяет SHA-256 и устанавливает обновление." => "Автожаңарту қосылғанда қолданба GitHub Releases-ті тексеріп, ағымдағы платформаға арналған сборканы жүктеп, SHA-256 тексеріп, жаңартуды орнатады.",
        "Что нового и диагностика" => "Жаңалықтар және диагностика",
        "Что нового" => "Жаңалықтар",
        "Сообщить о проблеме" => "Мәселе туралы хабарлау",
        "Отладочная панель: вкл" => "Отладка панелі: қосулы",
        "Отладочная панель" => "Отладка панелі",
        "Отчёт содержит только версию, ОС, аудио-backend, размер кеша и состояние обновлений — токен и личные данные в него не попадают." => "Есепте тек нұсқа, ОЖ, аудио-backend, кэш көлемі және жаңарту күйі болады — токен мен жеке деректер кірмейді.",
        "Авторизация" => "Авторизация",
        "Токен хранится локально в ~/.config/yandexfast/token с правами 600." => "Токен ~/.config/yandexfast/token ішінде 600 құқықтарымен жергілікті сақталады.",
        "Войти через устройство" => "Құрылғы арқылы кіру",
        "Горячие клавиши" => "Жылдам пернелер",
        "О приложении" => "Қолданба туралы",
        "Открыть GitHub Issues" => "GitHub Issues ашу",
        "Скорость" => "Жылдамдық",
        "HQ MP3 стартует быстрее; Lossless использует FLAC/FLAC-MP4, когда Яндекс его отдаёт." => "HQ MP3 жылдам іске қосылады; Яндекс берген кезде Lossless FLAC/FLAC-MP4 қолданады.",
        "При выборе текущий трек перезапускается с той же позиции. Если устройство пропадает во время воспроизведения, плеер сначала сам пробует fallback на другое доступное устройство." => "Таңдалғанда ағымдағы трек сол позициядан қайта іске қосылады. Құрылғы ойнату кезінде жоғалса, плеер алдымен басқа қолжетімді құрылғыға fallback жасайды.",
        "За последние 15 секунд громкость плавно уходит в ноль; режим «После трека» специально отключает crossfade-переход на следующий трек." => "Соңғы 15 секундта дыбыс деңгейі біртіндеп нөлге түседі; «Тректен кейін» режимі келесі трекке crossfade-өтуді арнайы өшіреді.",
        "Вставьте OAuth-токен или используйте вход через устройство" => "OAuth-токенді қойыңыз немесе құрылғы арқылы кіріңіз",
        "Пауза или воспроизведение" => "Үзіліс немесе ойнату",
        "Переместить в очереди выше" => "Кезекте жоғары жылжыту",
        "Переместить в очереди ниже" => "Кезекте төмен жылжыту",
        "Переместить выше" => "Жоғары жылжыту",
        "Переместить ниже" => "Төмен жылжыту",
        "Убрать из плейлиста" => "Плейлисттен алып тастау",
        "Назад" => "Артқа",
        "Вперёд" => "Алға",
        "Перемотка трека" => "Тректі айналдыру",
        "Раздел выше" => "Бөлім жоғары",
        "Раздел ниже" => "Бөлім төмен",
        "Развернуть сейчас играет" => "Қазір ойнауда экранын ашу",
        "Дополнительные кнопки плеера" => "Плеердің қосымша батырмалары",
        "Действия с треком" => "Трек әрекеттері",
        "Контекстное меню" => "Контекстік мәзір",
        "Готов" => "Дайын",
        "Проверяю токен…" => "Токен тексерілуде…",
        "Код устройства уже активен. Введите его или дождитесь истечения." => "Құрылғы коды әлдеқашан белсенді. Оны енгізіңіз немесе мерзімі біткенін күтіңіз.",
        "Запрашиваю код устройства…" => "Құрылғы коды сұралуда…",
        "Device Flow не стартовал" => "Device Flow іске қосылмады",
        "Введите код" => "Кодты енгізіңіз",
        "Вход через устройство не завершился" => "Құрылғы арқылы кіру аяқталмады",
        "Запросите новый код." => "Жаңа код сұраңыз.",
        "Нужен вход" => "Кіру қажет",
        "Код устройства истёк. Нажмите «Войти через ya.ru/device» ещё раз." => "Құрылғы кодының мерзімі бітті. «ya.ru/device арқылы кіру» батырмасын қайта басыңыз.",
        "Не удалось войти" => "Кіру мүмкін болмады",
        "Жду загрузку коллекции…" => "Коллекция жүктелуін күтуде…",
        "Собираю discovery mix из серверных похожих треков" => "Серверлік ұқсас тректерден discovery mix құрастырылуда",
        "Загружаю" => "Жүктелуде",
        "Убираю дизлайк" => "Дизлайк алынуда",
        "Не нравится — переключаю" => "Ұнамады — ауыстырылуда",
        "Авто использует плавную сцену на GPU и статичный фон при программном рендеринге. Баланс — до 30 fps, Минимум — приглушённое движение до 6 fps для работы, Полные — до 60 fps, Эконом — без движения. На паузе Волна всегда статична. Сейчас:" => "Auto GPU-да жұмсақ сценаны, ал бағдарламалық рендерингте статикалық фонды қолданады. Баланс — 30 fps дейін, Минимум — жұмыс үшін 6 fps дейін бәсең қозғалыс, Полные — 60 fps дейін, Эконом — қозғалыссыз. Үзілісте Толқын әрқашан статикалық. Қазір:",
        "Режимы визуала меняют и vapor-ауру, и фон: Vapor — базовый мягкий пар, Neon — шире и спокойнее, Cinema — компактнее и контрастнее, Mist — широкий медленный туман, Halo — собранное яркое кольцо. Реакция зависит от баса, середины, верхов и onset-пульса." => "Визуал режимдері vapor-аураны да, фонды да өзгертеді: Vapor — негізгі жұмсақ бу, Neon — кеңірек және тынышырақ, Cinema — ықшам әрі контрастты, Mist — кең баяу тұман, Halo — жинақы жарқыл сақина. Реакция басқа, орташа жиілікке, жоғары жиілікке және onset-пульсқа байланысты.",
        "Space/Ctrl+Space — пауза/плей · Ctrl+←/→ — трек · Ctrl+Shift+←/→ — ±15 секунд" => "Space/Ctrl+Space — үзіліс/ойнату · Ctrl+←/→ — трек · Ctrl+Shift+←/→ — ±15 секунд",
        "Ctrl+↑/↓ — громкость · Ctrl+M — без звука · Ctrl+Shift+S/R — перемешать/повтор" => "Ctrl+↑/↓ — дыбыс деңгейі · Ctrl+M — дыбыссыз · Ctrl+Shift+S/R — араластыру/қайталау",
        "{nav_modifier}+1…6 — разделы · {nav_modifier}+F — поиск · {nav_modifier}+K — команды · {nav_modifier}+L — лайк · {nav_modifier}+T — радио" => "{nav_modifier}+1…6 — бөлімдер · {nav_modifier}+F — іздеу · {nav_modifier}+K — командалар · {nav_modifier}+L — лайк · {nav_modifier}+T — радио",
        "Ctrl+Q — очередь · Ctrl+B — закладка · Ctrl+Tab — фильтр поиска · Ctrl+[ / ] — скорость · Enter/Ctrl+Enter/Shift+Enter — трек из списка" => "Ctrl+Q — кезек · Ctrl+B — бетбелгі · Ctrl+Tab — іздеу фильтрі · Ctrl+[ / ] — жылдамдық · Enter/Ctrl+Enter/Shift+Enter — тізімдегі трек",
        "Неофициальный клиент · Rust + GPUI Kit · без Chromium" => "Ресми емес клиент · Rust + GPUI Kit · Chromium-сіз",
        "Публичная open-source сборка для энтузиастов. Не является продуктом Яндекса, не аффилирована с ним и не одобрена им." => "Энтузиастерге арналған ашық open-source сборка. Яндекс өнімі емес, онымен байланысты емес және ол мақұлдамаған.",
        "Сервис, товарные знаки и контент принадлежат их правообладателям. Приложение распространяется as-is по MIT." => "Сервис, сауда белгілері мен контент правообладательлеріне тиесілі. Қолданба MIT бойынша as-is таратылады.",
        "Вопросы и ошибки: владелец проекта через GitHub Issues." => "Сұрақтар мен қателер: GitHub Issues арқылы жоба иесіне.",
        "В избранном" => "Таңдаулыларда",
        "В избранное" => "Таңдаулыларға",
        "Здесь пока нет треков" => "Мұнда әзірге тректер жоқ",
        "Ничего не найдено в этом списке" => "Бұл тізімде ештеңе табылмады",
        "Измените или очистите фильтр над списком." => "Тізім үстіндегі фильтрді өзгертіңіз немесе тазалаңыз.",
        "Популярные треки" => "Танымал тректер",
        "Похожие артисты" => "Ұқсас орындаушылар",
        "Переименовать" => "Атын өзгерту",
        "Удалить" => "Жою",
        "Описание" => "Сипаттама",
        "Публичный" => "Жария",
        "Приватный" => "Жеке",
        "Обложка" => "Мұқаба",
        "Убрать выбранные" => "Таңдалғандарды алып тастау",
        "Снять выбор" => "Таңдауды алу",
        "Закреплён" => "Бекітілген",
        "Добавить играющий" => "Ойналған тректі қосу",
        "Экспорт JSON/CSV/TXT" => "JSON/CSV/TXT экспорт",
        "Продолжить" => "Жалғастыру",
        "Моя полка" => "Менің сөрем",
        "Пока недостаточно данных" => "Әзірге деректер жеткіліксіз",
        "Книга/подкаст" => "Кітап/подкаст",
        "Станции пока не загружены" => "Станциялар әзірге жүктелмеді",
        "Проверьте сеть или откройте раздел ещё раз — список приходит из Rotor API." => "Желіні тексеріңіз немесе бөлімді қайта ашыңыз — тізім Rotor API-ден келеді.",
        "Подбираю…" => "Таңдап жатырмын…",
        "Бесконечное радио подстраивается под лайки, пропуски и завершённые прослушивания." => "Шексіз радио лайктарға, өткізіп жіберулерге және аяқталған тыңдауларға бейімделеді.",
        "Яндекс не вернул треки для этой волны" => "Яндекс бұл толқын үшін тректерді қайтармады",
        "Энергия" => "Энергия",
        "Спокойно" => "Тыныштық",
        "Счастье" => "Бақыт",
        "Электро" => "Электро",
        "Чарт Яндекс Музыки" => "Яндекс Музыка чарты",
        "Чарт ещё загружается" => "Чарт әлі жүктелуде",
        "Не удалось загрузить чарт" => "Чартты жүктеу мүмкін болмады",
        "В чарте пока нет доступных треков" => "Чартта әзірге қолжетімді тректер жоқ",
        "Главная" => "Басты бет",
        "Пока нет данных. Проверьте подключение." => "Әзірге деректер жоқ. Байланысты тексеріңіз.",
        "Музыка работает нестабильно" => "Музыка тұрақсыз жұмыс істеп тұр",
        "Пока часть функций ограничена, но совсем скоро мы зазвучим в полную силу!" => "Әзірге кейбір мүмкіндіктер шектеулі, бірақ жақын арада толық қуатпен жұмыс істейміз!",
        "Загружаю персональные рекомендации…" => "Жеке ұсыныстар жүктелуде…",
        "Загружаю серверные станции…" => "Серверлік станциялар жүктелуде…",
        "В этом списке нет доступных треков" => "Бұл тізімде қолжетімді тректер жоқ",
        "Загружаю библиотеку…" => "Музыка кітапханасы жүктелуде…",
        "Загружаю книги и подкасты…" => "Кітаптар мен подкастар жүктелуде…",
        "Продолжить слушать" => "Тыңдауды жалғастыру",
        "Библиотека пока пуста" => "Кітапхана әзірге бос",
        "Не удалось загрузить библиотеку" => "Кітапхананы жүктеу мүмкін болмады",
        "Моя музыка временно не ответила — повторяю загрузку" => "Менің музыкам уақытша жауап бермеді — жүктеу қайталанып жатыр",
        "персональное радио" => "жеке радио",
        "серверные похожие треки" => "серверлік ұқсас тректер",
        "ПЕРСОНАЛЬНЫЙ МИКС" => "ЖЕКЕ МИКС",
        "Нет данных" => "Деректер жоқ",
        "АРТИСТ" => "ОРЫНДАУШЫ",
        "ПЛЕЙЛИСТ" => "ПЛЕЙЛИСТ",
        "Похожие треки" => "Ұқсас тректер",
        "Загружаю текст…" => "Мәтін жүктелуде…",
        "Создать плейлист" => "Плейлист жасау",
        "Импортировать JSON/CSV/TXT" => "JSON/CSV/TXT импорттау",
        "Аудиокниги" => "Аудиокітаптар",
        "Ищу по трекам, альбомам, книгам и плейлистам…" => "Тректер, альбомдар, кітаптар және плейлисттер бойынша ізделуде…",
        "Загружаю содержимое…" => "Мазмұн жүктелуде…",
        "Главы и выпуски" => "Тараулар мен шығарылымдар",
        "Книги и подкасты" => "Кітаптар мен подкасттар",
        "Настроить Мою волну" => "Менің толқынымды баптау",
        "Сбросить волну" => "Толқынды қалпына келтіру",
        "По характеру" => "Сипаты бойынша",
        "Под настроение" => "Көңіл-күйге сай",
        "По языку" => "Тілі бойынша",
        "Любимое" => "Сүйікті",
        "Любимые исполнители" => "Сүйікті орындаушылар",
        "Любимые альбомы" => "Сүйікті альбомдар",
        "Подкасты и книги" => "Подкасттар мен кітаптар",
        "Незнакомое" => "Бейтаныс",
        "Популярное" => "Танымал",
        "Бодрое" => "Сергек",
        "Весёлое" => "Көңілді",
        "Спокойное" => "Тыныш",
        "Грустное" => "Мұңлы",
        "Просыпаться" => "Ояну",
        "В дороге" => "Жолда",
        "Работа" => "Жұмыс",
        "Тренировка" => "Жаттығу",
        "Засыпать" => "Уйықтау",
        "Войдите в аккаунт, чтобы открыть приложение" => "Қосымшаны ашу үшін аккаунтқа кіріңіз",
        "Яндекс Музыка доступна по мультиподписке Плюс" => "Яндекс Музыка Плюс мультижазылымы бойынша қолжетімді",
        "Лайкнутые треки и плейлисты появятся здесь." => "Ұнатылған тректер мен плейлисттер осында пайда болады.",
        "Подключить token" => "Token қосу",
        "Войти" => "Кіру",
        "Я" => "Мен",
        "−15 сек" => "−15 сек",
        "+ закладка" => "+ бетбелгі",
        "+15 сек" => "+15 сек",
        "−0.5 с" => "−0,5 с",
        "+0.5 с" => "+0,5 с",
        "Без Plus" => "Plus жоқ",
        "Возможности аккаунта" => "Аккаунт мүмкіндіктері",
        _ => return None,
    })
}

fn uzbek_text(russian: &str) -> Option<&'static str> {
    Some(match russian {
        "Перейти: Для вас" => "O‘tish: Siz uchun",
        "Перейти: Моя волна" => "O‘tish: Mening to‘lqinim",
        "Перейти: Моя коллекция" => "O‘tish: Kolleksiyam",
        "Перейти: Чарт" => "O‘tish: Chart",
        "Перейти: Настройки" => "O‘tish: Sozlamalar",
        "Перейти: Поиск" => "O‘tish: Qidiruv",
        "Показать очередь" => "Navbatni ko‘rsatish",
        "Открыть историю прослушивания" => "Tinglash tarixini ochish",
        "Открыть статистику прослушивания" => {
            "Tinglash statistikasini ochish"
        }
        "Мини-плеер" => "Mini-pleyer",
        "Сейчас играет" => "Hozir ijro etilmoqda",
        "Далее в очереди" => "Navbatdagisi",
        "В случайном порядке" => "Tasodifiy tartibda",
        "Текст песни" => "Qoshiq matni",
        "Читать полностью" => "To‘liq o‘qish",
        "Синхронный текст" => "Matnli musiqani yoqish",
        "Фокус-режим Волны" => "To‘lqin fokus rejimi",
        "Запустить волну" => "To‘lqinni ishga tushirish",
        "Пауза / воспроизведение" => "Pauza / ijro",
        "Следующий трек" => "Keyingi trek",
        "Предыдущий трек" => "Oldingi trek",
        "Лайк текущего трека" => "Joriy trekni yoqtirish",
        "Радио по треку" => "Trek radiosini ochish",
        "Перемешать" => "Aralashtirish",
        "Повтор" => "Takrorlash",
        "Добро пожаловать в YandexFast" => "YandexFast-ga xush kelibsiz",
        "Понятно, начать" => "Tushunarli, boshlash",
        "Понятно" => "Tushunarli",
        "Команда не найдена" => "Buyruq topilmadi",
        "Поиск" => "Qidiruv",
        "Моя волна" => "Mening to‘lqinim",
        "Станции" => "Stansiyalar",
        "Для вас" => "Siz uchun",
        "Для вас и Тренды" => "Siz uchun va trendlar",
        "Действие" => "Amal",
        "Трек" => "Trek",
        "Альбом" => "Albom",
        "Артист" => "Artist",
        "Коллекция" => "Terma",
        "Обзор" => "Umumiy",
        "Мои плейлисты" => "Pleylistlarim",
        "Показать все" => "Barchasini ko‘rsatish",
        "Моя коллекция" => "Mening kolleksiyam",
        "У вашей музыки есть цвет" => "Musiqangizda rang bor",
        "Подгружаю остальные треки…" => "Qo‘shimcha treklar yuklanmoqda…",
        "Чарт" => "Chart",
        "Настроить" => "Sozlash",
        "Настройки" => "Sozlamalar",
        "Плейлист" => "Pleylist",
        "Плейлисты" => "Pleylistlar",
        "Тренды" => "Trendlar",
        "Продолжить прослушивание" => "Tinglashni davom ettirish",
        "Мне нравится" => "Yoqadi",
        "Слушать Волну" => "To‘lqinni tinglash",
        "Открыть плейлист" => "Pleylistni ochish",
        "Умные коллекции" => "Aqlli kolleksiyalar",
        "Новые релизы" => "Yangi relizlar",
        "Популярные плейлисты" => "Ommabop pleylistlar",
        "Недавние запросы" => "So‘nggi so‘rovlar",
        "Ничего не найдено" => "Hech narsa topilmadi",
        "Все" => "Barchasi",
        "Треки" => "Treklar",
        "Альбомы" => "Albomlar",
        "Артисты" => "Ijrochilar",
        "Книги/подкасты" => "Kitoblar/podkastlar",
        "Подкасты" => "Podkastlar",
        "История" => "Tarix",
        "недавнее прослушивание" => "yaqinda tinglanganlar",
        "Статистика" => "Statistika",
        "Моя музыка" => "Mening musiqam",
        "Слушать" => "Tinglash",
        "Сегодня" => "Bugun",
        "Вчера" => "Kecha",
        "На этой неделе" => "Shu haftada",
        "Раньше" => "Avval",
        "История прослушивания" => "Tinglash tarixi",
        "Локальная статистика" => "Mahalliy statistika",
        "Динамика по дням" => "Kunlar kesimida",
        "Топ артистов" => "Top ijrochilar",
        "Топ треков" => "Top treklar",
        "Настроения и жанры" => "Kayfiyat va janrlar",
        "Сейчас ничего не играет" => "Hozir hech narsa ijro etilmayapti",
        "Текст" => "Matn",
        "Закрыть" => "Yopish",
        "Очередь" => "Navbat",
        "Очередь пуста" => "Navbat bo‘sh",
        "Язык интерфейса" => "Interfeys tili",
        "Интерфейс" => "Interfeys",
        "Светлая тема" => "Yorug‘ tema",
        "Компактная панель" => "Ixcham panel",
        "Компактные треки" => "Ixcham treklar",
        "Подсказки клавиш" => "Klavish ko‘rsatmalari",
        "Волна в плеере" => "Pleyer to‘lqini",
        "Настройки звука" => "Ovoz sozlamalari",
        "Оптимальное использует сбалансированный поток; Превосходное — FLAC/FLAC-MP4, когда Яндекс его отдаёт." => "Optimal rejim muvozanatli oqimdan foydalanadi; Ajoyib rejim Yandex taqdim etsa FLAC/FLAC-MP4 ishlatadi.",
        "уровень" => "daraja",
        "Включить эквалайзер" => "Ekvalayzerni yoqish",
        "По умолчанию" => "Sukut bo‘yicha",
        "Своя настройка" => "O‘zining sozlamasi",
        "Классическая музыка" => "Klassik musiqa",
        "Клубная музыка" => "Klub musiqasi",
        "Танцевальная музыка" => "Raqsbop musiqa",
        "Усиление НЧ" => "QCh kuchayishi",
        "Усиление НЧ и ВЧ" => "Yuqori va quyi chastotalarni kuchaytirish",
        "Усиление ВЧ" => "Yuqori chastotalarni kuchaytirish",
        "Колонки ноутбука" => "Noutbuk karnaylari",
        "Большой зал" => "Katta zal",
        "Концерт" => "Konsert",
        "Вечеринка" => "Bazm",
        "Поп" => "Pop",
        "Регги" => "Reggi",
        "Рок" => "Rok",
        "Ска" => "Yuk",
        "Мягкое звучание" => "Yumshoq ovoz",
        "Софт-рок" => "Qattiq-rok",
        "Техно" => "Texno",
        "Выключить эквалайзер" => "Ekvalayzerni faolsizlantirish",
        "Выключить звук" => "Tovushni o‘chirish",
        "Включить звук" => "Tovushni yoqish",
        "Превосходное" => "Ajoyib",
        "Оптимальное" => "Optimal",
        "Экономичное" => "Tejamkor",
        "Музыка в lossless и других высококачественных форматах для быстрого интернета и хорошей акустики" => "Musiqa lossless va boshqa yuqori sifatli formatlar ijrosi yuqori tezlikdagi internet va yaxshi akustika uchun mo‘ljallangan",
        "Сбалансированный звук для большинства устройств" => "Aksariyat qurilmalar uchun esa, o‘rta muvozanatli tovush",
        "Стабильное звучание при медленном интернете" => "Sekin internetda ham barqaror ijro",
        "Качество потока" => "Oqim sifati",
        "Анимации" => "Animatsiyalar",
        "Авто" => "Avto",
        "Полные" => "To‘liq",
        "Баланс" => "Balans",
        "Минимум" => "Minimal",
        "Эконом" => "Tejamkor",
        "Воспроизведение" => "Ijro",
        "Эквалайзер" => "Ekvalayzer",
        "Ровный" => "Tekis",
        "Бас" => "Bas",
        "Вокал" => "Vokal",
        "Верх" => "Yuqori chastota",
        "Плавный переход" => "Yumshoq o‘tish",
        "Длительность crossfade" => "Crossfade davomiyligi",
        "Prefetch аудио" => "Audio prefetch",
        "Выкл" => "O‘chiq",
        "Быстрый" => "Tezkor",
        "Аудиоустройство" => "Audio qurilma",
        "Системное" => "Tizimli",
        "Без таймера" => "Taymersiz",
        "После трека" => "Trekdan keyin",
        "Хранение и приватность" => "Saqlash va maxfiylik",
        "Ничего не играет" => "Hech narsa ijro etilmayapti",
        "Выбери трек, станцию или Волну" => {
            "Trek, stansiya yoki To‘lqin tanlang"
        }
        "Серверные Rotor-станции Яндекса с живыми обложками. Выбор карточки сразу запускает её волну." => "Jonli muqovali Yandex Rotor server stansiyalari. Karta tanlansa, to‘lqin darhol ishga tushadi.",
        "По настроению" => "Kayfiyat bo‘yicha",
        "По жанру" => "Janr bo‘yicha",
        "По активности" => "Faoliyat bo‘yicha",
        "Настроение" => "Kayfiyat",
        "Жанр" => "Janr",
        "Активность" => "Faoliyat",
        "Станция" => "Stansiya",
        "Навигация, команды, onboarding, основные настройки, контекстные меню, tray и подсказки переведены; часть detail-страниц, серверные данные и технические сообщения остаются на русском." => "Navigatsiya, buyruqlar, onboarding, asosiy sozlamalar, kontekst menyulari, tray va ko‘rsatmalar tarjima qilingan; detail-sahifalarning bir qismi, server ma’lumotlari va texnik xabarlar rus tilida qoladi.",
        "Порядок боковой панели" => "Yon panel tartibi",
        "Стрелки меняют порядок основных разделов; настройка сохраняется локально." => "Strelkalar asosiy bo‘limlar tartibini o‘zgartiradi; sozlama lokal saqlanadi.",
        "Компактные режимы убирают лишние обложки и вторую строку, чтобы в окне помещалось больше музыки." => "Ixcham rejimlar ortiqcha muqovalar va ikkinchi qatorni yashirib, oynaga ko‘proq musiqa sig‘diradi.",
        "HQ / быстро" => "HQ / tez",
        "Интенсивность фона Волны" => "To‘lqin fonining intensivligi",
        "Уведомления смены трека" => "Trek almashinuvi bildirishnomalari",
        "Точная подсветка слов" => "So‘zlarni aniq belgilash",
        "Настройки: анимации и визуал" => "Sozlamalar: animatsiyalar va vizual",
        "Настройки: звук и устройство" => "Sozlamalar: ovoz va qurilma",
        "Настройки: кэш и приватность" => "Sozlamalar: kesh va maxfiylik",
        "Таймер сна 30 минут" => "Uyku taymeri 30 daqiqa",
        "Выключить таймер сна" => "Uyku taymerini o‘chirish",
        "Выберите трек для mini player" => "Mini-pleyer uchun trek tanlang",
        "Развернуть окно" => "Oynani tiklash",
        "Быстрый старт: запустите Мою волну, зажмите Cmd/Ctrl для подсказок, откройте Cmd/Ctrl+K для команд, а в книгах используйте ±15 секунд, скорость и закладки." => "Tezkor boshlash: Mening to‘lqinimni ishga tushiring, ko‘rsatmalar uchun Cmd/Ctrl ni bosib turing, buyruqlar uchun Cmd/Ctrl+K ni oching, kitoblarda esa ±15 soniya, tezlik va xatcho‘plardan foydalaning.",
        "Волна показывает karaoke-строки, фон подстраивается под обложку, а в библиотеке есть локальная история и статистика. Скачивания треков нет — только стриминг." => "To‘lqin karaoke qatorlarini ko‘rsatadi, fon muqovaga moslashadi, kutubxonada esa mahalliy tarix va statistika bor. Treklarni yuklab olish yo‘q — faqat striming.",
        "Часто слушаемое" => "Tez-tez tinglanadigan",
        "Ваши самые повторяемые треки" => "Eng ko‘p qayta tinglangan treklaringiz",
        "Забытые любимые" => "Unutilgan sevimlilar",
        "Лайкнутые треки, которые давно не звучали" => "Yaqinda ijro etilmagan yoqqan treklar",
        "Вернуться к старому" => "Eskilarga qaytish",
        "Треки из истории недели назад и раньше" => "Bir hafta oldin va undan avval tinglangan treklar",
        "Короткий фокус" => "Qisqa fokus",
        "Компактные треки для рабочего ритма" => "Ish ritmi uchun ixcham treklar",
        "Для вас и тренды" => "Siz uchun va trendlar",
        "Discovery mix" => "Discovery mix",
        "Давно не слушали" => "Yaqinda tinglanmagan",
        "Собираем для вас" => "Siz uchun yig‘ilmoqda",
        "Новое у любимых артистов" => "Sevimli ijrochilardan yangiliklar",
        "Чарт прямо сейчас" => "Hozirgi chart",
        "Волна энергии" => "Energiya to‘lqini",
        "Волна спокойствия" => "Tinchlik to‘lqini",
        "Волна счастья" => "Baxt to‘lqini",
        "Электронная волна" => "Elektron to‘lqin",
        "Настроить волну" => "To‘lqinni sozlash",
        "ПЕРСОНАЛЬНАЯ СТАНЦИЯ" => "SHAXSIY STANSIYA",
        "Запустите трек, станцию или Волну — следующие композиции появятся здесь. Через правый клик можно добавлять треки следующими или в конец очереди." => "Trek, stansiya yoki To‘lqinni ishga tushiring — keyingi qo‘shiqlar shu yerda paydo bo‘ladi. O‘ng tugma orqali treklarni keyingi yoki navbat oxiriga qo‘shish mumkin.",
        "короткое overlap-смешивание при смене треков" => "treklar almashinuvida qisqa overlap aralashuvi",
        "native notification при переходе на новый трек" => "yangi trek boshlanganda tizim bildirishnomasi",
        "opt-in LRCLIB: отправляет название, исполнителя, альбом и длительность трека" => "opt-in LRCLIB: trek nomi, ijrochi, albom va davomiyligini yuboradi",
        "15 мин" => "15 daqiqa",
        "30 мин" => "30 daqiqa",
        "60 мин" => "60 daqiqa",
        "Очистка не трогает токен, настройки, закладки и прогресс глав; аудиофайлы не удаляются, потому что клиент их не сохраняет." => "Tozalash token, sozlamalar, xatcho‘plar va boblar progressiga tegmaydi; audio fayllar o‘chirilmaydi, chunki mijoz ularni saqlamaydi.",
        "Играть следующим" => "Keyingi navbatda ijro",
        "Добавить в конец очереди" => "Navbat oxiriga qo‘shish",
        "Убрать лайк" => "Laykni olib tashlash",
        "Лайк" => "Layk",
        "Открыть альбом" => "Albomni ochish",
        "Исполнитель" => "Ijrochi",
        "Открыть исполнителя" => "Ijrochini ochish",
        "Копировать название и исполнителя" => "Nom va ijrochini nusxalash",
        "Поделиться — копировать ссылку" => "Ulashish — havolani nusxalash",
        "Открыть в браузере" => "Brauzerda ochish",
        "Открепить" => "Qadashdan chiqarish",
        "Закрепить" => "Qadash",
        "Радио по исполнителю" => "Ijrochi radioni",
        "Включить перемешивание" => "Aralashtirishni yoqish",
        "Выключить перемешивание" => "Aralashtirishni o‘chirish",
        "Включить повтор очереди" => "Navbatni takrorlashni yoqish",
        "Повторять один трек" => "Bitta trekni takrorlash",
        "Выключить повтор" => "Takrorlashni o‘chirish",
        "Назад на 15 секунд" => "15 soniya orqaga",
        "Вперёд на 15 секунд" => "15 soniya oldinga",
        "Радио по текущему треку" => "Joriy trek radioni",
        "Убрать дизлайк" => "Dislaykni olib tashlash",
        "Не нравится" => "Yoqmaydi",
        "Громкость ниже" => "Ovozni kamaytirish",
        "Громкость выше" => "Ovozni oshirish",
        "Настройки аккаунта" => "Hisob sozlamalari",
        "Скопировать диагностику" => "Diagnostikani nusxalash",
        "Открыть аккаунт в браузере" => "Hisobni brauzerda ochish",
        "Выйти" => "Chiqish",
        "В плейлист" => "Pleylistga",
        "Яндекс Музыка без Chromium" => "Chromiumsiz Yandex Music",
        "Войдите через официальный OAuth Device Flow или вставьте готовый OAuth token." => "Rasmiy OAuth Device Flow orqali kiring yoki tayyor OAuth tokenni kiriting.",
        "Независимая open-source сборка для энтузиастов; не аффилирована с Яндексом." => "Havaskorlar uchun mustaqil open-source yig‘ma; Yandex bilan bog‘lanmagan.",
        "Подключить" => "Ulanish",
        "Войти через ya.ru/device" => "ya.ru/device orqali kirish",
        "Код подтверждения" => "Tasdiqlash kodi",
        "OAuth-токен Яндекс Музыки" => "Yandex Music OAuth tokeni",
        "Трек, альбом, исполнитель" => "Trek, albom, ijrochi",
        "Действие, трек, плейлист, настройка… · Ctrl+N/P" => "Amal, trek, pleylist, sozlama… · Ctrl+N/P",
        "Название плейлиста" => "Pleylist nomi",
        "Новое название" => "Yangi nom",
        "Описание плейлиста" => "Pleylist tavsifi",
        "Путь к PNG/JPEG обложке" => "PNG/JPEG muqova yo‘li",
        "Путь к JSON/CSV/TXT плейлиста" => "JSON/CSV/TXT pleylist yo‘li",
        "Поиск в списке треков" => "Treklar ro‘yxatida qidirish",
        "Фильтр коллекции" => "Kolleksiya filtri",
        "Открыть папку кеша" => "Kesh papkasini ochish",
        "Очистить обложки" => "Muqovalarni tozalash",
        "Очистить историю" => "Tarixni tozalash",
        "Обновления" => "Yangilanishlar",
        "Проверить" => "Tekshirish",
        "Автообновление" => "Avtoyangilash",
        "Перезапустить" => "Qayta ishga tushirish",
        "При включённом автообновлении приложение само проверяет GitHub Releases, скачивает сборку для текущей платформы, проверяет SHA-256 и устанавливает обновление." => "Avtoyangilash yoqilganda ilova GitHub Releases-ni tekshirib, joriy platforma uchun yig‘mani yuklab oladi, SHA-256-ni tekshiradi va yangilanishni o‘rnatadi.",
        "Что нового и диагностика" => "Yangiliklar va diagnostika",
        "Что нового" => "Yangiliklar",
        "Сообщить о проблеме" => "Muammo haqida xabar berish",
        "Отладочная панель: вкл" => "Nosozlik paneli: yoqilgan",
        "Отладочная панель" => "Nosozlik paneli",
        "Отчёт содержит только версию, ОС, аудио-backend, размер кеша и состояние обновлений — токен и личные данные в него не попадают." => "Hisobotda faqat versiya, OS, audio-backend, kesh hajmi va yangilanish holati bo‘ladi — token va shaxsiy ma’lumotlar kirmaydi.",
        "Авторизация" => "Avtorizatsiya",
        "Токен хранится локально в ~/.config/yandexfast/token с правами 600." => "Token ~/.config/yandexfast/token ichida 600 huquqlari bilan mahalliy saqlanadi.",
        "Войти через устройство" => "Qurilma orqali kirish",
        "Горячие клавиши" => "Tezkor tugmalar",
        "О приложении" => "Ilova haqida",
        "Открыть GitHub Issues" => "GitHub Issues-ni ochish",
        "Скорость" => "Tezlik",
        "HQ MP3 стартует быстрее; Lossless использует FLAC/FLAC-MP4, когда Яндекс его отдаёт." => "HQ MP3 tezroq ishga tushadi; Yandex berganda Lossless FLAC/FLAC-MP4 ishlatadi.",
        "При выборе текущий трек перезапускается с той же позиции. Если устройство пропадает во время воспроизведения, плеер сначала сам пробует fallback на другое доступное устройство." => "Tanlanganda joriy trek xuddi shu pozitsiyadan qayta ishga tushadi. Qurilma ijro paytida yo‘qolsa, pleyer avval boshqa mavjud qurilmaga fallback qiladi.",
        "За последние 15 секунд громкость плавно уходит в ноль; режим «После трека» специально отключает crossfade-переход на следующий трек." => "Oxirgi 15 soniyada ovoz asta-sekin nolga tushadi; «Trekdan keyin» rejimi keyingi trekka crossfade o‘tishni ataylab o‘chiradi.",
        "Вставьте OAuth-токен или используйте вход через устройство" => "OAuth tokenni kiriting yoki qurilma orqali kiring",
        "Пауза или воспроизведение" => "Pauza yoki ijro",
        "Переместить в очереди выше" => "Navbatda yuqoriga surish",
        "Переместить в очереди ниже" => "Navbatda pastga surish",
        "Переместить выше" => "Yuqoriga surish",
        "Переместить ниже" => "Pastga surish",
        "Убрать из плейлиста" => "Pleylistdan olib tashlash",
        "Назад" => "Orqaga",
        "Вперёд" => "Oldinga",
        "Перемотка трека" => "Trekni aylantirish",
        "Раздел выше" => "Bo‘lim yuqoriga",
        "Раздел ниже" => "Bo‘lim pastga",
        "Развернуть сейчас играет" => "Hozir ijroda ekranini ochish",
        "Дополнительные кнопки плеера" => "Pleyerning qo‘shimcha tugmalari",
        "Действия с треком" => "Trek amallari",
        "Контекстное меню" => "Kontekst menyusi",
        "Готов" => "Tayyor",
        "Проверяю токен…" => "Token tekshirilmoqda…",
        "Код устройства уже активен. Введите его или дождитесь истечения." => "Qurilma kodi allaqachon faol. Uni kiriting yoki muddati tugashini kuting.",
        "Запрашиваю код устройства…" => "Qurilma kodi so‘ralmoqda…",
        "Device Flow не стартовал" => "Device Flow ishga tushmadi",
        "Введите код" => "Kodni kiriting",
        "Вход через устройство не завершился" => "Qurilma orqali kirish yakunlanmadi",
        "Запросите новый код." => "Yangi kod so‘rang.",
        "Нужен вход" => "Kirish kerak",
        "Код устройства истёк. Нажмите «Войти через ya.ru/device» ещё раз." => "Qurilma kodi muddati tugadi. «ya.ru/device orqali kirish» tugmasini yana bosing.",
        "Не удалось войти" => "Kirib bo‘lmadi",
        "Жду загрузку коллекции…" => "Kolleksiya yuklanishini kutmoqda…",
        "Собираю discovery mix из серверных похожих треков" => "Serverdagi o‘xshash treklardan discovery mix yig‘ilmoqda",
        "Загружаю" => "Yuklanmoqda",
        "Убираю дизлайк" => "Dislayk olinmoqda",
        "Не нравится — переключаю" => "Yoqmaydi — almashtirilmoqda",
        "Авто использует плавную сцену на GPU и статичный фон при программном рендеринге. Баланс — до 30 fps, Минимум — приглушённое движение до 6 fps для работы, Полные — до 60 fps, Эконом — без движения. На паузе Волна всегда статична. Сейчас:" => "Auto GPU-da silliq sahnadan, dasturiy renderingda esa statik fondan foydalanadi. Balans — 30 fps gacha, Minimal — ish uchun 6 fps gacha susaytirilgan harakat, To‘liq — 60 fps gacha, Ekonom — harakatsiz. Pauzada To‘lqin har doim statik. Hozir:",
        "Режимы визуала меняют и vapor-ауру, и фон: Vapor — базовый мягкий пар, Neon — шире и спокойнее, Cinema — компактнее и контрастнее, Mist — широкий медленный туман, Halo — собранное яркое кольцо. Реакция зависит от баса, середины, верхов и onset-пульса." => "Vizual rejimlar vapor-aura va fonni o‘zgartiradi: Vapor — asosiy yumshoq bug‘, Neon — kengroq va tinchroq, Cinema — ixchamroq va kontrastroq, Mist — keng sekin tuman, Halo — ixcham yorug‘ halqa. Reaksiya bas, o‘rta va yuqori chastotalar hamda onset-pulsga bog‘liq.",
        "Space/Ctrl+Space — пауза/плей · Ctrl+←/→ — трек · Ctrl+Shift+←/→ — ±15 секунд" => "Space/Ctrl+Space — pauza/ijro · Ctrl+←/→ — trek · Ctrl+Shift+←/→ — ±15 soniya",
        "Ctrl+↑/↓ — громкость · Ctrl+M — без звука · Ctrl+Shift+S/R — перемешать/повтор" => "Ctrl+↑/↓ — ovoz · Ctrl+M — ovozsiz · Ctrl+Shift+S/R — aralashtirish/takrorlash",
        "{nav_modifier}+1…6 — разделы · {nav_modifier}+F — поиск · {nav_modifier}+K — команды · {nav_modifier}+L — лайк · {nav_modifier}+T — радио" => "{nav_modifier}+1…6 — bo‘limlar · {nav_modifier}+F — qidiruv · {nav_modifier}+K — buyruqlar · {nav_modifier}+L — layk · {nav_modifier}+T — radio",
        "Ctrl+Q — очередь · Ctrl+B — закладка · Ctrl+Tab — фильтр поиска · Ctrl+[ / ] — скорость · Enter/Ctrl+Enter/Shift+Enter — трек из списка" => "Ctrl+Q — navbat · Ctrl+B — xatcho‘p · Ctrl+Tab — qidiruv filtri · Ctrl+[ / ] — tezlik · Enter/Ctrl+Enter/Shift+Enter — ro‘yxatdagi trek",
        "Неофициальный клиент · Rust + GPUI Kit · без Chromium" => "Norasmiy mijoz · Rust + GPUI Kit · Chromiumsiz",
        "Публичная open-source сборка для энтузиастов. Не является продуктом Яндекса, не аффилирована с ним и не одобрена им." => "Havaskorlar uchun ommaviy open-source yig‘ma. Yandex mahsuloti emas, unga bog‘lanmagan va u tomonidan maqullanmagan.",
        "Сервис, товарные знаки и контент принадлежат их правообладателям. Приложение распространяется as-is по MIT." => "Xizmat, savdo belgilari va kontent huquq egalariga tegishli. Ilova MIT bo‘yicha as-is tarqatiladi.",
        "Вопросы и ошибки: владелец проекта через GitHub Issues." => "Savollar va xatolar: GitHub Issues orqali loyiha egasiga.",
        "В избранном" => "Tanlanganlarda",
        "В избранное" => "Tanlanganlarga",
        "Здесь пока нет треков" => "Bu yerda hozircha treklar yo‘q",
        "Ничего не найдено в этом списке" => "Bu ro‘yxatda hech narsa topilmadi",
        "Измените или очистите фильтр над списком." => "Ro‘yxat ustidagi filtrni o‘zgartiring yoki tozalang.",
        "Популярные треки" => "Ommabop treklar",
        "Похожие артисты" => "O‘xshash ijrochilar",
        "Переименовать" => "Nomini o‘zgartirish",
        "Удалить" => "O‘chirish",
        "Описание" => "Tavsif",
        "Публичный" => "Ommaviy",
        "Приватный" => "Shaxsiy",
        "Обложка" => "Muqova",
        "Убрать выбранные" => "Tanlanganlarni olib tashlash",
        "Снять выбор" => "Tanlovni bekor qilish",
        "Закреплён" => "Qadab qo‘yilgan",
        "Добавить играющий" => "Ijroda bo‘lgan trekni qo‘shish",
        "Экспорт JSON/CSV/TXT" => "JSON/CSV/TXT eksport",
        "Продолжить" => "Davom ettirish",
        "Моя полка" => "Mening javonim",
        "Пока недостаточно данных" => "Hozircha ma’lumot yetarli emas",
        "Книга/подкаст" => "Kitob/podkast",
        "Станции пока не загружены" => "Stansiyalar hozircha yuklanmadi",
        "Проверьте сеть или откройте раздел ещё раз — список приходит из Rotor API." => "Tarmoqni tekshiring yoki bo‘limni qayta oching — ro‘yxat Rotor API’dan keladi.",
        "Подбираю…" => "Tanlanmoqda…",
        "Бесконечное радио подстраивается под лайки, пропуски и завершённые прослушивания." => "Cheksiz radio yoqtirishlar, o‘tkazib yuborishlar va tugatilgan tinglashlarga moslashadi.",
        "Яндекс не вернул треки для этой волны" => "Yandex bu to‘lqin uchun trek qaytarmadi",
        "Энергия" => "Energiya",
        "Спокойно" => "Xotirjam",
        "Счастье" => "Baxt",
        "Электро" => "Elektron",
        "Чарт Яндекс Музыки" => "Yandex Music charti",
        "Чарт ещё загружается" => "Chart hali yuklanmoqda",
        "Не удалось загрузить чарт" => "Chartni yuklab bo‘lmadi",
        "В чарте пока нет доступных треков" => "Chartda hozircha mavjud treklar yo‘q",
        "Главная" => "Bosh sahifa",
        "Пока нет данных. Проверьте подключение." => "Hozircha ma’lumot yo‘q. Ulanishni tekshiring.",
        "Музыка работает нестабильно" => "Musiqa barqaror ishlamayapti",
        "Пока часть функций ограничена, но совсем скоро мы зазвучим в полную силу!" => "Hozircha ayrim funksiyalar cheklangan, lekin tez orada to‘liq quvvatda ishlaymiz!",
        "Загружаю персональные рекомендации…" => "Shaxsiy tavsiyalar yuklanmoqda…",
        "Загружаю серверные станции…" => "Server stansiyalari yuklanmoqda…",
        "В этом списке нет доступных треков" => "Bu ro‘yxatda mavjud treklar yo‘q",
        "Загружаю библиотеку…" => "Musiqa kutubxonasi yuklanmoqda…",
        "Загружаю книги и подкасты…" => "Kitob va podkastlar yuklanmoqda…",
        "Продолжить слушать" => "Tinglashda davom etish",
        "Библиотека пока пуста" => "Kutubxona hozircha bo‘sh",
        "Не удалось загрузить библиотеку" => "Kutubxonani yuklab bo‘lmadi",
        "Моя музыка временно не ответила — повторяю загрузку" => "Mening musiqam vaqtincha javob bermadi — yuklash takrorlanmoqda",
        "персональное радио" => "shaxsiy radio",
        "серверные похожие треки" => "serverdagi o‘xshash treklar",
        "ПЕРСОНАЛЬНЫЙ МИКС" => "SHAXSIY MIKS",
        "Нет данных" => "Ma’lumot yo‘q",
        "АРТИСТ" => "IJROCHI",
        "ПЛЕЙЛИСТ" => "PLEYLIST",
        "Похожие треки" => "O‘xshash treklar",
        "Загружаю текст…" => "Matn yuklanmoqda…",
        "Создать плейлист" => "Pleylist yaratish",
        "Импортировать JSON/CSV/TXT" => "JSON/CSV/TXT import qilish",
        "Аудиокниги" => "Audiokitoblar",
        "Ищу по трекам, альбомам, книгам и плейлистам…" => "Treklar, albomlar, kitoblar va pleylistlar bo‘yicha qidirilmoqda…",
        "Загружаю содержимое…" => "Kontent yuklanmoqda…",
        "Главы и выпуски" => "Boblar va chiqarilishlar",
        "Книги и подкасты" => "Kitoblar va podkastlar",
        "Настроить Мою волну" => "Mening toʻlqinimni sozlash",
        "Сбросить волну" => "To‘lqinni tiklash",
        "По характеру" => "Xarakteri bo‘yicha",
        "Под настроение" => "Kayfiyatga ko‘ra",
        "По языку" => "Til bo‘yicha",
        "Любимое" => "Sevimli",
        "Любимые исполнители" => "Sevimli ijrochilar",
        "Любимые альбомы" => "Sevimli albomlar",
        "Подкасты и книги" => "Podkastlar va kitoblar",
        "Незнакомое" => "Notanish",
        "Популярное" => "Ommabop",
        "Бодрое" => "Baquvvat",
        "Весёлое" => "Quvnoq",
        "Спокойное" => "Tinch",
        "Грустное" => "G‘amgin",
        "Просыпаться" => "Uyg‘onish",
        "В дороге" => "Yo‘lda",
        "Работа" => "Ish",
        "Тренировка" => "Mashg‘ulot",
        "Засыпать" => "Uxlash",
        "Войдите в аккаунт, чтобы открыть приложение" => "Ilovani ochish uchun hisobingizga kiring",
        "Яндекс Музыка доступна по мультиподписке Плюс" => "Yandex Music Plus multi-obunasi orqali mavjud",
        "Лайкнутые треки и плейлисты появятся здесь." => "Yoqtirilgan treklar va pleylistlar shu yerda paydo bo‘ladi.",
        "Подключить token" => "Token ulash",
        "Войти" => "Kirish",
        "Я" => "Men",
        "−15 сек" => "−15 soniya",
        "+ закладка" => "+ xatcho‘p",
        "+15 сек" => "+15 soniya",
        "−0.5 с" => "−0,5 s",
        "+0.5 с" => "+0,5 s",
        "Без Plus" => "Plus yo‘q",
        "Возможности аккаунта" => "Akkaunt imkoniyatlari",
        _ => return None,
    })
}

#[derive(Clone, Serialize, Deserialize)]
struct AppSettings {
    lossless: bool,
    #[serde(default)]
    efficient: bool,
    volume: f32,
    #[serde(default)]
    animation_quality: AnimationQuality,
    #[serde(default)]
    animation_style: AnimationStyle,
    #[serde(default = "default_playback_speed")]
    playback_speed: f32,
    #[serde(default)]
    eq_preset: EqPreset,
    #[serde(default = "default_eq_bands")]
    eq_bands_db: [f32; 10],
    #[serde(default = "default_eq_preamp")]
    eq_preamp: f32,
    #[serde(default = "default_eq_bands")]
    eq_custom_bands_db: [f32; 10],
    #[serde(default = "default_eq_preamp")]
    eq_custom_preamp: f32,
    #[serde(default)]
    eq_enabled: bool,
    #[serde(default = "default_crossfade_enabled")]
    crossfade_enabled: bool,
    #[serde(default = "default_crossfade_seconds")]
    crossfade_seconds: f32,
    #[serde(default)]
    prefetch_mode: PrefetchMode,
    #[serde(default = "default_background_intensity")]
    background_intensity: f32,
    #[serde(default = "default_sidebar_order")]
    sidebar_order: Vec<String>,
    #[serde(default)]
    pinned_playlists: Vec<String>,
    #[serde(default)]
    pinned_albums: Vec<String>,
    #[serde(default)]
    pinned_artists: Vec<String>,
    #[serde(default)]
    library_sort: LibrarySort,
    #[serde(default)]
    last_changelog_version: String,
    #[serde(default)]
    onboarding_seen: bool,
    #[serde(default)]
    interface_language: String,
    #[serde(default)]
    english_ui: bool,
    #[serde(default)]
    light_theme: bool,
    #[serde(default)]
    debug_overlay: bool,
    #[serde(default)]
    output_device: Option<String>,
    #[serde(default)]
    mini_player: bool,
    #[serde(default)]
    mini_player_expanded: bool,
    #[serde(default)]
    compact_sidebar: bool,
    #[serde(default)]
    sidebar_collapsed: bool,
    #[serde(default)]
    compact_tracklist: bool,
    #[serde(default = "default_true")]
    shortcut_hints: bool,
    #[serde(default)]
    player_bar_visual: PlayerBarVisual,
    #[serde(default)]
    lyrics_large_mode: bool,
    #[serde(default)]
    word_synced_lyrics: bool,
    #[serde(default)]
    lyrics_offsets: HashMap<String, f64>,
    #[serde(default = "default_true")]
    track_notifications: bool,
    #[serde(default = "default_true")]
    auto_update: bool,
    #[serde(default)]
    window_width: f32,
    #[serde(default)]
    window_height: f32,
}

fn default_eq_bands() -> [f32; 10] {
    [0.0; 10]
}

fn default_eq_preamp() -> f32 {
    1.0
}

fn default_playback_speed() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

fn default_crossfade_enabled() -> bool {
    true
}

fn default_crossfade_seconds() -> f32 {
    0.7
}

fn default_background_intensity() -> f32 {
    1.0
}

fn default_sidebar_order() -> Vec<String> {
    ["search", "wave", "home", "nonmusic", "library"]
        .iter()
        .map(|key| (*key).to_string())
        .collect()
}

fn normalized_sidebar_order(saved: &[String]) -> Vec<String> {
    let defaults = default_sidebar_order();
    let legacy_default = [
        "search", "wave", "stations", "home", "library", "chart", "settings",
    ]
    .iter()
    .map(|key| (*key).to_string())
    .collect::<Vec<_>>();
    if saved == legacy_default || !saved.iter().any(|item| item == "nonmusic") {
        return defaults;
    }
    let mut result: Vec<String> = saved
        .iter()
        .filter(|key| defaults.iter().any(|item| item == *key))
        .cloned()
        .collect();
    result.dedup();
    for key in defaults {
        if !result.contains(&key) {
            result.push(key);
        }
    }
    result
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lossless: false,
            efficient: false,
            volume: 0.82,
            animation_quality: AnimationQuality::Auto,
            animation_style: AnimationStyle::Nebula,
            playback_speed: 1.0,
            eq_preset: EqPreset::Default,
            eq_bands_db: default_eq_bands(),
            eq_preamp: default_eq_preamp(),
            eq_custom_bands_db: default_eq_bands(),
            eq_custom_preamp: default_eq_preamp(),
            eq_enabled: false,
            crossfade_enabled: true,
            crossfade_seconds: 0.7,
            prefetch_mode: PrefetchMode::Balanced,
            background_intensity: 1.0,
            sidebar_order: default_sidebar_order(),
            pinned_playlists: Vec::new(),
            pinned_albums: Vec::new(),
            pinned_artists: Vec::new(),
            library_sort: LibrarySort::Added,
            last_changelog_version: String::new(),
            onboarding_seen: false,
            interface_language: String::new(),
            english_ui: false,
            light_theme: false,
            debug_overlay: false,
            output_device: None,
            mini_player: false,
            mini_player_expanded: false,
            compact_sidebar: false,
            sidebar_collapsed: false,
            compact_tracklist: false,
            shortcut_hints: true,
            player_bar_visual: PlayerBarVisual::Off,
            lyrics_large_mode: false,
            word_synced_lyrics: false,
            lyrics_offsets: HashMap::new(),
            track_notifications: true,
            auto_update: true,
            window_width: 1280.0,
            window_height: 800.0,
        }
    }
}

fn software_rendering() -> bool {
    cfg!(target_os = "linux") && !std::path::Path::new("/dev/dri").exists()
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

fn playback_positions_path() -> PathBuf {
    config_dir().join("positions.json")
}

fn load_playback_positions() -> HashMap<String, f64> {
    fs::read_to_string(playback_positions_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_playback_positions(positions: &HashMap<String, f64>) {
    let _ = fs::create_dir_all(config_dir());
    if let Ok(text) = serde_json::to_string_pretty(positions) {
        let _ = fs::write(playback_positions_path(), text);
    }
}

fn load_settings() -> AppSettings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_settings(settings: AppSettings) {
    let _ = fs::create_dir_all(config_dir());
    if let Ok(text) = serde_json::to_string_pretty(&settings) {
        let _ = fs::write(settings_path(), text);
    }
}

fn latest_changelog() -> (String, Vec<String>) {
    let text = include_str!("../CHANGELOG.md");
    let Some(start) = text
        .find(
            "
## [",
        )
        .map(|index| index + 1)
        .or_else(|| text.find("## ["))
    else {
        return (String::new(), vec!["Changelog пока пуст".into()]);
    };
    let rest = &text[start..];
    let end = rest[3..]
        .find(
            "
## [",
        )
        .map(|offset| offset + 3)
        .unwrap_or(rest.len());
    let section = &rest[..end];
    let version = section
        .strip_prefix("## [")
        .and_then(|line| line.split(']').next())
        .unwrap_or_default()
        .to_string();
    let lines = section
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(28)
        .map(str::to_string)
        .collect();
    (version, lines)
}

#[derive(Clone)]
struct AudioEnvelope {
    low: Vec<f32>,
    mid: Vec<f32>,
    high: Vec<f32>,
    fps: f32,
}

impl AudioEnvelope {
    fn level(&self, values: &[f32], position: f64, offset: isize) -> f32 {
        if values.is_empty() || self.fps <= 0.0 {
            return 0.32;
        }
        let center = position.max(0.0) * self.fps as f64 + offset as f64;
        let lower = center
            .floor()
            .clamp(0.0, values.len().saturating_sub(1) as f64) as usize;
        let upper = (lower + 1).min(values.len().saturating_sub(1));
        let mix = (center - lower as f64).clamp(0.0, 1.0) as f32;
        values[lower] * (1.0 - mix) + values[upper] * mix
    }

    fn bands(&self, position: f64, offset: isize) -> (f32, f32, f32) {
        (
            self.level(&self.low, position, offset),
            self.level(&self.mid, position, offset),
            self.level(&self.high, position, offset),
        )
    }
}

pub struct YandexFast {
    root_focus: FocusHandle,
    token_input: Entity<InputState>,
    search_input: Entity<InputState>,
    search_input_hovered: bool,
    command_input: Entity<InputState>,
    command_palette_visible: bool,
    command_index: usize,
    context_menu: Option<ContextMenuState>,
    track_modal: Option<TrackModalState>,
    track_modal_generation: u64,
    mini_player: bool,
    mini_player_expanded: bool,
    mini_player_requested: bool,
    normal_window_size: Option<Size<Pixels>>,
    window_width: f32,
    window_height: f32,
    observed_window_size: Option<(u32, u32)>,
    window_size_changed_at: Option<Instant>,
    shortcut_hint_mode: Option<ShortcutHintMode>,
    shortcut_hints_since: Option<Instant>,
    playlist_input: Entity<InputState>,
    playlist_rename_input: Entity<InputState>,
    playlist_meta_input: Entity<InputState>,
    playlist_cover_input: Entity<InputState>,
    import_input: Entity<InputState>,
    detail_filter_input: Entity<InputState>,
    library_filter_input: Entity<InputState>,
    volume_slider: Entity<SliderState>,
    seek_slider: Entity<SliderState>,
    eq_sliders: Vec<Entity<SliderState>>,
    eq_preamp_slider: Entity<SliderState>,
    token: String,
    account: Option<Account>,
    page: Page,
    page_transition_epoch: u64,
    return_page: Page,
    nav_history: Vec<NavEntry>,
    nav_forward: Vec<NavEntry>,
    library_tab: LibraryTab,
    home_trends_tab: bool,
    podcast_filter: PodcastShelfFilter,
    query: String,
    search_generation: u64,
    suggest_generation: u64,
    search_suggestions: Vec<String>,
    detail_generation: u64,
    connecting: bool,
    home_loading: bool,
    home_failed: bool,
    library_loading: bool,
    library_failed: bool,
    library_generation: u64,
    library_retry_count: u8,
    create_playlist_public: bool,
    liked_tracks_loading: bool,
    liked_tracks_autoplay_pending: bool,
    liked_tracks_retry_after: Option<Instant>,
    liked_tracks_scroll: UniformListScrollHandle,
    search_loading: bool,
    detail_loading: bool,
    wave_loading: bool,
    wave_prefetch_start_pending: bool,
    wave_autoplay_after_load: bool,
    home: Option<HomeData>,
    loved_releases: Vec<Album>,
    loved_releases_loading: bool,
    library: Option<Arc<LibraryData>>,
    search_results: Option<SearchResults>,
    search_filter: SearchFilter,
    detail: Option<DetailData>,
    wave_tracks: Vec<Track>,
    wave_session_id: Option<String>,
    wave_seed: Option<String>,
    wave_settings_open: bool,
    wave_settings: Option<WaveSettingsData>,
    wave_settings_loading: bool,
    wave_settings_failed: bool,
    wave_batch_by_track: HashMap<String, String>,
    wave_visual_low: f32,
    wave_visual_mid: f32,
    wave_visual_high: f32,
    wave_visual_pulse: f32,
    wave_visual_updated_at: Instant,
    stations: Vec<StationInfo>,
    stations_loading: bool,
    wave_radio_started: bool,
    wave_refill_loading: bool,
    wave_focus_mode: bool,
    queue: Vec<Track>,
    queue_is_wave: bool,
    queue_index: Option<usize>,
    queue_selected: HashSet<usize>,
    queue_selection_anchor: Option<usize>,
    queue_dragging: Option<usize>,
    detail_selected: HashSet<usize>,
    detail_selection_anchor: Option<usize>,
    detail_dragging: Option<usize>,
    detail_drag_from: Option<usize>,
    detail_drag_original: Option<Vec<Track>>,
    detail_drag_playlist: Option<Playlist>,
    focused_track_index: Option<usize>,
    swipe_x: f32,
    swipe_y: f32,
    current_track: Option<Track>,
    generation: u64,
    position: f64,
    position_save_last: f64,
    position_sync_last: f64,
    playback_positions: HashMap<String, f64>,
    listen_recorded_generation: u64,
    pending_resume_position: Option<f64>,
    duration: f64,
    paused: bool,
    player_empty: bool,
    playback_intent_paused: bool,
    audio_output_failed: bool,
    audio_loading: bool,
    stream_quality_label: String,
    audio_envelope: Option<AudioEnvelope>,
    audio_buffer_probe: Option<AudioData>,
    last_buffer_percent: u8,
    audio_prefetch_keys: HashSet<String>,
    audio_prefetch_cache: HashMap<String, PreparedAudio>,
    stream_recovery_attempts: HashMap<String, u8>,
    volume: f32,
    muted_volume: Option<f32>,
    lossless: bool,
    efficient: bool,
    animation_quality: AnimationQuality,
    animation_style: AnimationStyle,
    cover_palette: Option<gpui_kit::Hsla>,
    cover_palette_track_id: Option<String>,
    playback_speed: f32,
    eq_preset: EqPreset,
    eq_bands_db: [f32; 10],
    eq_preamp: f32,
    eq_custom_bands_db: [f32; 10],
    eq_custom_preamp: f32,
    eq_enabled: bool,
    eq_preset_menu_open: bool,
    crossfade_enabled: bool,
    crossfade_seconds: f32,
    prefetch_mode: PrefetchMode,
    background_intensity: f32,
    crossfade_triggered_generation: u64,
    sleep_timer: Option<SleepTimer>,
    sleep_fade_active: bool,
    history: Vec<HistoryEntry>,
    stats: ListeningStats,
    recent_searches: Vec<String>,
    bookmarks: HashMap<String, Vec<f64>>,
    sidebar_order: Vec<String>,
    pinned_playlists: Vec<String>,
    pinned_albums: Vec<String>,
    pinned_artists: Vec<String>,
    library_sort: LibrarySort,
    last_changelog_version: String,
    changelog_visible: bool,
    onboarding_seen: bool,
    onboarding_visible: bool,
    interface_language: InterfaceLanguage,
    light_theme: bool,
    debug_overlay: bool,
    debug_frame_count: u32,
    debug_fps: f32,
    debug_cpu_percent: Option<f32>,
    debug_memory_mb: Option<f32>,
    debug_measured_at: Instant,
    output_device: Option<String>,
    output_devices: Vec<(String, bool)>,
    cover_cache_mb: f64,
    wave_cache_mb: f64,
    cache_sizes_loading: bool,
    compact_sidebar: bool,
    sidebar_collapsed: bool,
    sidebar_hovered: bool,
    compact_tracklist: bool,
    shortcut_hints: bool,
    player_bar_visual: PlayerBarVisual,
    auto_update: bool,
    shuffle: bool,
    repeat: RepeatMode,
    liked_ids: HashSet<String>,
    disliked_ids: HashSet<String>,
    liked_playlist_keys: HashSet<(u64, u64)>,
    player: PlayerHandle,
    media: Option<MediaIntegration>,
    tray: Option<TrayIntegration>,
    global_hotkeys: Option<GlobalHotkeys>,
    media_track_id: Option<String>,
    last_notified_track_id: Option<String>,
    pending_track_notification: Option<(Track, Instant)>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    notification_action_tx: mpsc::Sender<(String, String)>,
    notification_action_rx: mpsc::Receiver<(String, String)>,
    window_activation_requested: bool,
    status: String,
    error: Option<String>,
    error_at: Option<Instant>,
    notice: Option<String>,
    notice_at: Option<Instant>,
    seek_dragging: bool,
    device_code: Option<DeviceCodeUi>,
    lyrics: Option<Vec<LyricLine>>,
    lyrics_track_id: Option<String>,
    lyrics_loading: bool,
    now_playing_sync_lyrics: bool,
    now_playing_play_queue: bool,
    lyrics_large_mode: bool,
    word_synced_lyrics: bool,
    lyrics_offsets: HashMap<String, f64>,
    track_notifications: bool,
    update_rx: mpsc::Receiver<UpdateEvent>,
    update_status: UpdateEvent,
    viewport_width: f32,
    viewport_height: f32,
    _subscriptions: Vec<Subscription>,
}

#[derive(Clone, Debug)]
struct DeviceCodeUi {
    user_code: String,
    verification_url: String,
    expires_in: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum YandexLink {
    Track(String),
    Album(String),
    Artist(String),
    Playlist(u64, u64),
}

fn numeric_segment(value: &str) -> Option<&str> {
    (!value.is_empty() && value.chars().all(|ch| ch.is_ascii_digit())).then_some(value)
}

fn parse_yandex_music_link(input: &str) -> Option<YandexLink> {
    let trimmed = input.trim();
    if !trimmed.contains("music.yandex.") {
        return None;
    }
    let url = url::Url::parse(trimmed).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    if !host.contains("music.yandex.") {
        return None;
    }
    let segments: Vec<&str> = url
        .path_segments()
        .map(|segments| segments.filter(|segment| !segment.is_empty()).collect())
        .unwrap_or_default();
    match segments.as_slice() {
        ["track", id] => numeric_segment(id).map(|id| YandexLink::Track(id.to_string())),
        ["album", id] => numeric_segment(id).map(|id| YandexLink::Album(id.to_string())),
        ["album", _, "track", id] => {
            numeric_segment(id).map(|id| YandexLink::Track(id.to_string()))
        }
        ["artist", id] => numeric_segment(id).map(|id| YandexLink::Artist(id.to_string())),
        ["users", uid, "playlists", kind] => {
            Some(YandexLink::Playlist(uid.parse().ok()?, kind.parse().ok()?))
        }
        _ => None,
    }
}

fn parse_external_music_url(input: &str) -> Option<YandexLink> {
    if let Some(link) = parse_yandex_music_link(input) {
        return Some(link);
    }
    let url = url::Url::parse(input).ok()?;
    if url.scheme() != "yandexfast" {
        return None;
    }
    let host = url.host_str().unwrap_or_default();
    let segments: Vec<&str> = url
        .path_segments()
        .map(|segments| segments.filter(|segment| !segment.is_empty()).collect())
        .unwrap_or_default();
    match (host, segments.as_slice()) {
        ("track", [id]) | ("", ["track", id]) => {
            numeric_segment(id).map(|id| YandexLink::Track(id.to_string()))
        }
        ("album", [id]) | ("", ["album", id]) => {
            numeric_segment(id).map(|id| YandexLink::Album(id.to_string()))
        }
        ("artist", [id]) | ("", ["artist", id]) => {
            numeric_segment(id).map(|id| YandexLink::Artist(id.to_string()))
        }
        ("playlist", [uid, kind]) | ("", ["playlist", uid, kind]) => {
            Some(YandexLink::Playlist(uid.parse().ok()?, kind.parse().ok()?))
        }
        ("open", []) | ("", ["open"]) => url
            .query_pairs()
            .find(|(key, _)| key == "url")
            .and_then(|(_, value)| parse_yandex_music_link(&value)),
        _ => None,
    }
}

fn fmt_duration(ms: u64) -> String {
    let secs = ms / 1000;
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn compact_device_label(name: &str) -> String {
    let lower = name.to_lowercase();
    let friendly = if lower == "playback/recording through the pulseaudio sound server" {
        "PulseAudio"
    } else if lower == "jack audio connection kit" {
        "JACK"
    } else {
        name
    };
    const LIMIT: usize = 30;
    if friendly.chars().count() <= LIMIT {
        return friendly.to_string();
    }
    let mut compact: String = friendly.chars().take(LIMIT.saturating_sub(1)).collect();
    compact.push('…');
    compact
}

fn fmt_secs(secs: f64) -> String {
    let secs = secs.max(0.0) as u64;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn format_genres(genres: &[String]) -> String {
    genres
        .iter()
        .map(|genre| match genre.as_str() {
            "foreignrap" => "зарубежный рэп".to_string(),
            "rusrap" => "русский рэп".to_string(),
            "kazakhrap" => "казахский рэп".to_string(),
            "ruspop" => "русский поп".to_string(),
            "electronics" | "electronic" => "электроника".to_string(),
            "rap" => "рэп".to_string(),
            "pop" => "поп".to_string(),
            "folk" => "фолк".to_string(),
            "country" => "кантри".to_string(),
            "eastern" => "восточная музыка".to_string(),
            "foreignpop" => "зарубежный поп".to_string(),
            "funk" => "фанк".to_string(),
            "alternative" => "альтернатива".to_string(),
            "local-indie" => "русский инди".to_string(),
            "indie" => "инди".to_string(),
            "rock" => "рок".to_string(),
            "numetal" => "ню-метал".to_string(),
            other => other.replace(['-', '_'], " "),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// В русском нельзя подставлять одну форму существительного для всех чисел:
// 1 трек/глава, 2–4 трека/главы, всё остальное — треков/глав.
fn fmt_plural_count(count: usize, one: &str, few: &str, many: &str) -> String {
    let tens = count % 100;
    let ones = count % 10;
    let word = if (11..=14).contains(&tens) {
        many
    } else if ones == 1 {
        one
    } else if (2..=4).contains(&ones) {
        few
    } else {
        many
    };
    format!("{count} {word}")
}

fn fmt_listening_minutes(seconds: u64) -> String {
    let minutes = seconds / 60;
    if seconds > 0 && minutes == 0 {
        "<1 мин".into()
    } else {
        format!("{minutes} мин")
    }
}

fn fmt_track_count(count: usize) -> String {
    fmt_plural_count(count, "трек", "трека", "треков")
}

fn fmt_collection_item_count(content_type: &str, count: usize) -> String {
    match content_type {
        "audiobook" => fmt_plural_count(count, "глава", "главы", "глав"),
        "podcast" => fmt_plural_count(count, "выпуск", "выпуска", "выпусков"),
        _ => fmt_track_count(count),
    }
}

fn track_content_label(content_type: &str) -> Option<&'static str> {
    match content_type {
        "audiobook" => Some("Книга"),
        "podcast" => Some("Подкаст"),
        _ => None,
    }
}

fn hex_to_hsla(input: &str) -> Option<gpui_kit::Hsla> {
    let hex = input.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(rgb_to_hsla(
        ((value >> 16) & 0xff) as f32 / 255.0,
        ((value >> 8) & 0xff) as f32 / 255.0,
        (value & 0xff) as f32 / 255.0,
        1.0,
    ))
}

fn detail_average_background(tint: gpui_kit::Hsla) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(340.))
        .bg(linear_gradient(
            180.,
            linear_color_stop(tint.opacity(if light_theme() { 0.15 } else { 0.7 }), 0.),
            linear_color_stop(tint.opacity(0.0), 1.),
        ))
}

fn canonical_detail_title_metrics(title: &str, compact: bool) -> (f32, f32) {
    if compact {
        (24.0, 26.0)
    } else if title.chars().count() > 25 {
        (26.0, 28.0)
    } else {
        (48.0, 48.0)
    }
}

fn album_content_label(content_type: &str) -> &'static str {
    match content_type {
        "audiobook" => "Аудиокнига",
        "podcast" => "Подкаст",
        "single" => "Сингл",
        "compilation" => "Сборник",
        _ => "Альбом",
    }
}

fn album_type_artist_subtitle(album: &crate::api::Album) -> String {
    let kind = album_content_label(&album.content_type);
    if album.artists.is_empty() {
        kind.to_string()
    } else {
        format!("{} · {}", kind, album.artists.join(", "))
    }
}

fn section_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(24.))
        .line_height(px(26.))
        .font_bold()
        .text_color(color_fg())
        .child(title.into())
}

fn page_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(32.))
        .line_height(px(32.))
        .font_bold()
        .text_color(color_fg())
        .child(title.into())
}

fn canonical_switch(id: impl Into<ElementId>, checked: bool) -> Stateful<Div> {
    let pure_yellow = gpui_kit::Hsla {
        h: 1.0 / 6.0,
        s: 1.0,
        l: 0.5,
        a: 1.0,
    };
    div()
        .id(id)
        .w(px(32.))
        .h(px(20.))
        .rounded_full()
        .bg(if checked {
            pure_yellow
        } else {
            color_fg().opacity(if light_theme() { 0.07 } else { 0.08 })
        })
        .flex()
        .items_center()
        .px(px(2.))
        .when(checked, |this| this.justify_end())
        .cursor_pointer()
        .child(div().size(px(16.)).rounded_full().bg(if checked {
            SCRIM_BLACK
        } else {
            gpui_kit::Hsla {
                h: 0.0,
                s: 0.0,
                l: 1.0,
                a: if light_theme() { 0.64 } else { 0.5 },
            }
        }))
}

fn settings_toggle_row(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    control: impl IntoElement,
) -> Div {
    div()
        .h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .py(px(4.))
        .child(
            div()
                .v_flex()
                .flex_1()
                .min_w_0()
                .child(settings_item_title(title))
                .when_some(description, |this, description| {
                    this.child(settings_item_description(description))
                }),
        )
        .child(control)
}

fn settings_item_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(16.))
        .line_height(px(24.))
        .font_bold()
        .text_color(color_fg())
        .child(title.into())
}

fn settings_item_description(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .font_medium()
        .text_color(color_muted())
        .child(text.into())
}

fn muted(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color_muted()).child(text.into())
}

fn viewport_supports_two_track_columns(width: f32) -> bool {
    width >= 1120.0
}

fn canonical_track_rows(rows: Vec<AnyElement>, two_columns: bool) -> Div {
    if !two_columns || rows.len() < 4 {
        return div().v_flex().w_full().gap_1().children(rows);
    }
    let mut rows = rows.into_iter();
    let mut paired_rows = Vec::new();
    while let Some(first) = rows.next() {
        let mut row = div()
            .h_flex()
            .w_full()
            .gap_4()
            .child(div().flex_1().min_w_0().child(first));
        if let Some(second) = rows.next() {
            row = row.child(div().flex_1().min_w_0().child(second));
        } else {
            row = row.child(div().flex_1().min_w_0());
        }
        paired_rows.push(row.into_any_element());
    }
    div().v_flex().w_full().gap_1().children(paired_rows)
}

thread_local! {
    static CAROUSEL_SCROLL_HANDLES: std::cell::RefCell<HashMap<String, ScrollHandle>> =
        std::cell::RefCell::new(HashMap::new());
    static CAROUSEL_LAST_CLICKS: std::cell::RefCell<HashMap<String, Instant>> =
        std::cell::RefCell::new(HashMap::new());
}

fn carousel_location_key(location: &std::panic::Location<'static>) -> String {
    format!(
        "{}:{}:{}",
        location.file(),
        location.line(),
        location.column()
    )
}

fn carousel_scroll_handle(key: &str) -> ScrollHandle {
    CAROUSEL_SCROLL_HANDLES.with(|handles| {
        handles
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(ScrollHandle::new)
            .clone()
    })
}

fn scroll_carousel_half_width(
    scroll: &ScrollHandle,
    forward: bool,
    item_count: usize,
    window: &mut Window,
    cx: &App,
) {
    let offset = scroll.offset();
    let viewport_width = scroll.bounds().size.width;
    if viewport_width <= px(1.) {
        return;
    }
    let max_x = scroll.max_offset().x;
    let step = viewport_width / 2.;
    let raw_target_x = if forward {
        offset.x - step
    } else {
        offset.x + step
    }
    .clamp(-max_x, px(0.));
    let total_width = max_x + viewport_width;
    let snap_stride = if item_count > 0 && total_width > viewport_width {
        (total_width + px(16.)) / item_count as f32
    } else {
        px(0.)
    };
    let target_x = if snap_stride > px(1.) && raw_target_x < px(0.) && raw_target_x > -max_x {
        let snap_index = (-raw_target_x / snap_stride).round();
        (-snap_index * snap_stride).clamp(-max_x, px(0.))
    } else {
        raw_target_x
    };
    if target_x == offset.x {
        return;
    }
    let scroll = scroll.clone();
    let start_x = offset.x;
    let started_at = Instant::now();
    window
        .spawn(cx, async move |window_cx| {
            loop {
                window_cx
                    .background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let progress = (started_at.elapsed().as_secs_f32() / 0.3).min(1.0);
                let eased = 1.0 - (1.0 - progress).powi(3);
                let updated = window_cx
                    .update(|window, _| {
                        let offset = scroll.offset();
                        scroll.set_offset(point(start_x + (target_x - start_x) * eased, offset.y));
                        window.refresh();
                    })
                    .is_ok();
                if !updated || progress >= 1.0 {
                    break;
                }
            }
            window_cx.update(|_, cx| cx.refresh_windows()).ok();
        })
        .detach();
}

fn canonical_outline_stroke(disabled: bool, hovered: bool) -> gpui_kit::Hsla {
    if light_theme() {
        gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: if disabled || !hovered { 0.0 } else { 0.451 },
            a: if disabled {
                0.12
            } else if hovered {
                1.0
            } else {
                0.3
            },
        }
    } else {
        gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: if disabled {
                0.2
            } else if hovered {
                0.502
            } else {
                0.302
            },
            a: 1.0,
        }
    }
}

fn canonical_outline_icon(disabled: bool) -> gpui_kit::Hsla {
    if light_theme() {
        gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: if disabled { 0.24 } else { 0.9 },
        }
    } else {
        gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: if disabled { 0.302 } else { 0.9 },
            a: 1.0,
        }
    }
}

fn canonical_player_icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    icon_size: f32,
    hitbox: f32,
    active: bool,
    accessibility_label: impl Into<SharedString>,
) -> gpui_kit::base::Button {
    gpui_kit::base::Button::new(id)
        .accessibility_label(accessibility_label)
        .size(px(hitbox))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .text_color(if active { color_fg() } else { color_muted() })
        .hover(|style| style.text_color(color_fg()))
        .child(Icon::new(icon).with_size(px(icon_size)))
}

fn canonical_player_play_button(
    playing: bool,
    loading: bool,
    disabled: bool,
    accessibility_label: impl Into<SharedString>,
) -> gpui_kit::base::Button {
    gpui_kit::base::Button::new("play")
        .accessibility_label(accessibility_label)
        .disabled(disabled)
        .size(px(40.))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .bg(color_yellow())
        .text_color(ON_YELLOW)
        .child(if loading {
            gpui_kit::component::spinner::Spinner::new()
                .with_size(px(20.))
                .color(ON_YELLOW)
                .into_any_element()
        } else {
            Icon::new(if playing {
                IconName::Pause
            } else {
                IconName::Play
            })
            .with_size(px(20.))
            .into_any_element()
        })
}

fn carousel_arrow_button(
    scroll: ScrollHandle,
    key: String,
    forward: bool,
    item_count: usize,
) -> Stateful<Div> {
    let icon = if forward {
        IconName::ChevronRight
    } else {
        IconName::ChevronLeft
    };
    let offset_x = scroll.offset().x;
    let max_x = scroll.max_offset().x;
    let disabled = if forward {
        max_x > px(1.) && offset_x <= -max_x + px(1.)
    } else {
        offset_x >= px(-1.)
    };
    let button_key = format!(
        "{key}-carousel-{}",
        if forward { "forward" } else { "backward" }
    );
    div()
        .id(ElementId::Name(button_key.clone().into()))
        .size(px(36.))
        .rounded_full()
        .border_2()
        .border_color(canonical_outline_stroke(disabled, false))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(canonical_outline_icon(disabled))
        .hover(|this| {
            if disabled {
                this
            } else {
                this.border_color(canonical_outline_stroke(disabled, true))
            }
        })
        .on_click(move |_, window, cx| {
            if disabled {
                return;
            }
            let throttled = CAROUSEL_LAST_CLICKS.with(|clicks| {
                let mut clicks = clicks.borrow_mut();
                let now = Instant::now();
                if clicks
                    .get(&button_key)
                    .is_some_and(|last| now.duration_since(*last) < Duration::from_millis(420))
                {
                    true
                } else {
                    clicks.insert(button_key.clone(), now);
                    false
                }
            });
            if throttled {
                return;
            }
            scroll_carousel_half_width(&scroll, forward, item_count, window, cx);
        })
        .child(Icon::new(icon).size_5())
}

fn carousel_controls(scroll: ScrollHandle, key: &str, item_count: usize) -> Div {
    div()
        .h_flex()
        .items_center()
        .gap(px(10.))
        .invisible()
        .group_hover("carousel-section", |this| this.visible())
        .child(carousel_arrow_button(
            scroll.clone(),
            key.to_string(),
            false,
            item_count,
        ))
        .child(carousel_arrow_button(
            scroll,
            key.to_string(),
            true,
            item_count,
        ))
}

fn horizontal_card_carousel_with_handle(
    cards: Vec<AnyElement>,
    key: String,
    scroll: ScrollHandle,
) -> Stateful<Div> {
    div()
        .id(ElementId::Name(format!("{key}-carousel").into()))
        .h_flex()
        .w_full()
        .gap_4()
        .overflow_x_scroll()
        .track_scroll(&scroll)
        .children(cards)
}

#[track_caller]
fn horizontal_card_carousel(cards: Vec<AnyElement>) -> Stateful<Div> {
    let key = carousel_location_key(std::panic::Location::caller());
    let scroll = carousel_scroll_handle(&key);
    horizontal_card_carousel_with_handle(cards, key, scroll)
}

#[track_caller]
fn canonical_carousel_section(
    title: impl Into<SharedString>,
    cards: Vec<AnyElement>,
    show_controls: bool,
) -> Stateful<Div> {
    let key = carousel_location_key(std::panic::Location::caller());
    let scroll = carousel_scroll_handle(&key);
    let item_count = cards.len();
    div()
        .id(ElementId::Name(format!("{key}-carousel-section").into()))
        .group("carousel-section")
        .v_flex()
        .w_full()
        .gap_3()
        .child(
            div()
                .h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(section_title(title))
                .when(show_controls, |this| {
                    this.child(carousel_controls(scroll.clone(), &key, item_count))
                }),
        )
        .child(horizontal_card_carousel_with_handle(cards, key, scroll))
}

fn skeleton_bar(width: f32, height: f32, opacity: f32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .rounded_full()
        .bg(color_fg().opacity(opacity))
}

fn skeleton_track_rows(count: usize) -> AnyElement {
    div()
        .v_flex()
        .w_full()
        .gap_2()
        .children((0..count).map(|index| {
            div()
                .h_flex()
                .w_full()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_xl()
                .bg(color_fg().opacity(0.025 + (index % 2) as f32 * 0.012))
                .child(
                    div()
                        .w(px(52.))
                        .h(px(52.))
                        .rounded_xl()
                        .flex_shrink_0()
                        .bg(color_fg().opacity(0.07)),
                )
                .child(
                    div()
                        .v_flex()
                        .gap_2()
                        .flex_1()
                        .min_w_0()
                        .child(skeleton_bar(210.0 + (index % 3) as f32 * 42.0, 12.0, 0.105))
                        .child(skeleton_bar(120.0 + (index % 2) as f32 * 60.0, 9.0, 0.065)),
                )
                .child(skeleton_bar(42.0, 9.0, 0.055))
        }))
        .with_animation(
            "skeleton-track-rows",
            Animation::new(Duration::from_millis(1450))
                .repeat_synced()
                .with_max_fps(8.0),
            |this, delta| {
                let pulse = (delta * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                this.opacity(0.72 + pulse * 0.28)
            },
        )
        .into_any_element()
}

fn skeleton_cards(count: usize) -> AnyElement {
    div()
        .h_flex()
        .w_full()
        .gap_4()
        .flex_wrap()
        .children((0..count).map(|index| {
            div()
                .v_flex()
                .w(px(168.))
                .gap_3()
                .child(
                    div()
                        .w(px(168.))
                        .h(px(168.))
                        .rounded_2xl()
                        .bg(color_fg().opacity(0.052 + (index % 3) as f32 * 0.012)),
                )
                .child(skeleton_bar(118.0, 11.0, 0.09))
                .child(skeleton_bar(82.0, 9.0, 0.055))
        }))
        .with_animation(
            "skeleton-cards",
            Animation::new(Duration::from_millis(1550))
                .repeat_synced()
                .with_max_fps(8.0),
            |this, delta| {
                let pulse = (delta * std::f32::consts::TAU + 0.8).sin() * 0.5 + 0.5;
                this.opacity(0.7 + pulse * 0.3)
            },
        )
        .into_any_element()
}

fn skeleton_page(label: &str, rows: bool) -> Div {
    div()
        .v_flex()
        .w_full()
        .gap_5()
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(10.))
                        .h(px(10.))
                        .rounded_full()
                        .bg(color_yellow().opacity(0.78)),
                )
                .child(muted(label.to_string())),
        )
        .child(if rows {
            skeleton_track_rows(7).into_any_element()
        } else {
            skeleton_cards(6).into_any_element()
        })
}

#[derive(Clone)]
struct WaveLyricWindow {
    before: Vec<String>,
    current: String,
    current_exact_words: Vec<(String, bool)>,
    after: Vec<String>,
    line_progress: f32,
}

fn wave_lyric_window(lines: &[LyricLine], position: f64) -> Option<WaveLyricWindow> {
    let timed: Vec<&LyricLine> = lines
        .iter()
        .filter(|line| line.time < 999_999.0 && !line.text.trim().is_empty())
        .collect();
    let active = timed
        .iter()
        .rposition(|line| line.time <= position + 0.15)?;
    let current_line = timed.get(active)?;
    let next_time = timed
        .get(active + 1)
        .map(|line| line.time)
        .unwrap_or(current_line.time + 4.0);
    let line_progress = if next_time > current_line.time {
        ((position - current_line.time) / (next_time - current_line.time)).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    Some(WaveLyricWindow {
        before: (0..active)
            .rev()
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|index| timed[index].text.clone())
            .collect(),
        current: current_line.text.clone(),
        current_exact_words: current_line
            .words
            .iter()
            .filter(|word| !word.text.trim().is_empty())
            .map(|word| (word.text.clone(), position + 0.06 >= word.time))
            .collect(),
        after: (active + 1..timed.len().min(active + 4))
            .map(|index| timed[index].text.clone())
            .collect(),
        line_progress,
    })
}

fn karaoke_word_row(
    current: String,
    current_exact_words: Vec<(String, bool)>,
    line_progress: f32,
    size: f32,
) -> Div {
    let exact = !current_exact_words.is_empty();
    let fallback_words: Vec<String> = current.split_whitespace().map(str::to_string).collect();
    let word_count = fallback_words.len().max(1) as f32;
    let words: Vec<(String, f32)> = if exact {
        current_exact_words
            .into_iter()
            .map(|(word, active)| (word, if active { 1.0 } else { 0.0 }))
            .collect()
    } else {
        let last = fallback_words.len().saturating_sub(1);
        fallback_words
            .into_iter()
            .enumerate()
            .map(|(index, word)| {
                let mut word = word;
                if index != last {
                    word.push(' ');
                }
                (
                    word,
                    (line_progress * word_count - index as f32).clamp(0.0, 1.0),
                )
            })
            .collect()
    };
    div()
        .h_flex()
        .w_full()
        .flex_wrap()
        .justify_center()
        .children(words.into_iter().map(|(word, word_progress)| {
            div()
                .text_size(px(size))
                .line_height(px(size + 8.0))
                .font_bold()
                .text_color(if word_progress >= 0.92 {
                    color_yellow()
                } else if word_progress > 0.0 {
                    color_yellow().opacity(0.58)
                } else {
                    color_accent_text().opacity(0.38)
                })
                .child(word)
        }))
}

fn wave_karaoke_block(
    window: WaveLyricWindow,
    compact_width: bool,
    short_layout: bool,
    max_width: f32,
) -> Div {
    let current_size = if short_layout {
        18.5
    } else if compact_width {
        21.0
    } else {
        (max_width / 27.0).clamp(23.0, 28.0)
    };
    let WaveLyricWindow {
        before,
        current,
        current_exact_words,
        after,
        line_progress,
    } = window;
    let side_size = if short_layout { 11.5 } else { 12.5 };
    let context_lines = if compact_width { 1 } else { 2 };
    let before_len = before.len();
    let side_line = |text: String, opacity: f32| {
        div()
            .w_full()
            .text_center()
            .truncate()
            .text_size(px(side_size))
            .line_height(px(side_size + 4.0))
            .text_color(ON_VIVID.opacity(opacity))
            .child(text)
    };
    div()
        .v_flex()
        .w_full()
        .max_w(px(max_width))
        .items_center()
        .gap_1()
        .px_4()
        .py(px(if short_layout { 5.0 } else { 12.0 }))
        .children({
            before
                .iter()
                .enumerate()
                // В коротком layout мини-karaoke — одна чистая активная строка,
                // а не стена мелкого текста. Полный контекст остаётся на странице lyrics.
                .filter(|(index, _)| !short_layout && index + context_lines >= before_len)
                .map(|(index, line)| side_line(line.clone(), 0.25 + index as f32 * 0.17))
        })
        .child(
            div()
                .v_flex()
                .w_full()
                .gap_1()
                .child({
                    let exact = !current_exact_words.is_empty();
                    let fallback_words: Vec<String> =
                        current.split_whitespace().map(str::to_string).collect();
                    let word_count = fallback_words.len().max(1) as f32;
                    let words: Vec<(String, f32)> = if exact {
                        current_exact_words
                            .into_iter()
                            .map(|(word, active)| (word, if active { 1.0 } else { 0.0 }))
                            .collect()
                    } else {
                        let last = fallback_words.len().saturating_sub(1);
                        fallback_words
                            .into_iter()
                            .enumerate()
                            .map(|(index, word)| {
                                let mut word = word;
                                if index != last {
                                    word.push(' ');
                                }
                                (
                                    word,
                                    (line_progress * word_count - index as f32).clamp(0.0, 1.0),
                                )
                            })
                            .collect()
                    };
                    div()
                        .h_flex()
                        .w_full()
                        .flex_wrap()
                        .justify_center()
                        .children(words.into_iter().map(|(word, word_progress)| {
                            div()
                                .text_size(px(current_size))
                                .line_height(px(current_size + 5.0))
                                .font_bold()
                                .text_color(if word_progress >= 0.92 {
                                    color_yellow()
                                } else if word_progress > 0.0 {
                                    color_yellow().opacity(0.58)
                                } else {
                                    ON_VIVID.opacity(0.42)
                                })
                                .child(word)
                        }))
                })
                .when(!short_layout, |this| {
                    this.child(
                        div()
                            .w(px(max_width * 0.42))
                            .h(px(2.))
                            .rounded_full()
                            .bg(ON_VIVID.opacity(0.12))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(line_progress.clamp(0.02, 1.0)))
                                    .rounded_full()
                                    .bg(color_yellow().opacity(0.82)),
                            ),
                    )
                }),
        )
        .children(
            after
                .iter()
                .take(if short_layout { 0 } else { context_lines })
                .enumerate()
                .map(|(index, line)| side_line(line.clone(), 0.58 - index as f32 * 0.13)),
        )
}

fn wave_circle_control(icon: IconName, diameter: f32, emphasized: bool) -> Div {
    div()
        .w(px(diameter))
        .h(px(diameter))
        .rounded_full()
        .cursor_pointer()
        .bg(if emphasized {
            color_yellow().opacity(0.18)
        } else {
            ON_VIVID.opacity(0.07)
        })
        .border_1()
        .border_color(if emphasized {
            color_yellow().opacity(0.42)
        } else {
            ON_VIVID.opacity(0.11)
        })
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).small().text_color(if emphasized {
            color_yellow()
        } else {
            ON_VIVID.opacity(0.84)
        }))
        .hover(|this| {
            this.bg(if emphasized {
                color_yellow().opacity(0.25)
            } else {
                ON_VIVID.opacity(0.13)
            })
        })
}

fn inline_shortcut_badge(label: &str) -> Div {
    div()
        .min_w(px(if label.chars().count() > 2 {
            48.0
        } else {
            18.0
        }))
        .h(px(18.))
        .px(px(5.))
        .rounded_full()
        .bg(color_black().opacity(0.9))
        .border_1()
        .border_color(color_yellow().opacity(0.72))
        .shadow_sm()
        .text_size(px(10.))
        .line_height(px(16.))
        .font_bold()
        .text_center()
        .text_color(color_accent_text())
        .child(label.to_string())
}

fn overlay_shortcut_badge(label: &str) -> Div {
    inline_shortcut_badge(label)
        .absolute()
        .top(px(-5.))
        .right(px(-5.))
}

fn overlay_shortcut_badge_lower(label: &str) -> Div {
    inline_shortcut_badge(label)
        .absolute()
        .top(px(13.))
        .right(px(-5.))
}

fn empty_state(title: &str, body: &str) -> Div {
    div()
        .v_flex()
        .w_full()
        .gap_3()
        .p_5()
        .rounded_2xl()
        .bg(color_fg().opacity(0.035))
        .border_1()
        .border_color(color_fg().opacity(0.04))
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .size(px(9.))
                        .rounded_full()
                        .bg(color_fg().opacity(0.35)),
                )
                .child(
                    div()
                        .font_semibold()
                        .text_color(color_fg())
                        .child(title.to_string()),
                ),
        )
        .child(muted(body.to_string()))
}

fn app_background() -> Background {
    linear_gradient(
        145.,
        linear_color_stop(color_black(), 0.),
        linear_color_stop(color_black(), 1.),
    )
}

fn player_bar_background(cover_palette: Option<gpui_kit::Hsla>) -> gpui_kit::Hsla {
    if let Some(mut color) = cover_palette {
        color.l = 0.2;
        color.a = 1.0;
        color
    } else {
        gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: if light_theme() { 0.6 } else { 0.0784 },
            a: 1.0,
        }
    }
}

fn waveform_strip(envelope: Option<&AudioEnvelope>, progress: f32) -> Option<Div> {
    let envelope = envelope?;
    if envelope.low.len() < 24 {
        return None;
    }
    let bars = 72_usize;
    let len = envelope.low.len();
    Some(
        div()
            .h_flex()
            .w_full()
            .max_w(px(680.))
            .h(px(13.))
            .items_end()
            .gap(px(2.))
            .children((0..bars).map(|index| {
                let at = index * len / bars;
                let low = envelope.low.get(at).copied().unwrap_or(0.2);
                let mid = envelope.mid.get(at).copied().unwrap_or(0.2);
                let level = (low * 0.62 + mid * 0.38).clamp(0.08, 1.0);
                let played = index as f32 / bars as f32 <= progress;
                div()
                    .flex_1()
                    .h(px(3.0 + level * 10.0))
                    .rounded_full()
                    .bg(if played {
                        color_yellow().opacity(0.7)
                    } else {
                        color_fg().opacity(0.16 + level * 0.12)
                    })
            })),
    )
}

fn shift_hue(mut color: gpui_kit::Hsla, amount: f32) -> gpui_kit::Hsla {
    color.h = (color.h + amount).rem_euclid(1.0);
    color
}

fn rgb_to_hsla(red: f32, green: f32, blue: f32, alpha: f32) -> gpui_kit::Hsla {
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    let saturation = if delta < 0.0001 {
        0.0
    } else {
        delta / (1.0 - (2.0 * lightness - 1.0).abs()).max(0.0001)
    };
    let hue = if delta < 0.0001 {
        0.0
    } else if max == red {
        ((green - blue) / delta).rem_euclid(6.0) / 6.0
    } else if max == green {
        ((blue - red) / delta + 2.0) / 6.0
    } else {
        ((red - green) / delta + 4.0) / 6.0
    };
    gpui_kit::Hsla {
        h: hue,
        s: saturation.clamp(0.0, 1.0),
        l: lightness.clamp(0.0, 1.0),
        a: alpha,
    }
}

fn hsla_to_rgb(color: gpui_kit::Hsla) -> (u8, u8, u8) {
    let lightness = color.l.clamp(0.0, 1.0);
    let saturation = color.s.clamp(0.0, 1.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let hue = color.h.rem_euclid(1.0) * 6.0;
    let x = chroma * (1.0 - ((hue % 2.0) - 1.0).abs());
    let (red, green, blue) = if hue < 1.0 {
        (chroma, x, 0.0)
    } else if hue < 2.0 {
        (x, chroma, 0.0)
    } else if hue < 3.0 {
        (0.0, chroma, x)
    } else if hue < 4.0 {
        (0.0, x, chroma)
    } else if hue < 5.0 {
        (x, 0.0, chroma)
    } else {
        (chroma, 0.0, x)
    };
    let offset = lightness - chroma / 2.0;
    (
        ((red + offset) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((green + offset) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((blue + offset) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn wave_scene_colors(
    accent: gpui_kit::Hsla,
    fallback: [gpui_kit::Hsla; 6],
    use_palette: bool,
) -> [gpui_kit::Hsla; 6] {
    if use_palette {
        [
            shift_hue(accent, 0.56),
            shift_hue(accent, 0.72),
            accent,
            shift_hue(accent, 0.86),
            shift_hue(accent, -0.055),
            shift_hue(accent, 0.04),
        ]
        .map(|mut color| {
            // Средняя обложка часто даёт грязно-коричневый/серый тон. Для Волны он
            // должен быть только отправной точкой: сцена остаётся переливающейся,
            // а не превращается в тёмно-болотный фильтр над всем экраном.
            color.s = color.s.max(0.78);
            color.l = color.l.clamp(0.46, 0.58);
            color
        })
    } else {
        fallback
    }
}

// Главная оптимизация Волны: шесть цветных облаков запекаются один раз в маленькую
// opaque-текстуру 320×180. В кадре остаётся один full-screen bitmap вместо нескольких
// огромных monochrome alpha-sprites; низкочастотная туманность при upscale выглядит
// так же мягко, а fill-rate и память GPU/CPU падают в разы.
fn wave_scene_texture(colors: &[gpui_kit::Hsla; 6], style: AnimationStyle) -> PathBuf {
    let mut key = match style {
        AnimationStyle::Nebula => "nebula",
        AnimationStyle::Aurora => "aurora",
        AnimationStyle::Comet => "comet",
        AnimationStyle::Mist => "mist",
        AnimationStyle::Halo => "halo",
    }
    .to_string();
    for color in colors {
        let (red, green, blue) = hsla_to_rgb(*color);
        key.push_str(&format!("-{red:02x}{green:02x}{blue:02x}"));
    }
    let dir = cache_dir().join("wave");
    let path = dir.join(format!("scene-{key}.png"));
    if path.exists() {
        return path;
    }
    let _ = fs::create_dir_all(&dir);
    let width = 320_u32;
    let height = 180_u32;
    let mut image = image::RgbaImage::new(width, height);
    let centers = [
        (0.10, 0.26),
        (0.22, 0.78),
        (0.48, 0.36),
        (0.78, 0.69),
        (0.47, 0.94),
        (0.77, 0.17),
    ];
    let radii = [
        (0.58, 0.70),
        (0.54, 0.58),
        (0.52, 0.48),
        (0.49, 0.55),
        (0.50, 0.45),
        (0.43, 0.46),
    ];
    let strengths = [0.92, 0.78, 0.72, 0.68, 0.62, 0.58];
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let v = (y as f32 + 0.5) / height as f32;
            let aspect = width as f32 / height as f32;
            let mut out = [0.012_f32, 0.012, 0.014];
            for index in 0..6 {
                let (cx, cy) = centers[index];
                let (mut rx, mut ry) = radii[index];
                match style {
                    AnimationStyle::Nebula => {}
                    AnimationStyle::Aurora => {
                        rx *= 1.34;
                        ry *= 0.62;
                    }
                    AnimationStyle::Comet => {
                        rx *= 0.78;
                        ry *= 0.78;
                    }
                    AnimationStyle::Mist => {
                        rx *= 1.68;
                        ry *= 0.46;
                    }
                    AnimationStyle::Halo => {
                        rx *= 0.64;
                        ry *= 0.64;
                    }
                }
                let dx = (u - cx) * aspect;
                let dy = v - cy;
                let angle = -0.32 + index as f32 * 0.13;
                let rotated_x = dx * angle.cos() - dy * angle.sin();
                let rotated_y = dx * angle.sin() + dy * angle.cos();
                let distance = (rotated_x / rx).powi(2) + (rotated_y / ry).powi(2);
                let influence = (-distance * 2.45).exp() * strengths[index];
                let (red, green, blue) = hsla_to_rgb(colors[index]);
                for (channel, source) in [
                    (0_usize, red as f32 / 255.0),
                    (1_usize, green as f32 / 255.0),
                    (2_usize, blue as f32 / 255.0),
                ] {
                    // Screen blending сохраняет яркое свечение без мгновенного выгорания
                    // центра в белое при пересечении нескольких цветов.
                    out[channel] = 1.0 - (1.0 - out[channel]) * (1.0 - source * influence);
                }
            }
            image.put_pixel(
                x,
                y,
                image::Rgba([
                    (out[0] * 0.86 * 255.0).round().clamp(0.0, 255.0) as u8,
                    (out[1] * 0.86 * 255.0).round().clamp(0.0, 255.0) as u8,
                    (out[2] * 0.86 * 255.0).round().clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    let temporary = path.with_extension("tmp.png");
    if image.save(&temporary).is_ok() {
        let _ = fs::rename(temporary, &path);
    }
    path
}

fn analyze_cover_palette(path: &Path) -> Option<gpui_kit::Hsla> {
    // Cover cache files intentionally use a neutral `.img` suffix, so decoding
    // by extension always failed and the Wave silently fell back to yellow.
    // Guess the actual JPEG/PNG/WebP content instead.
    let image = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .resize_to_fill(32, 32, image::imageops::FilterType::Triangle);
    let rgb = image.to_rgb8();
    let mut vivid = [0.0_f32; 3];
    let mut vivid_weight = 0.0_f32;
    let mut fallback = [0.0_f32; 3];
    let mut fallback_count = 0.0_f32;
    for pixel in rgb.pixels() {
        let color = [
            pixel[0] as f32 / 255.0,
            pixel[1] as f32 / 255.0,
            pixel[2] as f32 / 255.0,
        ];
        for channel in 0..3 {
            fallback[channel] += color[channel];
        }
        fallback_count += 1.0;
        let max = color[0].max(color[1]).max(color[2]);
        let min = color[0].min(color[1]).min(color[2]);
        let saturation = max - min;
        if saturation > 0.12 && max > 0.18 && max < 0.95 {
            let weight = saturation * (1.0 - (max - 0.52).abs());
            for channel in 0..3 {
                vivid[channel] += color[channel] * weight;
            }
            vivid_weight += weight;
        }
    }
    let (sum, weight) = if vivid_weight > 0.01 {
        (vivid, vivid_weight)
    } else if fallback_count > 0.0 {
        (fallback, fallback_count)
    } else {
        return None;
    };
    let mut color = rgb_to_hsla(sum[0] / weight, sum[1] / weight, sum[2] / weight, 1.0);
    // Почти monochrome обложка не должна превращать всю Волну в грязно-коричневую
    // сцену только потому, что hue у серого формально близок к красному. Для неё
    // лучше работает нейтральный переливающийся fallback.
    if color.s < 0.16 {
        return None;
    }
    // Обложка задаёт характер, но фон всё равно должен оставаться сценой, а не
    // превращаться в кислотный постер. Поэтому насыщенность и яркость ограничены.
    color.s = color.s.clamp(0.48, 0.9);
    color.l = color.l.clamp(0.42, 0.62);
    Some(color)
}

fn download_and_analyze_palette(url: String) -> Option<gpui_kit::Hsla> {
    let path = cover_cache_path(&url);
    if !cached_cover_valid(&path) {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(12))
            .build()
            .ok()?;
        if !download_cover(&client, &url, path.clone()) {
            return None;
        }
    }
    analyze_cover_palette(&path)
}

fn seed_hue(seed: &str) -> f32 {
    match seed {
        "mood:energetic" => return 0.105,
        "mood:calm" => return 0.66,
        "mood:happy" => return 0.92,
        "genre:electronic" => return 0.73,
        _ => {}
    }
    let hash = seed.bytes().fold(0_u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    (hash % 360) as f32 / 360.0
}

#[derive(Clone, Copy)]
enum WaveAuraLayer {
    Haze,
    Core,
    Base,
    WispsA,
    WispsB,
}

fn wave_aura_svg(layer: WaveAuraLayer) -> &'static [u8] {
    match layer {
        WaveAuraLayer::Haze => include_bytes!("../assets/wave/vapor-haze.svg"),
        WaveAuraLayer::Core => include_bytes!("../assets/wave/vapor-core.svg"),
        WaveAuraLayer::Base => include_bytes!("../assets/wave/vapor-base.svg"),
        WaveAuraLayer::WispsA => include_bytes!("../assets/wave/vapor-wisps-a.svg"),
        WaveAuraLayer::WispsB => include_bytes!("../assets/wave/vapor-wisps-b.svg"),
    }
}

fn wave_aura_spin(
    period_ms: u64,
    clockwise: bool,
    pose: Transformation,
    fps: f32,
) -> TimedTransformation {
    let rotation = if clockwise {
        std::f32::consts::TAU
    } else {
        -std::f32::consts::TAU
    };
    TimedTransformation::new(Duration::from_millis(period_ms))
        .from(pose)
        .to(pose.with_rotation(radians(rotation)))
        .with_rotation_easing(Easing::Linear)
        .with_max_fps(fps)
}

fn wave_aura_pulse(
    period_ms: u64,
    from: Transformation,
    to: Transformation,
    fps: f32,
) -> TimedTransformation {
    TimedTransformation::new(Duration::from_millis(period_ms))
        .from(from)
        .to(to)
        .with_scale_easing(Easing::EaseInOut)
        .with_alpha_easing(Easing::EaseInOut)
        .alternate()
        .with_max_fps(fps)
}

fn pose(scale: f32, alpha: f32) -> Transformation {
    Transformation::scale(size(scale, scale)).with_alpha(alpha.clamp(0.0, 1.0))
}

fn wave_aura_element(
    layer: WaveAuraLayer,
    color: gpui_kit::Hsla,
    center_x: f32,
    center_y: f32,
    raster_size: f32,
    pose: Transformation,
    timed: Option<TimedTransformation>,
) -> AnyElement {
    let element = svg()
        .data(wave_aura_svg(layer))
        .size(px(raster_size))
        .text_color(color);
    let element = if let Some(timed) = timed {
        element.with_timed_transformation(timed)
    } else {
        element.with_transformation(pose)
    };
    div()
        .absolute()
        .left(px(center_x - raster_size / 2.0))
        .top(px(center_y - raster_size / 2.0))
        .size(px(raster_size))
        .child(element)
        .into_any_element()
}

struct WaveAuraDynamics {
    bass: f32,
    mid: f32,
    high: f32,
    energy: f32,
    beat: f32,
    haze_scale: f32,
    base_scale: f32,
    wisps_scale: f32,
    haze_alpha: f32,
    base_alpha: f32,
    wisps_alpha: f32,
    pulse_alpha: f32,
}

fn wave_band_emphasis(value: f32) -> f32 {
    // Live RMS windows spend most of their time in the middle of the normalized
    // range. Expand that range instead of letting every bar of music produce the
    // same gently glowing vapor.
    (value.clamp(0.0, 1.0) * 1.32 - 0.08)
        .clamp(0.0, 1.0)
        .powf(0.82)
}

fn wave_aura_animation_enabled(active: bool, quality: AnimationQuality) -> bool {
    active && quality != AnimationQuality::Eco
}

fn wave_aura_dynamics(
    active: bool,
    bands: (f32, f32, f32),
    intensity: f32,
    pulse: f32,
) -> WaveAuraDynamics {
    let bass = if active {
        wave_band_emphasis(bands.0)
    } else {
        0.0
    };
    let mid = if active {
        wave_band_emphasis(bands.1)
    } else {
        0.0
    };
    let high = if active {
        wave_band_emphasis(bands.2)
    } else {
        0.0
    };
    let beat = if active { pulse.clamp(0.0, 1.0) } else { 0.0 };
    let energy = if active {
        (bass * 0.58 + mid * 0.3 + high * 0.12 + beat * 0.32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let activity = if active { 1.0 } else { 0.56 };

    WaveAuraDynamics {
        bass,
        mid,
        high,
        energy,
        beat,
        haze_scale: 1.0 + bass * 0.12 + high * 0.025 + beat * 0.045,
        base_scale: 1.0 + bass * 0.18 + mid * 0.06 + beat * 0.075,
        wisps_scale: 1.0 + bass * 0.14 + mid * 0.15 + high * 0.07 + beat * 0.105,
        haze_alpha: ((0.24 + energy * 0.56) * intensity * activity).clamp(0.06, 0.78),
        base_alpha: ((0.3 + energy * 0.66) * intensity * activity).clamp(0.07, 0.94),
        wisps_alpha: ((0.27 + mid * 0.3 + high * 0.1 + energy * 0.5) * intensity * activity)
            .clamp(0.07, 1.0),
        pulse_alpha: ((0.04 + bass.powf(1.15) * 0.62 + mid * 0.2 + energy * 0.14 + beat * 0.32)
            * intensity
            * activity)
            .clamp(0.0, 0.94),
    }
}

fn wave_metrics_log_path() -> Option<&'static Path> {
    static PATH: LazyLock<Option<PathBuf>> =
        LazyLock::new(|| std::env::var_os("YANDEXFAST_WAVE_METRICS_LOG").map(PathBuf::from));
    PATH.as_deref()
}

fn rate_limited(current: f32, target: f32, rise_rate: f32, fall_rate: f32, dt: f32) -> f32 {
    let rate = if target > current {
        rise_rate
    } else {
        fall_rate
    };
    let max_delta = rate * dt.max(0.0);
    current + (target - current).clamp(-max_delta, max_delta)
}

fn log_wave_metrics(
    position: f64,
    bands: (f32, f32, f32),
    pulse: f32,
    visual_bands: (f32, f32, f32),
    visual_pulse: f32,
) {
    let Some(path) = wave_metrics_log_path() else {
        return;
    };
    let timestamp_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            file,
            "{{\"ts\":{timestamp_ms},\"position\":{position:.3},\"low\":{:.4},\"mid\":{:.4},\"high\":{:.4},\"pulse\":{:.4},\"vlow\":{:.4},\"vmid\":{:.4},\"vhigh\":{:.4},\"vpulse\":{:.4}}}",
            bands.0,
            bands.1,
            bands.2,
            pulse,
            visual_bands.0,
            visual_bands.1,
            visual_bands.2,
            visual_pulse
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn wave_particles(
    active: bool,
    quality: AnimationQuality,
    viewport_width: f32,
    viewport_height: f32,
    style: AnimationStyle,
    palette: Option<gpui_kit::Hsla>,
    bands: (f32, f32, f32),
    pulse: f32,
    intensity: f32,
    immersive_layout: bool,
    mood_seed: Option<&str>,
) -> AnyElement {
    let motion_rate = match style {
        AnimationStyle::Nebula => 1.0,
        AnimationStyle::Aurora => 0.86,
        AnimationStyle::Comet => 1.18,
        AnimationStyle::Mist => 0.62,
        AnimationStyle::Halo => 1.34,
    };
    let period = |milliseconds: u64| ((milliseconds as f32 / motion_rate).round() as u64).max(1);
    let intensity = intensity.clamp(0.35, 1.35);
    let response_scale = if quality == AnimationQuality::Minimal {
        0.58
    } else {
        1.0
    };
    let bands = if quality == AnimationQuality::Eco {
        (0.0, 0.0, 0.0)
    } else {
        (
            bands.0 * response_scale,
            bands.1 * response_scale,
            bands.2 * response_scale,
        )
    };
    let pulse = if quality == AnimationQuality::Eco {
        0.0
    } else {
        pulse * response_scale
    };
    let mut dynamics = wave_aura_dynamics(active, bands, intensity, pulse);
    let shape_scale = |value: f32, factor: f32| 1.0 + (value - 1.0) * factor;
    match style {
        AnimationStyle::Nebula => {}
        AnimationStyle::Aurora => {
            dynamics.haze_alpha *= 0.92;
            dynamics.base_alpha *= 0.94;
        }
        AnimationStyle::Comet => {
            dynamics.base_alpha = (dynamics.base_alpha * 1.08).min(0.96);
            dynamics.pulse_alpha = (dynamics.pulse_alpha * 1.12).min(0.96);
        }
        AnimationStyle::Mist => {
            dynamics.haze_scale = shape_scale(dynamics.haze_scale, 0.58) * 1.08;
            dynamics.base_scale = shape_scale(dynamics.base_scale, 0.52) * 1.05;
            dynamics.wisps_scale = shape_scale(dynamics.wisps_scale, 0.48) * 1.03;
            dynamics.haze_alpha *= 0.68;
            dynamics.base_alpha *= 0.72;
            dynamics.wisps_alpha *= 0.74;
            dynamics.pulse_alpha *= 0.62;
        }
        AnimationStyle::Halo => {
            dynamics.haze_scale = shape_scale(dynamics.haze_scale, 1.22) * 0.94;
            dynamics.base_scale = shape_scale(dynamics.base_scale, 1.3) * 0.9;
            dynamics.wisps_scale = shape_scale(dynamics.wisps_scale, 1.36) * 0.88;
            dynamics.base_alpha = (dynamics.base_alpha * 1.14).min(0.97);
            dynamics.pulse_alpha = (dynamics.pulse_alpha * 1.2).min(0.97);
        }
    }
    let bass = dynamics.bass;
    let mid = dynamics.mid;
    let high = dynamics.high;
    let energy = dynamics.energy;
    let beat = dynamics.beat;
    let band_total = (bass + mid + high).max(0.001);
    let bass_share = bass / band_total;
    let mid_share = mid / band_total;
    let high_share = high / band_total;
    let spectral_tilt = if active {
        ((high_share - bass_share) * 0.075 + (mid_share - 1.0 / 3.0) * 0.024) * energy
            - beat * 0.045
    } else {
        0.0
    };
    let light_boost = if active {
        energy * 0.05 + high * 0.018
    } else {
        0.0
    };
    let saturation_boost = if active { energy * 0.08 } else { 0.0 };
    let yellow = gpui_kit::Hsla {
        h: 0.13,
        s: 1.0,
        l: 0.56,
        a: 1.0,
    };
    let seed_accent = mood_seed.map(|seed| gpui_kit::Hsla {
        h: seed_hue(seed),
        s: 0.92,
        l: 0.57,
        a: 1.0,
    });
    let accent = seed_accent.or(palette).unwrap_or(yellow);
    let primary = gpui_kit::Hsla {
        h: (accent.h - 0.06 + spectral_tilt).rem_euclid(1.0),
        s: (accent.s + 0.08 + saturation_boost).clamp(0.72, 1.0),
        l: (accent.l + 0.05 + light_boost).clamp(0.5, 0.72),
        a: 1.0,
    };
    let secondary = gpui_kit::Hsla {
        h: (accent.h + 0.82 + spectral_tilt * 1.45).rem_euclid(1.0),
        s: (accent.s * 0.92 + saturation_boost * 0.7).clamp(0.55, 1.0),
        l: (accent.l + 0.1 + light_boost * 0.8).clamp(0.52, 0.75),
        a: 1.0,
    };
    let deep = gpui_kit::Hsla {
        h: (accent.h - 0.015 - spectral_tilt * 0.65).rem_euclid(1.0),
        s: (accent.s * 0.86 + saturation_boost * 0.45).clamp(0.5, 1.0),
        l: (accent.l * 0.86 + light_boost * 0.32).clamp(0.36, 0.6),
        a: 1.0,
    };

    let width = viewport_width.max(1.0);
    let height = viewport_height.max(1.0);
    let estimated_sidebar = if immersive_layout {
        if width < 900.0 {
            84.0
        } else {
            252.0
        }
    } else {
        0.0
    };
    let center_x = if immersive_layout {
        (width + estimated_sidebar) / 2.0
    } else {
        width / 2.0
    };
    let center_y = height * if immersive_layout { 0.52 } else { 0.5 };
    // Diffuse vapor intentionally does not need retina-sharp vector edges. A small
    // raster tile is upscaled as a scene sprite: the Gaussian texture stays soft,
    // while first paint avoids the expensive large-runtime-SVG-filter rasterization
    // that caused a visible freeze when opening Wave on macOS.
    let raster_size = 288.0_f32;
    let style_size_factor = match style {
        AnimationStyle::Nebula => 1.0,
        AnimationStyle::Aurora => 1.04,
        AnimationStyle::Comet => 0.94,
        AnimationStyle::Mist => 1.1,
        AnimationStyle::Halo => 0.86,
    };
    let aura_size =
        (width.min(height) * if immersive_layout { 0.92 } else { 1.72 } * style_size_factor)
            .clamp(360.0, 1600.0);
    let display_scale = aura_size / raster_size;

    let sprite_fps = match quality {
        AnimationQuality::Full => 60.0,
        AnimationQuality::Balanced => 30.0,
        AnimationQuality::Auto => 18.0,
        AnimationQuality::Minimal => 6.0,
        AnimationQuality::Eco => 0.0,
    };
    let animated = wave_aura_animation_enabled(active, quality) && sprite_fps >= 4.0;
    let timed = |transformation: TimedTransformation| animated.then_some(transformation);
    let vapor_pose = |scale: f32, alpha: f32| pose(scale * display_scale, alpha);

    let haze_pose = vapor_pose(dynamics.haze_scale * 1.03, dynamics.haze_alpha);
    let core_outer_pose = vapor_pose(
        dynamics.base_scale * 1.02,
        (dynamics.base_alpha * 2.0 + 0.14).clamp(0.16, 0.76),
    );
    let core_pose = vapor_pose(
        dynamics.base_scale * 0.78,
        (dynamics.base_alpha * 2.4 + 0.18).clamp(0.18, 0.82),
    );
    let base_pose = vapor_pose(dynamics.base_scale, dynamics.base_alpha);
    let wisps_pose = vapor_pose(dynamics.wisps_scale, dynamics.wisps_alpha);
    let pulse_pose = vapor_pose(
        dynamics.wisps_scale * (0.972 + bass * 0.018),
        dynamics.pulse_alpha * 0.48,
    );
    let pulse_peak = vapor_pose(
        dynamics.wisps_scale * (1.018 + bass * 0.11 + mid * 0.045),
        (dynamics.pulse_alpha * 1.48 + energy * 0.08).clamp(0.0, 0.96),
    );

    let haze_x = center_x + width * 0.12;
    let base_x = center_x + width * 0.04;
    let wisps_x = center_x - width * 0.1;
    let pulse_x = center_x + width * 0.02;
    let haze_y = center_y - height * 0.08;
    let base_y = center_y - height * 0.02;
    let wisps_y = center_y + height * 0.08;
    let pulse_y = center_y;

    let mut root = div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(SCRIM_BLACK)
        .opacity(0.8);
    root = root.child(wave_aura_element(
        WaveAuraLayer::Haze,
        deep,
        haze_x,
        haze_y,
        raster_size,
        haze_pose,
        timed(wave_aura_spin(period(27_000), true, haze_pose, sprite_fps)),
    ));
    root = root.child(wave_aura_element(
        WaveAuraLayer::Core,
        primary,
        center_x + width * 0.018,
        center_y + height * 0.025,
        raster_size,
        core_outer_pose,
        timed(wave_aura_spin(
            period(43_000),
            false,
            core_outer_pose,
            sprite_fps,
        )),
    ));
    root = root.child(wave_aura_element(
        WaveAuraLayer::Core,
        accent,
        center_x - width * 0.012,
        center_y - height * 0.018,
        raster_size,
        core_pose,
        timed(wave_aura_spin(period(38_000), true, core_pose, sprite_fps)),
    ));
    root = root.child(wave_aura_element(
        WaveAuraLayer::Base,
        primary,
        base_x,
        base_y,
        raster_size,
        base_pose,
        timed(wave_aura_spin(period(15_500), false, base_pose, sprite_fps)),
    ));
    root = root.child(wave_aura_element(
        WaveAuraLayer::WispsA,
        secondary,
        wisps_x,
        wisps_y,
        raster_size,
        wisps_pose,
        timed(wave_aura_spin(period(9_500), true, wisps_pose, sprite_fps)),
    ));
    root = root.child(wave_aura_element(
        WaveAuraLayer::WispsB,
        primary,
        pulse_x,
        pulse_y,
        raster_size,
        pulse_pose,
        timed(wave_aura_pulse(
            period(2_650),
            pulse_pose,
            pulse_peak,
            sprite_fps,
        )),
    ));

    root.child(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(100.))
            .bg(linear_gradient(
                180.,
                linear_color_stop(color_panel2().opacity(0.0), 0.),
                linear_color_stop(color_panel2().opacity(1.0), 1.),
            )),
    )
    .into_any_element()
}

fn alternate_cover_url(url: &str, size: &str) -> Option<String> {
    let (prefix, current) = url.rsplit_once('/')?;
    let looks_like_size = current.len() >= 5
        && current.contains('x')
        && current.chars().all(|ch| ch.is_ascii_digit() || ch == 'x');
    looks_like_size.then(|| format!("{prefix}/{size}"))
}

fn process_performance_sample() -> (Option<f32>, Option<f32>) {
    #[cfg(target_os = "linux")]
    {
        static LAST: LazyLock<Mutex<Option<(Instant, u64)>>> = LazyLock::new(|| Mutex::new(None));
        let Ok(stat) = fs::read_to_string("/proc/self/stat") else {
            return (None, None);
        };
        let Some(close) = stat.rfind(')') else {
            return (None, None);
        };
        let fields: Vec<&str> = stat[close + 1..].split_whitespace().collect();
        let cpu_jiffies = fields
            .get(11)
            .and_then(|value| value.parse::<u64>().ok())
            .zip(fields.get(12).and_then(|value| value.parse::<u64>().ok()))
            .map(|(user, system)| user + system);
        let memory_mb = fs::read_to_string("/proc/self/statm")
            .ok()
            .and_then(|text| text.split_whitespace().nth(1)?.parse::<u64>().ok())
            .map(|pages| pages as f32 * 4096.0 / (1024.0 * 1024.0));
        let cpu_percent = cpu_jiffies.and_then(|jiffies| {
            let mut last = LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let now = Instant::now();
            let previous = last.replace((now, jiffies));
            previous.map(|(at, previous_jiffies)| {
                let elapsed = now.saturating_duration_since(at).as_secs_f32().max(0.05);
                let ticks = 100.0;
                let cpus = std::thread::available_parallelism()
                    .map(|count| count.get() as f32)
                    .unwrap_or(1.0);
                (jiffies.saturating_sub(previous_jiffies) as f32 / ticks) / elapsed / cpus * 100.0
            })
        });
        (cpu_percent, memory_mb)
    }
    #[cfg(not(target_os = "linux"))]
    {
        (None, None)
    }
}

fn cached_cover_variant(url: &str) -> Option<PathBuf> {
    if let Some(path) = COVER_PATH_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(url)
        .cloned()
    {
        // Cache maintenance может удалить старый файл после превышения лимита.
        // Тогда stale entry убираем и один раз проходим обычный filesystem lookup.
        if path.exists() {
            return Some(path);
        }
        COVER_PATH_CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(url);
    }
    let exact = cover_cache_path(url);
    if exact.exists() {
        COVER_PATH_CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(url.to_string(), exact.clone());
        return Some(exact);
    }
    let found = ["100x100", "120x120", "400x400"].iter().find_map(|size| {
        let alternate = alternate_cover_url(url, size)?;
        let path = cover_cache_path(&alternate);
        path.exists().then_some(path)
    });
    if let Some(path) = found.as_ref() {
        COVER_PATH_CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(url.to_string(), path.clone());
    }
    found
}

fn cover(url: String, size: f32, rounded: bool) -> Div {
    let radius = if rounded {
        size / 2.0
    } else if size <= 96.0 {
        6.0
    } else {
        8.0
    };
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(color_panel2())
        .flex()
        .items_center()
        .justify_center()
        .when(url.is_empty(), |this| {
            this.child(Icon::new(IconName::Music).text_color(color_dim()))
        })
        .when(!url.is_empty(), |this| {
            let image = if let Some(path) = cached_cover_variant(&url) {
                img(path)
            } else {
                img(url)
            };
            this.child(image.object_fit(ObjectFit::Cover).w_full().h_full())
        })
}

fn cover_digest(url: &str) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(url.as_bytes()))
}

fn cover_cache_path(url: &str) -> PathBuf {
    cache_dir()
        .join("covers")
        .join(format!("{}.img", cover_digest(url)))
}

fn auth_stage_background_path() -> PathBuf {
    const STAGE_WEBP: &[u8] = include_bytes!("../assets/auth/stage.webp");
    let path = cache_dir().join("auth-stage.webp");
    let current_len = fs::metadata(&path)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    if current_len != STAGE_WEBP.len() as u64 {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, STAGE_WEBP);
    }
    path
}

fn prune_cache_directory(path: &Path, max_bytes: u64) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = entries
        .filter_map(std::result::Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = entry.metadata().ok()?;
            metadata.is_file().then(|| {
                (
                    path,
                    metadata.len(),
                    metadata.modified().unwrap_or(std::time::UNIX_EPOCH),
                )
            })
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| *size).sum();
    if total <= max_bytes {
        return;
    }
    files.sort_by_key(|(_, _, modified)| *modified);
    for (path, size, _) in files {
        if total <= max_bytes {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

fn spawn_cache_maintenance() {
    std::thread::spawn(|| {
        // Аудио здесь сознательно не трогаем и не создаём: стриминг остаётся memory-only.
        // Обложки и baked wave-текстуры — восстановимый cache, поэтому старые файлы
        // удаляются только после превышения мягкого лимита.
        prune_cache_directory(&cache_dir().join("covers"), 768 * 1024 * 1024);
        prune_cache_directory(&cache_dir().join("wave"), 96 * 1024 * 1024);
    });
}

fn directory_size_mb(path: &Path) -> f64 {
    fn walk(path: &Path) -> u64 {
        let Ok(entries) = fs::read_dir(path) else {
            return 0;
        };
        entries
            .filter_map(std::result::Result::ok)
            .map(|entry| {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path)
                } else {
                    entry.metadata().map(|metadata| metadata.len()).unwrap_or(0)
                }
            })
            .sum()
    }
    walk(path) as f64 / 1024.0 / 1024.0
}

fn cover_failure_path(url: &str) -> PathBuf {
    cache_dir()
        .join("covers")
        .join(format!("{}.fail", cover_digest(url)))
}

fn valid_image_bytes(bytes: &[u8]) -> bool {
    (bytes.len() >= 3 && bytes[..3] == [0xff, 0xd8, 0xff])
        || (bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a])
        || (bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
        || (bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a"))
        || (bytes.len() >= 12 && &bytes[4..8] == b"ftyp")
        || (bytes.len() >= 2 && &bytes[..2] == b"BM")
}

fn cached_cover_valid(path: &Path) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0_u8; 16];
    let Ok(read) = std::io::Read::read(&mut file, &mut header) else {
        return false;
    };
    valid_image_bytes(&header[..read])
}

fn failure_recent(path: &Path, cooldown: Duration) -> bool {
    path.metadata()
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|elapsed| elapsed < cooldown)
}

fn write_cover_failure(path: &Path) {
    let _ = fs::write(path, b"failed");
}

fn download_cover(client: &reqwest::blocking::Client, url: &str, path: PathBuf) -> bool {
    let failure_path = cover_failure_path(url);
    let downloaded = (|| {
        let mut response = client.get(url).send().ok()?;
        if !response.status().is_success() {
            return None;
        }
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut response, &mut bytes).ok()?;
        if bytes.len() <= 100 || !valid_image_bytes(&bytes) {
            return None;
        }
        let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
        fs::write(&tmp, bytes).ok()?;
        fs::rename(&tmp, &path).ok()?;
        Some(())
    })()
    .is_some();

    if downloaded {
        let _ = fs::remove_file(failure_path);
    } else {
        write_cover_failure(&failure_path);
    }
    downloaded
}

// Обложки грузятся маленькими пачками: без ограничения большая библиотека могла бы
// создать тысячи одновременных потоков и уронить приложение ещё до первого экрана.
fn download_cover_batch(client: &reqwest::blocking::Client, urls: &[String]) -> Vec<String> {
    let mut missing = Vec::new();
    for group in urls.chunks(8) {
        let mut handles = Vec::new();
        for url in group {
            let path = cover_cache_path(url);
            if path.exists() && cached_cover_valid(&path) {
                continue;
            }
            if path.exists() {
                let _ = fs::remove_file(&path);
            }
            let client = client.clone();
            let url = url.clone();
            handles.push(std::thread::spawn(move || {
                if download_cover(&client, &url, path) {
                    None
                } else {
                    Some(url)
                }
            }));
        }
        for handle in handles {
            if let Ok(Some(url)) = handle.join() {
                missing.push(url);
            }
        }
    }
    missing
}

fn prefetch_cover_urls(urls: Vec<String>) -> bool {
    let client = reqwest::blocking::Client::builder()
        .user_agent("YandexFast/0.4")
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(8))
        .build();
    let Ok(client) = client else {
        return false;
    };
    let dir = cache_dir().join("covers");
    let _ = fs::create_dir_all(&dir);

    let mut seen = HashSet::new();
    let urls: Vec<String> = urls
        .into_iter()
        .filter(|url| !url.is_empty() && seen.insert(url.clone()))
        .take(240)
        .collect();
    let urls: Vec<String> = {
        let mut in_flight = COVER_PREFETCH_IN_FLIGHT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        urls.into_iter()
            .filter(|url| in_flight.insert(url.clone()))
            .collect()
    };
    if urls.is_empty() {
        return false;
    }

    let (deferred, ready): (Vec<String>, Vec<String>) = urls
        .iter()
        .cloned()
        .partition(|url| failure_recent(&cover_failure_path(url), Duration::from_secs(45)));

    let mut retry = download_cover_batch(&client, &ready);
    retry.extend(deferred);
    retry.sort();
    retry.dedup();
    let retry_scheduled = !retry.is_empty();
    if retry_scheduled {
        // Let the first successful batch repaint immediately; transient failures retry quietly
        // in detached passes instead of delaying every other cover behind them.
        let retry: Vec<String> = retry.into_iter().take(100).collect();
        for delay in [18_u64, 60_u64] {
            let retry_client = client.clone();
            let retry_urls = retry.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(delay));
                let pending: Vec<String> = retry_urls
                    .into_iter()
                    .take(80)
                    .filter(|url| !cached_cover_valid(&cover_cache_path(url)))
                    .collect();
                download_cover_batch(&retry_client, &pending);
            });
        }
    }

    let mut in_flight = COVER_PREFETCH_IN_FLIGHT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for url in urls {
        in_flight.remove(&url);
    }
    retry_scheduled
}

fn cover_urls_for_tracks(tracks: &[Track]) -> Vec<String> {
    // Для строк списка достаточно 100x100. Большая 400x400 обложка нужна только
    // текущему треку/detail-hero и загружается точечно, чтобы не удваивать трафик
    // на больших коллекциях.
    tracks.iter().map(|t| t.cover_url("100x100")).collect()
}

#[derive(Clone)]
enum TrackRowQueue {
    Snapshot(Arc<Vec<Track>>),
    LikedLibrary,
}

// Аудио живёт только в памяти декодера/progressive-буфера. Намеренно не пишем даже
// временный файл: офлайн-скачивание треков в этом клиенте запрещено.
struct PreparedAudio {
    data: AudioData,
    info: StreamInfo,
    stream_position: Option<f64>,
    stream_finished: bool,
}

fn prepare_audio(
    token: String,
    track: Track,
    lossless: bool,
    efficient: bool,
    progressive: bool,
) -> Result<PreparedAudio> {
    let client = YandexClient::new(token);
    let mut stream_position = track.stream_position_sec;
    let mut stream_finished = track.stream_finished;
    if track.remember_position && stream_position.is_none() {
        // Search-секции глав часто содержат rememberPosition, но не содержат streamProgress.
        // Для них догружаем карточку трека, иначе прямой запуск главы из поиска
        // всегда начинался бы с нуля несмотря на прогресс в официальных клиентах.
        if let Ok(fresh) = client.track(&track.id) {
            stream_position = fresh.stream_position_sec;
            stream_finished = fresh.stream_finished;
        }
    }
    let info = client.stream_info(&track.id, lossless, efficient)?;
    let data = if progressive {
        let response = client.open_stream(&info.url)?;
        let byte_len = response.content_length();
        let restart_client = client.clone();
        let restart_url = info.url.clone();
        let restart: Arc<crate::player::RestartFactory> = Arc::new(move |offset| {
            restart_client
                .open_stream_range(&restart_url, offset)
                .map(|response| Box::new(response) as Box<dyn std::io::Read + Send>)
                .map_err(|err| std::io::Error::other(err.to_string()))
        });
        AudioData::progressive_with_restart(response, byte_len, restart)
    } else {
        AudioData::memory(client.fetch_stream_bytes(&info.url)?.into())
    };
    Ok(PreparedAudio {
        data,
        info,
        stream_position,
        stream_finished,
    })
}

fn normalize_envelope(values: Vec<f32>) -> Vec<f32> {
    if values.is_empty() {
        return values;
    }
    let mut sorted = values.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let percentile = sorted[(sorted.len() * 95 / 100).min(sorted.len() - 1)].max(0.0001);
    values
        .into_iter()
        .map(|value| (value / percentile).clamp(0.0, 1.0).powf(0.68))
        .collect()
}

fn shape_envelope(values: Vec<f32>, attack: f32, release: f32) -> Vec<f32> {
    let mut shaped = Vec::with_capacity(values.len());
    let mut current = 0.0_f32;
    for target in values {
        let alpha = if target > current { attack } else { release };
        current += (target - current) * alpha.clamp(0.0, 1.0);
        shaped.push(current);
    }
    shaped
}

fn analyze_audio_envelope(data: AudioData) -> Option<AudioEnvelope> {
    let byte_len = data.byte_len();
    let builder = rodio::Decoder::builder().with_data(data);
    let builder = if let Some(byte_len) = byte_len {
        builder.with_byte_len(byte_len)
    } else {
        builder
    };
    // Envelope analysis only reads the first seconds sequentially. Keep the
    // probe non-seekable: otherwise MP3 duration discovery seeks to the end of
    // a progressive network stream and needlessly triggers two Range restarts.
    // `with_byte_len` intentionally re-enables seeking, so this must come last.
    let builder = builder.with_seekable(false);
    let mut decoder = builder.build().ok()?;
    let channels = usize::from(decoder.channels().get());
    let sample_rate = decoder.sample_rate().get() as usize;
    let fps = 12.0_f32;
    let window = ((sample_rate * channels) as f32 / fps).max(32.0) as usize;
    let mut low = Vec::new();
    let mut mid = Vec::new();
    let mut high = Vec::new();
    let mut sumsq = 0.0_f32;
    let mut diff_sum = 0.0_f32;
    let mut crossings = 0_usize;
    let mut count = 0_usize;
    let mut previous = 0.0_f32;
    let mut processed_samples = 0_usize;
    // Для envelope достаточно первых 45 секунд. Без этого анализ
    // progressive-потока декодировал весь трек в фоне и держал лишнюю CPU-нагрузку
    // почти всё время прослушивания, хотя визуально поздние значения почти не важны.
    let max_samples = sample_rate.saturating_mul(channels).saturating_mul(45);

    for sample in &mut decoder {
        processed_samples += 1;
        sumsq += sample * sample;
        diff_sum += (sample - previous).abs();
        if sample.signum() != previous.signum() && sample.abs() > 0.0005 {
            crossings += 1;
        }
        previous = sample;
        count += 1;
        if count == window {
            let denom = count as f32;
            let rms = (sumsq / denom).sqrt();
            let transient = (diff_sum / denom) * 4.0;
            let zcr = crossings as f32 / denom * 24.0;
            low.push((rms * (1.15 - zcr.min(0.7))).max(0.0));
            mid.push(rms + transient * 0.25);
            high.push(transient + zcr * rms);
            sumsq = 0.0;
            diff_sum = 0.0;
            crossings = 0;
            count = 0;
        }
        if processed_samples >= max_samples {
            break;
        }
    }
    if low.len() < 8 {
        return None;
    }
    let low = normalize_envelope(low);
    Some(AudioEnvelope {
        low: shape_envelope(low, 0.46, 0.16),
        mid: shape_envelope(normalize_envelope(mid), 0.42, 0.18),
        high: shape_envelope(normalize_envelope(high), 0.5, 0.22),
        fps,
    })
}

fn localized_interface_text<'a>(
    language: InterfaceLanguage,
    russian: &'a str,
    english: &'a str,
) -> &'a str {
    match language {
        InterfaceLanguage::Russian => russian,
        InterfaceLanguage::English => english,
        InterfaceLanguage::Kazakh => kazakh_text(russian).unwrap_or(russian),
        InterfaceLanguage::Uzbek => uzbek_text(russian).unwrap_or(russian),
    }
}

impl YandexFast {
    fn apply_component_theme(window: &mut Window, cx: &mut Context<Self>, light: bool) {
        Theme::change(
            if light {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            Some(window),
            cx,
        );
        Theme::update(cx, |theme| {
            theme.font_family = "Inter".into();
            theme.primary = color_yellow();
            theme.primary_hover = color_yellow_hover();
            theme.primary_active = color_yellow_pressed();
            theme.primary_foreground = ON_YELLOW;
            theme.button_primary = color_yellow();
            theme.button_primary_hover = color_yellow_hover();
            theme.button_primary_active = color_yellow_pressed();
            theme.button_primary_foreground = ON_YELLOW;
            theme.accent = color_yellow().opacity(0.18);
            theme.accent_foreground = color_accent_text();
            theme.link = color_accent_text();
            theme.caret = color_accent_text();
            theme.ring = color_yellow().opacity(0.55);
            theme.selection = color_yellow().opacity(0.28);
            theme.progress_bar = color_yellow();
            theme.list_hover = color_fg().opacity(0.08);
            theme.radius = px(8.);
            theme.radius_lg = px(16.);
            theme.window_radius = px(16.);
        });
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.set_window_title("YandexFast");
        let mut settings = load_settings();
        if settings.eq_preset == EqPreset::LegacyVocal {
            settings.eq_preset = EqPreset::Club;
        }
        let interface_language =
            InterfaceLanguage::resolve(&settings.interface_language, settings.english_ui);
        LIGHT_THEME.store(settings.light_theme, Ordering::Relaxed);
        Self::apply_component_theme(window, cx, settings.light_theme);
        let root_focus = cx.focus_handle().tab_stop(true);
        root_focus.focus(window, cx);
        #[cfg(target_os = "windows")]
        let native_hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            window
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => {
                        Some(handle.hwnd.get() as *mut std::ffi::c_void)
                    }
                    _ => None,
                })
        };
        #[cfg(not(target_os = "windows"))]
        let native_hwnd = None;

        let (notification_action_tx, notification_action_rx) = mpsc::channel();
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(localized_interface_text(
                    interface_language,
                    "OAuth-токен Яндекс Музыки",
                    "Yandex Music OAuth token",
                ))
                .masked(true)
        });
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Трек, альбом, исполнитель",
                "Track, album, artist",
            ))
        });
        let command_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Действие, трек, плейлист, настройка… · Ctrl+N/P",
                "Action, track, playlist, setting… · Ctrl+N/P",
            ))
        });
        let playlist_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Название плейлиста",
                "Playlist name",
            ))
        });
        let playlist_rename_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Новое название",
                "New name",
            ))
        });
        let playlist_meta_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Описание плейлиста",
                "Playlist description",
            ))
        });
        let playlist_cover_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Путь к PNG/JPEG обложке",
                "Path to PNG/JPEG cover",
            ))
        });
        let import_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Путь к JSON/CSV/TXT плейлиста",
                "Path to JSON/CSV/TXT playlist",
            ))
        });
        let detail_filter_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Поиск в списке треков",
                "Search track list",
            ))
        });
        let library_filter_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(localized_interface_text(
                interface_language,
                "Фильтр коллекции",
                "Collection filter",
            ))
        });
        let volume_slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .default_value(settings.volume * 100.)
        });
        let seek_slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(1000.)
                .step(1.)
                .default_value(0.)
        });
        let initial_custom_eq_bands = if settings.eq_preset == EqPreset::Custom
            && settings
                .eq_custom_bands_db
                .iter()
                .all(|value| value.abs() < f32::EPSILON)
            && settings
                .eq_bands_db
                .iter()
                .any(|value| value.abs() >= f32::EPSILON)
        {
            settings.eq_bands_db
        } else {
            settings.eq_custom_bands_db
        };
        let initial_custom_eq_preamp = if settings.eq_preset == EqPreset::Custom
            && (settings.eq_custom_preamp - 1.0).abs() < f32::EPSILON
            && (settings.eq_preamp - 1.0).abs() >= f32::EPSILON
        {
            settings.eq_preamp
        } else {
            settings.eq_custom_preamp
        }
        .clamp(0.5, 1.5);
        let initial_eq_bands = if settings.eq_preset == EqPreset::Custom {
            initial_custom_eq_bands
        } else if settings.eq_preset != EqPreset::Default
            && settings
                .eq_bands_db
                .iter()
                .all(|value| value.abs() < f32::EPSILON)
        {
            settings.eq_preset.bands_db()
        } else {
            settings.eq_bands_db
        };
        let initial_eq_preamp = if settings.eq_preset == EqPreset::Custom {
            initial_custom_eq_preamp
        } else {
            settings.eq_preamp.clamp(0.5, 1.5)
        };
        let eq_sliders = initial_eq_bands
            .iter()
            .map(|value| {
                cx.new(|_| {
                    SliderState::new()
                        .min(-12.)
                        .max(12.)
                        .step(0.1)
                        .default_value(*value)
                })
            })
            .collect::<Vec<_>>();
        let eq_preamp_slider = cx.new(|_| {
            SliderState::new()
                .min(0.5)
                .max(1.5)
                .step(0.01)
                .default_value(initial_eq_preamp)
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe_in(
            &search_input,
            window,
            |this, state, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    this.query = state.read(cx).value().to_string();
                    this.search_generation = this.search_generation.wrapping_add(1);
                    this.suggest_generation = this.suggest_generation.wrapping_add(1);
                    let generation = this.search_generation;
                    let suggest_generation = this.suggest_generation;
                    let suggest_query = this.query.trim().to_string();
                    if suggest_query.chars().count() >= 2 && !this.token.is_empty() {
                        let token = this.token.clone();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(160))
                                .await;
                            let suggestions = cx
                                .background_spawn(async move {
                                    YandexClient::new(token)
                                        .search_suggestions(&suggest_query)
                                        .unwrap_or_default()
                                })
                                .await;
                            this.update(cx, |this, cx| {
                                if this.suggest_generation == suggest_generation {
                                    this.search_suggestions = suggestions;
                                    cx.notify();
                                }
                            })
                            .ok();
                        })
                        .detach();
                    } else {
                        this.search_suggestions.clear();
                    }
                    if this.query.trim().chars().count() < 2 {
                        this.search_loading = false;
                        if this.query.trim().is_empty() {
                            this.search_results = None;
                        }
                    } else {
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(550))
                                .await;
                            this.update(cx, |this, cx| {
                                if this.search_generation == generation
                                    && this.query.trim().chars().count() >= 2
                                {
                                    this.perform_search(cx);
                                }
                            })
                            .ok();
                        })
                        .detach();
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.perform_search(cx),
                _ => {}
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &command_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.run_first_command_palette_item(cx);
                    this.root_focus.focus(window, cx);
                } else if matches!(event, InputEvent::Change) {
                    this.command_index = 0;
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &detail_filter_input,
            window,
            |_, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &library_filter_input,
            window,
            |_, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        ));
        subscriptions.push(
            cx.subscribe(
                &volume_slider,
                |this, _, event: &SliderEvent, cx| match event {
                    SliderEvent::Change(value) => {
                        this.volume = value.start() / 100.0;
                        this.player.volume(this.volume);
                        this.publish_media_transport_state();
                        cx.notify();
                    }
                    SliderEvent::Release(value) => {
                        this.volume = value.start() / 100.0;
                        this.player.volume(this.volume);
                        this.publish_media_transport_state();
                        // Drag по volume присылает Change почти на каждый пиксель.
                        // Настройку пишем только один раз на release, а не десятки
                        // JSON-файлов за один жест.
                        this.persist_settings();
                        cx.notify();
                    }
                },
            ),
        );
        subscriptions.push(
            cx.subscribe(&eq_preamp_slider, |this, _, event: &SliderEvent, cx| {
                let value = match event {
                    SliderEvent::Change(value) | SliderEvent::Release(value) => value.start(),
                };
                this.eq_preamp = value.clamp(0.5, 1.5);
                this.eq_custom_preamp = this.eq_preamp;
                this.eq_preset = EqPreset::Custom;
                this.apply_equalizer();
                if matches!(event, SliderEvent::Release(_)) {
                    this.persist_settings();
                }
                cx.notify();
            }),
        );
        for (index, eq_slider) in eq_sliders.iter().enumerate() {
            subscriptions.push(
                cx.subscribe(eq_slider, move |this, _, event: &SliderEvent, cx| {
                    let value = match event {
                        SliderEvent::Change(value) | SliderEvent::Release(value) => value.start(),
                    };
                    this.eq_bands_db[index] = value.clamp(-12.0, 12.0);
                    this.eq_custom_bands_db = this.eq_bands_db;
                    this.eq_preset = EqPreset::Custom;
                    this.apply_equalizer();
                    if matches!(event, SliderEvent::Release(_)) {
                        this.persist_settings();
                    }
                    cx.notify();
                }),
            );
        }
        subscriptions.push(cx.subscribe(
            &seek_slider,
            |this, _, event: &SliderEvent, cx| match event {
                SliderEvent::Change(_) => {
                    this.seek_dragging = true;
                    cx.notify();
                }
                SliderEvent::Release(value) => {
                    this.seek_dragging = false;
                    if this.duration > 0.0 {
                        this.player
                            .seek((value.start() as f64 / 1000.0) * this.duration);
                    }
                    cx.notify();
                }
            },
        ));

        spawn_cache_maintenance();
        let update_rx = if settings.auto_update {
            spawn_update_check()
        } else {
            mpsc::channel().1
        };
        let initial_update_status = if settings.auto_update {
            UpdateEvent::Checking
        } else {
            UpdateEvent::Disabled
        };
        let mut app = Self {
            root_focus,
            token_input,
            search_input,
            search_input_hovered: false,
            command_input,
            command_palette_visible: false,
            command_index: 0,
            context_menu: None,
            track_modal: None,
            track_modal_generation: 0,
            mini_player: false,
            mini_player_expanded: settings.mini_player_expanded,
            mini_player_requested: settings.mini_player,
            normal_window_size: None,
            window_width: if settings.window_width > 0.0 {
                settings.window_width
            } else {
                1280.0
            },
            window_height: if settings.window_height > 0.0 {
                settings.window_height
            } else {
                800.0
            },
            observed_window_size: None,
            window_size_changed_at: None,
            shortcut_hint_mode: None,
            shortcut_hints_since: None,
            playlist_input,
            playlist_rename_input,
            playlist_meta_input,
            playlist_cover_input,
            import_input,
            detail_filter_input,
            library_filter_input,
            volume_slider,
            seek_slider,
            eq_sliders,
            eq_preamp_slider,
            token: String::new(),
            account: None,
            page: Page::Home,
            page_transition_epoch: 0,
            return_page: Page::Home,
            nav_history: Vec::new(),
            nav_forward: Vec::new(),
            library_tab: LibraryTab::Overview,
            home_trends_tab: false,
            podcast_filter: PodcastShelfFilter::All,
            query: String::new(),
            search_generation: 0,
            suggest_generation: 0,
            search_suggestions: Vec::new(),
            detail_generation: 0,
            connecting: false,
            home_loading: false,
            home_failed: false,
            library_loading: false,
            library_failed: false,
            library_generation: 0,
            library_retry_count: 0,
            create_playlist_public: false,
            liked_tracks_loading: false,
            liked_tracks_autoplay_pending: false,
            liked_tracks_retry_after: None,
            liked_tracks_scroll: UniformListScrollHandle::new(),
            search_loading: false,
            detail_loading: false,
            wave_loading: false,
            wave_prefetch_start_pending: false,
            wave_autoplay_after_load: false,
            home: None,
            loved_releases: Vec::new(),
            loved_releases_loading: false,
            library: None,
            search_results: None,
            search_filter: SearchFilter::All,
            detail: None,
            wave_tracks: Vec::new(),
            wave_session_id: None,
            wave_seed: None,
            wave_settings_open: false,
            wave_settings: None,
            wave_settings_loading: false,
            wave_settings_failed: false,
            wave_batch_by_track: HashMap::new(),
            wave_visual_low: 0.0,
            wave_visual_mid: 0.0,
            wave_visual_high: 0.0,
            wave_visual_pulse: 0.0,
            wave_visual_updated_at: Instant::now(),
            stations: Vec::new(),
            stations_loading: false,
            wave_radio_started: false,
            wave_refill_loading: false,
            wave_focus_mode: false,
            queue: Vec::new(),
            queue_is_wave: false,
            queue_index: None,
            queue_selected: HashSet::new(),
            queue_selection_anchor: None,
            queue_dragging: None,
            detail_selected: HashSet::new(),
            detail_selection_anchor: None,
            detail_dragging: None,
            detail_drag_from: None,
            detail_drag_original: None,
            detail_drag_playlist: None,
            focused_track_index: None,
            swipe_x: 0.0,
            swipe_y: 0.0,
            current_track: None,
            generation: 0,
            position: 0.0,
            position_save_last: 0.0,
            position_sync_last: 0.0,
            playback_positions: load_playback_positions(),
            listen_recorded_generation: 0,
            pending_resume_position: None,
            duration: 0.0,
            paused: false,
            player_empty: true,
            playback_intent_paused: true,
            audio_output_failed: false,
            audio_loading: false,
            stream_quality_label: String::new(),
            audio_envelope: None,
            audio_buffer_probe: None,
            last_buffer_percent: 0,
            audio_prefetch_keys: HashSet::new(),
            audio_prefetch_cache: HashMap::new(),
            stream_recovery_attempts: HashMap::new(),
            volume: settings.volume,
            muted_volume: None,
            lossless: settings.lossless,
            efficient: settings.efficient,
            animation_quality: settings.animation_quality,
            animation_style: settings.animation_style,
            cover_palette: None,
            cover_palette_track_id: None,
            playback_speed: settings.playback_speed,
            eq_preset: settings.eq_preset,
            eq_bands_db: initial_eq_bands,
            eq_preamp: initial_eq_preamp,
            eq_custom_bands_db: initial_custom_eq_bands,
            eq_custom_preamp: initial_custom_eq_preamp,
            eq_enabled: settings.eq_enabled,
            eq_preset_menu_open: false,
            crossfade_enabled: settings.crossfade_enabled,
            crossfade_seconds: settings.crossfade_seconds.clamp(0.4, 6.0),
            prefetch_mode: settings.prefetch_mode,
            background_intensity: settings.background_intensity.clamp(0.35, 1.35),
            crossfade_triggered_generation: 0,
            sleep_timer: None,
            sleep_fade_active: false,
            history: local::load_history(),
            stats: local::load_stats(),
            recent_searches: local::load_recent_searches(),
            bookmarks: local::load_bookmarks(),
            sidebar_order: normalized_sidebar_order(&settings.sidebar_order),
            pinned_playlists: settings.pinned_playlists.clone(),
            pinned_albums: settings.pinned_albums.clone(),
            pinned_artists: settings.pinned_artists.clone(),
            library_sort: settings.library_sort,
            last_changelog_version: settings.last_changelog_version.clone(),
            changelog_visible: settings.onboarding_seen
                && settings.last_changelog_version != latest_changelog().0,
            onboarding_seen: settings.onboarding_seen,
            onboarding_visible: !settings.onboarding_seen,
            interface_language,
            light_theme: settings.light_theme,
            debug_overlay: settings.debug_overlay,
            debug_frame_count: 0,
            debug_fps: 0.0,
            debug_cpu_percent: None,
            debug_memory_mb: None,
            debug_measured_at: Instant::now(),
            output_device: settings.output_device.clone(),
            output_devices: Vec::new(),
            cover_cache_mb: 0.0,
            wave_cache_mb: 0.0,
            cache_sizes_loading: false,
            compact_sidebar: settings.compact_sidebar,
            sidebar_collapsed: settings.sidebar_collapsed,
            sidebar_hovered: false,
            compact_tracklist: settings.compact_tracklist,
            shortcut_hints: settings.shortcut_hints,
            player_bar_visual: settings.player_bar_visual,
            auto_update: settings.auto_update,
            shuffle: false,
            repeat: RepeatMode::Off,
            liked_ids: HashSet::new(),
            disliked_ids: HashSet::new(),
            liked_playlist_keys: HashSet::new(),
            player: PlayerHandle::new(),
            media: MediaIntegration::new(native_hwnd),
            tray: TrayIntegration::new(interface_language.code()),
            global_hotkeys: GlobalHotkeys::new(),
            media_track_id: None,
            last_notified_track_id: None,
            pending_track_notification: None,
            notification_action_tx,
            notification_action_rx,
            window_activation_requested: false,
            status: localized_interface_text(interface_language, "Готов", "Ready").into(),
            error: None,
            error_at: None,
            notice: None,
            notice_at: None,
            seek_dragging: false,
            device_code: None,
            lyrics: None,
            lyrics_track_id: None,
            lyrics_loading: false,
            now_playing_sync_lyrics: false,
            now_playing_play_queue: false,
            lyrics_large_mode: settings.lyrics_large_mode,
            word_synced_lyrics: settings.word_synced_lyrics,
            lyrics_offsets: settings.lyrics_offsets.clone(),
            track_notifications: settings.track_notifications,
            update_rx,
            update_status: initial_update_status,
            viewport_width: 1440.0,
            viewport_height: 900.0,
            _subscriptions: subscriptions,
        };
        app.player.volume(app.volume);
        app.player.speed(app.playback_speed);
        app.apply_equalizer();
        app.player
            .crossfade(app.crossfade_enabled, app.crossfade_seconds);
        app.player.output_device(app.output_device.clone());
        app.start_clock(cx);
        app.refresh_visual_cache_sizes(cx);
        if let Some(token) = load_token() {
            // token нужен синхронно уже до завершения account(): в первую секунду
            // deep link из argv/on_open_urls может запросить трек по API.
            app.token = token.clone();
            app.connect_token(token, false, cx);
        }
        app
    }

    fn start_clock(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut delay = Duration::from_millis(250);
            loop {
                cx.background_executor().timer(delay).await;
                match this.update(cx, |this, cx| this.tick(cx)) {
                    Ok(next_delay) => delay = next_delay,
                    Err(_) => break,
                }
            }
        })
        .detach();
    }

    fn show_error(&mut self, error: String) {
        self.error = Some(humanize_error(error));
        self.error_at = Some(Instant::now());
    }

    fn show_notice(&mut self, notice: String) {
        self.notice = Some(notice);
        self.notice_at = Some(Instant::now());
    }

    fn effective_animation_quality(&self) -> AnimationQuality {
        match self.animation_quality {
            AnimationQuality::Auto if software_rendering() => AnimationQuality::Eco,
            // Auto intentionally не включает continuous Full даже на GPU: на реальном
            // Mac самым дорогим оказался не один repaint, а постоянный compositing
            // анимированного фона. Balanced оставляет плавное вращение scene-sprites
            // и живой музыкальный пульс без максимального fps.
            AnimationQuality::Auto => AnimationQuality::Balanced,
            quality => quality,
        }
    }

    fn navigation_hints_visible(&self) -> bool {
        matches!(
            self.shortcut_hint_mode,
            Some(ShortcutHintMode::All | ShortcutHintMode::Navigation)
        )
    }

    fn playback_hints_visible(&self) -> bool {
        matches!(
            self.shortcut_hint_mode,
            Some(ShortcutHintMode::All | ShortcutHintMode::Playback)
        )
    }

    fn wave_audio_bands(&self) -> (f32, f32, f32) {
        let fallback = self
            .audio_envelope
            .as_ref()
            .map(|envelope| envelope.bands(self.position, 0))
            .unwrap_or((0.38, 0.34, 0.3));
        if self.paused || self.player_empty {
            return (0.0, 0.0, 0.0);
        }
        let live = self.player.live_bands();
        if live.0 + live.1 + live.2 < 0.015 {
            return fallback;
        }
        // Live PCM must dominate the visual reaction. The offline envelope stays
        // only as a tiny stabilizer; the previous stronger blend made different
        // moments of the track look almost identical.
        (
            live.0 * 0.94 + fallback.0 * 0.06,
            live.1 * 0.94 + fallback.1 * 0.06,
            live.2 * 0.94 + fallback.2 * 0.06,
        )
    }

    fn wave_audio_pulse(&self) -> f32 {
        if self.paused || self.player_empty {
            0.0
        } else {
            self.player.live_pulse()
        }
    }

    fn update_wave_visual_envelope(&mut self) {
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.wave_visual_updated_at)
            .as_secs_f32()
            .clamp(0.02, 0.25);
        self.wave_visual_updated_at = now;
        let (low, mid, high) = self.wave_audio_bands();
        let pulse = self.wave_audio_pulse();
        // Музыкальный анализ обновляется окнами около 100 мс. Подавать эти
        // скачки напрямую в alpha/scale больших спрайтов нельзя: даже при
        // continuous rotation это выглядит как резкий строб. Ограничиваем
        // скорость визуального envelope, сохраняя быстрый отклик на атаку
        // и более мягкий спад после неё.
        self.wave_visual_low = rate_limited(self.wave_visual_low, low, 0.35, 0.18, dt);
        self.wave_visual_mid = rate_limited(self.wave_visual_mid, mid, 0.35, 0.18, dt);
        self.wave_visual_high = rate_limited(self.wave_visual_high, high, 0.35, 0.18, dt);
        self.wave_visual_pulse = rate_limited(self.wave_visual_pulse, pulse, 0.55, 0.3, dt);
    }

    fn wave_visual_bands(&self) -> (f32, f32, f32) {
        (
            self.wave_visual_low,
            self.wave_visual_mid,
            self.wave_visual_high,
        )
    }

    fn audio_buffer_fraction(&self) -> f32 {
        self.audio_buffer_probe
            .as_ref()
            .and_then(AudioData::buffered_fraction)
            .unwrap_or(if self.audio_loading { 0.0 } else { 1.0 })
    }

    fn persist_settings(&self) {
        save_settings(AppSettings {
            lossless: self.lossless,
            efficient: self.efficient,
            volume: self.volume,
            animation_quality: self.animation_quality,
            animation_style: self.animation_style,
            playback_speed: self.playback_speed,
            eq_preset: self.eq_preset,
            eq_bands_db: self.eq_bands_db,
            eq_preamp: self.eq_preamp,
            eq_custom_bands_db: self.eq_custom_bands_db,
            eq_custom_preamp: self.eq_custom_preamp,
            eq_enabled: self.eq_enabled,
            crossfade_enabled: self.crossfade_enabled,
            crossfade_seconds: self.crossfade_seconds,
            prefetch_mode: self.prefetch_mode,
            background_intensity: self.background_intensity,
            sidebar_order: normalized_sidebar_order(&self.sidebar_order),
            pinned_playlists: self.pinned_playlists.clone(),
            pinned_albums: self.pinned_albums.clone(),
            pinned_artists: self.pinned_artists.clone(),
            library_sort: self.library_sort,
            last_changelog_version: self.last_changelog_version.clone(),
            onboarding_seen: self.onboarding_seen,
            interface_language: self.interface_language.code().into(),
            english_ui: self.interface_language == InterfaceLanguage::English,
            light_theme: self.light_theme,
            debug_overlay: self.debug_overlay,
            output_device: self.output_device.clone(),
            mini_player: self.mini_player,
            mini_player_expanded: self.mini_player_expanded,
            compact_sidebar: self.compact_sidebar,
            sidebar_collapsed: self.sidebar_collapsed,
            compact_tracklist: self.compact_tracklist,
            shortcut_hints: self.shortcut_hints,
            player_bar_visual: self.player_bar_visual,
            lyrics_large_mode: self.lyrics_large_mode,
            word_synced_lyrics: self.word_synced_lyrics,
            lyrics_offsets: self.lyrics_offsets.clone(),
            track_notifications: self.track_notifications,
            auto_update: self.auto_update,
            window_width: self.window_width,
            window_height: self.window_height,
        });
    }

    fn set_animation_quality(&mut self, quality: AnimationQuality, cx: &mut Context<Self>) {
        self.animation_quality = quality;
        self.persist_settings();
        cx.notify();
    }

    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.update_status,
            UpdateEvent::Checking | UpdateEvent::Downloading { .. }
        ) {
            return;
        }
        self.update_rx = spawn_update_check();
        self.update_status = UpdateEvent::Checking;
        cx.notify();
    }

    fn apply_update_event(&mut self, event: UpdateEvent) {
        if let UpdateEvent::Installed { version, .. } = &event {
            self.show_notice(format!(
                "Обновление {version} установлено. Перезапустите приложение."
            ));
        }
        self.update_status = event;
    }

    fn restart_after_update(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = crate::updater::restart_updated_app() {
            self.show_error(format!("Не удалось перезапустить приложение: {error:#}"));
            cx.notify();
        }
    }

    fn update_status_text(&self) -> String {
        match &self.update_status {
            UpdateEvent::Disabled => "Автообновление отключено в dev-сборке".into(),
            UpdateEvent::UnsupportedPlatform => {
                "Для этой платформы нет готовой сборки обновления".into()
            }
            UpdateEvent::Checking => "Проверка обновлений…".into(),
            UpdateEvent::Downloading { percent } => match percent {
                Some(percent) => format!("Скачивание и установка обновления: {percent}%"),
                None => "Скачивание и установка обновления…".into(),
            },
            UpdateEvent::UpToDate { version } => format!("Установлена актуальная версия {version}"),
            UpdateEvent::Installed { version, notes } => {
                let notes = notes
                    .as_deref()
                    .map(str::trim)
                    .filter(|notes| !notes.is_empty())
                    .map(|notes| {
                        format!(
                            "\n\nЧто нового:\n{}",
                            notes.lines().take(8).collect::<Vec<_>>().join("\n")
                        )
                    })
                    .unwrap_or_default();
                format!("Версия {version} установлена — нужен перезапуск{notes}")
            }
            UpdateEvent::Error(error) => error.clone(),
        }
    }

    fn sleep_timer_label(&self) -> String {
        match self.sleep_timer {
            Some(SleepTimer::At(at)) => {
                let seconds = at.saturating_duration_since(Instant::now()).as_secs();
                format!("Сон через {}:{:02}", seconds / 60, seconds % 60)
            }
            Some(SleepTimer::EndOfTrack) if self.sleep_fade_active => {
                "Остановка после трека/главы · звук затухает".into()
            }
            Some(SleepTimer::EndOfTrack) => "Остановка после текущего трека/главы".into(),
            None => "Таймер сна выключен".into(),
        }
    }

    fn set_sleep_timer(&mut self, minutes: Option<u64>, cx: &mut Context<Self>) {
        self.sleep_timer = minutes
            .map(|minutes| SleepTimer::At(Instant::now() + Duration::from_secs(minutes * 60)));
        self.sleep_fade_active = false;
        self.player.cancel_sleep_fade();
        cx.notify();
    }

    fn set_output_device(&mut self, device: Option<String>, cx: &mut Context<Self>) {
        self.output_device = device;
        self.player.output_device(self.output_device.clone());
        self.persist_settings();
        if self.current_track.is_some() && self.queue_index.is_some() {
            // cpal/rodio не умеет переносить уже открытый stream на другое устройство.
            // Перезапускаем текущий трек с той же позиции: это короткая пауза,
            // но устройство реально переключается сразу, а не только со следующего трека.
            self.pending_resume_position = Some(self.position.max(0.0));
            self.play_current(cx);
            self.show_notice("Устройство переключено, трек продолжен с текущей позиции".into());
        } else {
            self.show_notice("Устройство вывода выбрано".into());
        }
        cx.notify();
    }

    fn set_playback_speed(&mut self, speed: f32, cx: &mut Context<Self>) {
        self.playback_speed = speed.clamp(0.75, 2.0);
        self.player.speed(self.playback_speed);
        self.persist_settings();
        cx.notify();
    }

    fn apply_equalizer(&self) {
        if self.eq_enabled {
            self.player.eq(self.eq_bands_db);
            self.player.preamp(self.eq_preamp);
        } else {
            self.player.eq([0.0; 10]);
            self.player.preamp(1.0);
        }
    }

    fn set_eq_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.eq_enabled = enabled;
        self.apply_equalizer();
        self.persist_settings();
        cx.notify();
    }

    fn set_eq_preset(&mut self, preset: EqPreset, window: &mut Window, cx: &mut Context<Self>) {
        self.eq_preset = preset;
        if preset == EqPreset::Custom {
            self.eq_bands_db = self.eq_custom_bands_db;
            self.eq_preamp = self.eq_custom_preamp;
        } else {
            self.eq_bands_db = preset.bands_db();
            self.eq_preamp = 1.0;
        }
        self.eq_preset_menu_open = false;
        for (slider, value) in self.eq_sliders.iter().zip(self.eq_bands_db) {
            slider.update(cx, |slider, cx| slider.set_value(value, window, cx));
        }
        let preamp = self.eq_preamp;
        self.eq_preamp_slider
            .update(cx, |slider, cx| slider.set_value(preamp, window, cx));
        self.apply_equalizer();
        self.persist_settings();
        cx.notify();
    }

    fn set_crossfade_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.crossfade_enabled = enabled;
        self.player.crossfade(enabled, self.crossfade_seconds);
        self.persist_settings();
        cx.notify();
    }

    fn set_crossfade_seconds(&mut self, seconds: f32, cx: &mut Context<Self>) {
        self.crossfade_seconds = seconds.clamp(0.4, 6.0);
        self.crossfade_enabled = true;
        self.player.crossfade(true, self.crossfade_seconds);
        self.persist_settings();
        cx.notify();
    }

    fn set_prefetch_mode(&mut self, mode: PrefetchMode, cx: &mut Context<Self>) {
        self.prefetch_mode = mode;
        self.persist_settings();
        cx.notify();
    }

    fn set_background_intensity(&mut self, intensity: f32, cx: &mut Context<Self>) {
        self.background_intensity = intensity.clamp(0.35, 1.35);
        self.persist_settings();
        cx.notify();
    }

    fn playlist_key(playlist: &Playlist) -> String {
        format!("{}:{}", playlist.uid, playlist.kind)
    }

    fn toggle_playlist_pin(&mut self, playlist: Playlist, cx: &mut Context<Self>) {
        let key = Self::playlist_key(&playlist);
        if let Some(index) = self.pinned_playlists.iter().position(|item| item == &key) {
            self.pinned_playlists.remove(index);
            self.show_notice(format!("«{}» откреплён", playlist.title));
        } else {
            self.pinned_playlists.push(key);
            self.show_notice(format!("«{}» закреплён в боковой панели", playlist.title));
        }
        self.persist_settings();
        cx.notify();
    }

    fn toggle_album_pin(&mut self, album_id: String, cx: &mut Context<Self>) {
        if let Some(index) = self.pinned_albums.iter().position(|item| item == &album_id) {
            self.pinned_albums.remove(index);
            self.show_notice("Альбом откреплён".into());
        } else {
            self.pinned_albums.push(album_id);
            self.show_notice("Альбом закреплён в коллекции".into());
        }
        self.persist_settings();
        cx.notify();
    }

    fn toggle_artist_pin(&mut self, artist: Artist, cx: &mut Context<Self>) {
        if let Some(index) = self
            .pinned_artists
            .iter()
            .position(|item| item == &artist.id)
        {
            self.pinned_artists.remove(index);
            self.show_notice(format!("{} откреплён", artist.name));
        } else {
            self.pinned_artists.push(artist.id.clone());
            self.show_notice(format!("{} закреплён в коллекции", artist.name));
        }
        self.persist_settings();
        cx.notify();
    }

    fn move_sidebar_item(&mut self, key: &'static str, direction: isize, cx: &mut Context<Self>) {
        self.sidebar_order = normalized_sidebar_order(&self.sidebar_order);
        let Some(index) = self.sidebar_order.iter().position(|item| item == key) else {
            return;
        };
        let target = index as isize + direction;
        if target < 0 || target >= self.sidebar_order.len() as isize {
            return;
        }
        self.sidebar_order.swap(index, target as usize);
        self.persist_settings();
        cx.notify();
    }
    fn dismiss_changelog(&mut self, cx: &mut Context<Self>) {
        self.last_changelog_version = latest_changelog().0;
        self.persist_settings();
        // Не убираем overlay синхронно внутри mouse-click dispatch: иначе hit test
        // того же клика может продолжиться уже в станцию/карточку под модалкой.
        // Отсрочка должна быть длиннее обычного mouse-down/up: 24 мс недостаточно,
        // иначе медленный человеческий клик успевает попасть в карточку под модалкой.
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                std::thread::sleep(Duration::from_millis(OVERLAY_CLICK_GRACE_MS));
            })
            .await;
            this.update(cx, |this, cx| {
                this.changelog_visible = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn diagnostics_report(&self) -> String {
        let version = latest_changelog().0;
        let cache = cache_dir();
        let network = crate::api::network_stats();
        format!(
            "YandexFast diagnostics\nversion: {version}\npackage: {}\nos: {}\narch: {}\nsoftware rendering: {}\nanimation: {:?}/{:?}\nfps: {:.1}\ncpu: {}\nmemory: {}\naudio output: {}\nstream: {}\nplayback: {}\nposition: {:.1}/{:.1}s\nbuffer: {:.0}%\nprefetch: {} ready, {} pending\nnetwork: {} requests, {} errors, {:.1} MiB\ncache: {:.1} MiB ({})\nupdate status: {}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            software_rendering(),
            self.animation_quality,
            self.animation_style,
            self.debug_fps,
            self.debug_cpu_percent
                .map(|value| format!("{value:.1}%"))
                .unwrap_or_else(|| "n/a".into()),
            self.debug_memory_mb
                .map(|value| format!("{value:.1} MiB"))
                .unwrap_or_else(|| "n/a".into()),
            self.output_device.as_deref().unwrap_or("system default"),
            if self.stream_quality_label.is_empty() {
                "n/a".to_string()
            } else {
                self.stream_quality_label.clone()
            },
            if self.audio_output_failed {
                "output error"
            } else if self.audio_loading {
                "loading"
            } else if self.paused {
                "paused"
            } else if self.current_track.is_some() {
                "playing"
            } else {
                "idle"
            },
            self.position,
            self.duration,
            self.audio_buffer_fraction() * 100.0,
            self.audio_prefetch_cache.len(),
            self.audio_prefetch_keys.len(),
            network.requests,
            network.errors,
            network.response_bytes as f64 / 1024.0 / 1024.0,
            directory_size_mb(&cache),
            cache.display(),
            self.update_status_text(),
        )
    }

    fn refresh_output_devices(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let devices = cx
                .background_spawn(async move { crate::player::output_devices() })
                .await;
            this.update(cx, |this, cx| {
                this.output_devices = devices;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn refresh_visual_cache_sizes(&mut self, cx: &mut Context<Self>) {
        if self.cache_sizes_loading {
            return;
        }
        self.cache_sizes_loading = true;
        cx.spawn(async move |this, cx| {
            let sizes = cx
                .background_spawn(async move {
                    (
                        directory_size_mb(&cache_dir().join("covers")),
                        directory_size_mb(&cache_dir().join("wave")),
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                this.cover_cache_mb = sizes.0;
                this.wave_cache_mb = sizes.1;
                this.cache_sizes_loading = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn clear_visual_cache(&mut self, cx: &mut Context<Self>) {
        for name in ["covers", "wave"] {
            let dir = cache_dir().join(name);
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        let _ = fs::remove_file(path);
                    }
                }
            }
        }
        let mut urls: Vec<String> = self
            .current_track
            .as_ref()
            .map(|track| vec![track.cover_url("400x400"), track.cover_url("120x120")])
            .unwrap_or_default();
        if let Some(library) = self.library.as_ref() {
            urls.extend(
                library
                    .playlists
                    .iter()
                    .take(16)
                    .map(|playlist| crate::api::cover_url(&playlist.cover_uri, "400x400")),
            );
            urls.extend(match self.library_tab {
                LibraryTab::Albums => library
                    .albums
                    .iter()
                    .take(32)
                    .map(|album| crate::api::cover_url(&album.cover_uri, "400x400"))
                    .collect(),
                LibraryTab::Artists => library
                    .artists
                    .iter()
                    .take(32)
                    .map(|artist| crate::api::cover_url(&artist.cover_uri, "400x400"))
                    .collect(),
                LibraryTab::Podcasts => {
                    let mut urls: Vec<String> = library
                        .albums
                        .iter()
                        .filter(|album| {
                            matches!(album.content_type.as_str(), "podcast" | "audiobook")
                        })
                        .take(32)
                        .map(|album| crate::api::cover_url(&album.cover_uri, "400x400"))
                        .collect();
                    urls.extend(
                        library
                            .podcasts
                            .iter()
                            .take(32)
                            .map(|album| crate::api::cover_url(&album.cover_uri, "400x400")),
                    );
                    urls
                }
                _ => Vec::new(),
            });
        }
        self.cover_cache_mb = 0.0;
        self.wave_cache_mb = 0.0;
        self.prefetch_covers(urls, cx);
        self.show_notice("Visual cache очищен; обложки загрузятся заново".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            for delay in [18_u64, 24_u64] {
                cx.background_spawn(async move {
                    std::thread::sleep(Duration::from_secs(delay));
                })
                .await;
                this.update(cx, |this, cx| this.refresh_visual_cache_sizes(cx))
                    .ok();
            }
        })
        .detach();
    }

    fn clear_local_activity(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        self.stats = ListeningStats::default();
        self.recent_searches.clear();
        local::clear_activity();
        self.show_notice("Локальная история, статистика и поиски очищены".into());
        cx.notify();
    }

    fn send_track_change_notification(&self, track: &Track) {
        if !self.track_notifications {
            return;
        }
        let title = track.title.clone();
        let artist = track.artist_line();
        #[cfg(target_os = "linux")]
        let track_id = track.id.clone();
        #[cfg(target_os = "linux")]
        let action_tx = self.notification_action_tx.clone();
        #[cfg(target_os = "linux")]
        let like_label = match self.interface_language {
            InterfaceLanguage::English => "Like",
            InterfaceLanguage::Kazakh => "Ұнады",
            InterfaceLanguage::Uzbek => "Yoqtirish",
            InterfaceLanguage::Russian => "Нравится",
        };
        #[cfg(target_os = "linux")]
        let dislike_label = match self.interface_language {
            InterfaceLanguage::English => "Dislike",
            InterfaceLanguage::Kazakh => "Ұнамады",
            InterfaceLanguage::Uzbek => "Yoqtirmaslik",
            InterfaceLanguage::Russian => "Не нравится",
        };
        let cover_icon = cached_cover_variant(&track.cover_url("100x100"));
        std::thread::spawn(move || {
            let mut notification = notify_rust::Notification::new();
            notification
                .appname("YandexFast")
                .summary("YandexFast")
                .body(&format!("{artist} — {title}"));
            if let Some(icon) = cover_icon {
                notification.icon(&icon.to_string_lossy());
            }
            #[cfg(target_os = "linux")]
            {
                notification
                    .action("like", like_label)
                    .action("dislike", dislike_label)
                    .timeout(notify_rust::Timeout::Milliseconds(8000));
                if let Ok(handle) = notification.show() {
                    handle.wait_for_action(move |action| {
                        if matches!(action, "like" | "dislike") {
                            let _ = action_tx.send((track_id, action.to_string()));
                        }
                    });
                }
            }
            #[cfg(not(target_os = "linux"))]
            let _ = notification.show();
        });
    }

    fn lyrics_position(&self) -> f64 {
        let offset = self
            .current_track
            .as_ref()
            .and_then(|track| self.lyrics_offsets.get(&track.id).copied())
            .unwrap_or(0.0);
        (self.position - offset).max(0.0)
    }

    fn adjust_lyrics_offset(&mut self, delta: f64, cx: &mut Context<Self>) {
        let Some(track) = self.current_track.clone() else {
            return;
        };
        let next =
            (self.lyrics_offsets.get(&track.id).copied().unwrap_or(0.0) + delta).clamp(-8.0, 8.0);
        if next.abs() < 0.01 {
            self.lyrics_offsets.remove(&track.id);
        } else {
            self.lyrics_offsets.insert(track.id.clone(), next);
        }
        self.persist_settings();
        self.show_notice(format!("Сдвиг текста: {:+.1} с", next));
        cx.notify();
    }

    fn toggle_lyrics_large_mode(&mut self, cx: &mut Context<Self>) {
        self.lyrics_large_mode = !self.lyrics_large_mode;
        self.persist_settings();
        cx.notify();
    }

    fn toggle_word_synced_lyrics(&mut self, cx: &mut Context<Self>) {
        self.word_synced_lyrics = !self.word_synced_lyrics;
        if self.word_synced_lyrics {
            self.show_notice(
                "Точные слова: LRCLIB получит название, исполнителя, альбом и длительность трека"
                    .into(),
            );
        }
        self.persist_settings();
        if matches!(self.page, Page::NowPlaying | Page::Lyrics | Page::Wave) {
            self.lyrics_track_id = None;
            self.request_lyrics(cx);
        }
        cx.notify();
    }

    fn copy_diagnostics_report(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.diagnostics_report()));
        self.show_notice("Диагностический отчёт скопирован в буфер обмена".into());
        cx.notify();
    }

    fn open_issue_draft(&mut self, cx: &mut Context<Self>) {
        let report = format!(
            "Опишите проблему и шаги воспроизведения выше этого блока.\n\n```text\n{}\n```",
            self.diagnostics_report()
        );
        let encoded: String = url::form_urlencoded::byte_serialize(report.as_bytes()).collect();
        let url = format!(
            "https://github.com/yakushevhk/YandexMusic/issues/new?title=YandexFast%20issue&body={encoded}"
        );
        if open::that(url).is_ok() {
            self.show_notice("Черновик GitHub Issue открыт в браузере".into());
        } else {
            self.show_error("Не удалось открыть браузер с черновиком issue".into());
        }
        cx.notify();
    }

    fn sync_media_metadata(&mut self) {
        let Some(track) = self.current_track.as_ref() else {
            if let Some(media) = self.media.as_mut() {
                media.stopped();
            }
            if let Some(tray) = self.tray.as_mut() {
                tray.stopped();
            }
            return;
        };
        let previous_notification_track_id = self.last_notified_track_id.clone();
        if previous_notification_track_id.is_some()
            && previous_notification_track_id.as_deref() != Some(track.id.as_str())
        {
            // Быстрые серии переключений не должны превращаться в очередь системных
            // уведомлений. Ждём короткую паузу и отправляем только финальный трек.
            self.pending_track_notification = Some((track.clone(), Instant::now()));
        }
        self.last_notified_track_id = Some(track.id.clone());
        if let Some(tray) = self.tray.as_mut() {
            tray.update_track(
                &track.title,
                &track.artist_line(),
                self.paused,
                self.position,
                self.duration,
            );
        }
        let Some(media) = self.media.as_mut() else {
            self.media_track_id = Some(track.id.clone());
            return;
        };
        let cover_path = cached_cover_variant(&track.cover_url("400x400"))
            .map(|path| format!("file://{}", path.display()))
            .or_else(|| Some(track.cover_url("400x400")));
        media.update_track(
            &track.title,
            &track.artist_line(),
            &track.album_title,
            cover_path.as_deref(),
            self.duration,
            self.paused,
            self.position,
        );
        media.set_volume(f64::from(self.volume));
        media.set_shuffle(self.shuffle);
        self.media_track_id = Some(track.id.clone());
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> Duration {
        let mut dirty = false;
        if (self.debug_overlay || self.page == Page::Settings)
            && self.debug_measured_at.elapsed() >= Duration::from_secs(1)
        {
            let elapsed = self.debug_measured_at.elapsed().as_secs_f32().max(0.1);
            self.debug_fps = self.debug_frame_count as f32 / elapsed;
            self.debug_frame_count = 0;
            self.debug_measured_at = Instant::now();
            let (cpu, memory) = process_performance_sample();
            self.debug_cpu_percent = cpu;
            self.debug_memory_mb = memory;
            dirty = true;
        }
        let external_urls: Vec<String> = {
            let mut pending = EXTERNAL_URL_EVENTS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            std::mem::take(&mut *pending)
        };
        for url in external_urls {
            if let Some(link) = parse_external_music_url(&url) {
                self.open_yandex_link(link, cx);
                self.window_activation_requested = true;
                dirty = true;
            } else {
                self.show_notice("Внешняя yandexfast:// ссылка не распознана".into());
                dirty = true;
            }
        }
        // Release модификатора может не долететь до root, если клавиша была
        // отпущена над сфокусированным input. Страхуем шпаргалку коротким TTL.
        if self.shortcut_hint_mode.is_some()
            && self
                .shortcut_hints_since
                .is_some_and(|since| since.elapsed() > Duration::from_secs(8))
        {
            self.shortcut_hint_mode = None;
            self.shortcut_hints_since = None;
            dirty = true;
        }
        let notification_still_current =
            self.pending_track_notification
                .as_ref()
                .is_some_and(|(track, _)| {
                    self.current_track
                        .as_ref()
                        .is_some_and(|current| current.id == track.id)
                });
        if self.pending_track_notification.is_some() && !notification_still_current {
            self.pending_track_notification = None;
        }
        let notification_ready = self
            .pending_track_notification
            .as_ref()
            .is_some_and(|(_, since)| since.elapsed() >= Duration::from_millis(1100));
        if notification_ready {
            if let Some((track, _)) = self.pending_track_notification.take() {
                self.send_track_change_notification(&track);
                dirty = true;
            }
        }
        while let Ok((track_id, action)) = self.notification_action_rx.try_recv() {
            if self
                .current_track
                .as_ref()
                .is_some_and(|track| track.id == track_id)
            {
                match action.as_str() {
                    "like" => self.toggle_like_current(cx),
                    "dislike" => self.dislike_current(cx),
                    _ => {}
                }
            }
            dirty = true;
        }
        let tray_actions = self
            .tray
            .as_ref()
            .map(TrayIntegration::drain_actions)
            .unwrap_or_default();
        for action in tray_actions {
            match action {
                TrayAction::Toggle => self.toggle_play(cx),
                TrayAction::Next => self.next_track(true, cx),
                TrayAction::Previous => self.previous_track(cx),
                TrayAction::Like => self.toggle_like_current(cx),
                TrayAction::Dislike => self.dislike_current(cx),
                TrayAction::Show => {
                    self.window_activation_requested = true;
                }
                TrayAction::Quit => cx.quit(),
            }
            dirty = true;
        }
        let media_events = self
            .media
            .as_ref()
            .map(MediaIntegration::drain_events)
            .unwrap_or_default();
        for event in media_events {
            match event {
                souvlaki::MediaControlEvent::Play => {
                    self.playback_intent_paused = false;
                    self.player.resume();
                    self.publish_media_playback_state();
                }
                souvlaki::MediaControlEvent::Pause | souvlaki::MediaControlEvent::Stop => {
                    self.playback_intent_paused = true;
                    self.player.pause();
                    self.publish_media_playback_state();
                    self.persist_playback_position(true);
                }
                souvlaki::MediaControlEvent::Toggle => self.toggle_play(cx),
                souvlaki::MediaControlEvent::Next => self.next_track(true, cx),
                souvlaki::MediaControlEvent::Previous => self.previous_track(cx),
                souvlaki::MediaControlEvent::SeekBy(direction, amount) => {
                    let seconds = amount.as_secs_f64();
                    self.seek_by(if direction == souvlaki::SeekDirection::Forward {
                        seconds
                    } else {
                        -seconds
                    });
                }
                souvlaki::MediaControlEvent::SetPosition(position) => {
                    self.player.seek(position.0.as_secs_f64());
                }
                souvlaki::MediaControlEvent::SetVolume(volume) => {
                    self.volume = (volume as f32).clamp(0.0, 1.0);
                    self.player.volume(self.volume);
                    self.publish_media_transport_state();
                    self.persist_settings();
                }
                souvlaki::MediaControlEvent::SetShuffle(enabled) => {
                    self.shuffle = enabled;
                    self.publish_media_transport_state();
                }
                souvlaki::MediaControlEvent::OpenUri(uri) => {
                    if let Some(link) = parse_external_music_url(&uri) {
                        self.open_yandex_link(link, cx);
                        self.window_activation_requested = true;
                    }
                }
                souvlaki::MediaControlEvent::Raise => {
                    self.window_activation_requested = true;
                }
                souvlaki::MediaControlEvent::Quit => cx.quit(),
                _ => {}
            }
            dirty = true;
        }
        if let Some(hotkeys) = self.global_hotkeys.as_ref() {
            for action in hotkeys.drain_actions() {
                match action {
                    GlobalHotkeyAction::Toggle => self.toggle_play(cx),
                    GlobalHotkeyAction::Next => self.next_track(true, cx),
                    GlobalHotkeyAction::Previous => self.previous_track(cx),
                }
                dirty = true;
            }
        }
        let sleep_fade_remaining = match self.sleep_timer {
            Some(SleepTimer::At(at)) => {
                Some(at.saturating_duration_since(Instant::now()).as_secs_f32())
            }
            Some(SleepTimer::EndOfTrack)
                if self.current_track.is_some()
                    && self.duration > self.position
                    && !self.paused =>
            {
                Some((self.duration - self.position) as f32)
            }
            _ => None,
        };
        if let Some(remaining) = sleep_fade_remaining {
            if remaining <= 15.0 && remaining > 0.2 && !self.sleep_fade_active {
                self.player.sleep_fade(remaining.max(1.0));
                self.sleep_fade_active = true;
                dirty = true;
            } else if remaining > 18.0 && self.sleep_fade_active {
                self.player.cancel_sleep_fade();
                self.sleep_fade_active = false;
                dirty = true;
            }
        } else if self.sleep_fade_active {
            self.player.cancel_sleep_fade();
            self.sleep_fade_active = false;
            dirty = true;
        }
        if matches!(self.sleep_timer, Some(SleepTimer::At(at)) if at <= Instant::now()) {
            self.sleep_timer = None;
            self.sleep_fade_active = false;
            self.player.cancel_sleep_fade();
            self.playback_intent_paused = true;
            self.player.pause();
            self.persist_playback_position(true);
            self.show_notice("Таймер сна остановил воспроизведение".into());
            dirty = true;
        }
        if self
            .error_at
            .is_some_and(|at| at.elapsed() > Duration::from_secs(8))
        {
            self.error = None;
            self.error_at = None;
            dirty = true;
        }
        if self
            .notice_at
            .is_some_and(|at| at.elapsed() > Duration::from_secs(5))
        {
            self.notice = None;
            self.notice_at = None;
            dirty = true;
        }
        while let Ok(event) = self.update_rx.try_recv() {
            self.apply_update_event(event);
            dirty = true;
        }
        let events = self.player.drain_events();
        let mut advance = false;
        let mut stop_after_track = false;
        for event in events {
            match event {
                PlayerEvent::Position {
                    generation,
                    position,
                    paused,
                    empty,
                } => {
                    if generation == self.generation {
                        let position_quantum = match self.effective_animation_quality() {
                            AnimationQuality::Eco | AnimationQuality::Minimal => 2.0,
                            AnimationQuality::Balanced => 1.0,
                            AnimationQuality::Full | AnimationQuality::Auto => 0.25,
                        };
                        let second_changed = (position / position_quantum).floor() as u64
                            != (self.position / position_quantum).floor() as u64;
                        let state_changed = self.paused != paused || self.player_empty != empty;
                        self.position = position;
                        self.paused = paused;
                        self.player_empty = empty;
                        let remaining = self.duration - position;
                        if self.crossfade_enabled
                            && self.sleep_timer != Some(SleepTimer::EndOfTrack)
                            && !empty
                            && !paused
                            && self.duration > 8.0
                            && remaining > 0.0
                            && remaining <= f64::from(self.crossfade_seconds) + 0.05
                            && self.crossfade_triggered_generation != generation
                        {
                            self.crossfade_triggered_generation = generation;
                            self.finish_current_listen();
                            self.next_track(false, cx);
                            dirty = true;
                        }
                        if (position - self.position_save_last).abs() >= 10.0 {
                            self.persist_playback_position(false);
                        }
                        if (second_changed || state_changed) && self.media_track_id.is_some() {
                            if let Some(media) = self.media.as_mut() {
                                media.update_playback(self.paused, self.position);
                            }
                            if let (Some(tray), Some(track)) =
                                (self.tray.as_mut(), self.current_track.as_ref())
                            {
                                tray.update_track(
                                    &track.title,
                                    &track.artist_line(),
                                    self.paused,
                                    self.position,
                                    self.duration,
                                );
                            }
                        }
                        let wave_live_reactive = self.page == Page::Wave
                            && self.queue_is_wave
                            && self.current_track.is_some()
                            && self.effective_animation_quality() != AnimationQuality::Eco
                            && !paused
                            && !empty;
                        dirty |= second_changed || state_changed || wave_live_reactive;
                    }
                }
                PlayerEvent::Ended { generation } => {
                    if generation == self.generation {
                        let interrupted = self.current_track.as_ref().is_some_and(|track| {
                            self.duration > 20.0
                                && self.position + 12.0 < self.duration
                                && !track.id.is_empty()
                        });
                        let can_recover = self.current_track.as_ref().is_some_and(|track| {
                            self.stream_recovery_attempts
                                .get(&track.id)
                                .copied()
                                .unwrap_or(0)
                                < 2
                        });
                        if self.audio_output_failed {
                            // Мы сами остановили decoder после отказа output stream: это не
                            // сетевой обрыв и не конец трека, поэтому не расходуем сеть на
                            // автоматическое переподключение и не перескакиваем на следующий трек.
                        } else if interrupted && can_recover {
                            // Progressive stream может завершиться раньше конца при обрыве сети:
                            // decoder дошёл до EOF и rodio честно сообщает empty. Перезапускаем
                            // поток с последней позиции, но не больше двух раз на трек, чтобы
                            // постоянная сетевая ошибка не превратилась в бесконечный цикл.
                            if let Some(track) = self.current_track.clone() {
                                *self.stream_recovery_attempts.entry(track.id).or_default() += 1;
                            }
                            self.pending_resume_position = Some(self.position.max(0.0));
                            self.show_notice(
                                "Сеть оборвала поток — переподключаюсь с той же позиции".into(),
                            );
                            self.play_current(cx);
                            dirty = true;
                        } else {
                            self.finish_current_listen();
                            if self.sleep_timer == Some(SleepTimer::EndOfTrack) {
                                self.sleep_timer = None;
                                stop_after_track = true;
                                self.show_notice("Остановлено после текущего трека/главы".into());
                            } else {
                                advance = true;
                            }
                        }
                    }
                }
                PlayerEvent::OutputFailed => {
                    self.audio_output_failed = true;
                    self.show_error(
                        "Аудио-устройство отключено или нестабильно. Автоматический fallback уже пробовал другое устройство; выберите рабочее устройство в настройках звука."
                            .into(),
                    );
                    dirty = true;
                }
                PlayerEvent::Error(err) => {
                    self.show_error(err);
                    dirty = true;
                }
            }
        }
        if let Some(fraction) = self
            .audio_buffer_probe
            .as_ref()
            .and_then(AudioData::buffered_fraction)
        {
            let percent = (fraction * 100.0).floor() as u8;
            if percent != self.last_buffer_percent {
                self.last_buffer_percent = percent;
                dirty = true;
            }
        }
        if stop_after_track {
            self.sleep_fade_active = false;
            self.player.cancel_sleep_fade();
            self.playback_intent_paused = true;
            self.player.pause();
            dirty = true;
        }
        if advance {
            self.next_track(false, cx);
            dirty = true;
        }
        if dirty {
            cx.notify();
        }
        // Idle-приложение не должно часто просыпаться только ради polling'а каналов.
        // Активная Волна — единственный режим с коротким 120ms tick: именно он подаёт
        // свежие live low/mid/high значения в ауру, а непрерывное вращение при этом
        // продолжается дешёвыми scene-sprite transformations без полного rebuild.
        let wave_live_reactive = self.page == Page::Wave
            && self.queue_is_wave
            && self.current_track.is_some()
            && self.effective_animation_quality() != AnimationQuality::Eco
            && !self.paused
            && !self.player_empty;
        let wave_visual_live = self.queue_is_wave
            && self.current_track.is_some()
            && self.effective_animation_quality() != AnimationQuality::Eco
            && !self.paused
            && !self.player_empty;
        if wave_visual_live {
            self.update_wave_visual_envelope();
        }
        if wave_live_reactive {
            log_wave_metrics(
                self.position,
                self.wave_audio_bands(),
                self.wave_audio_pulse(),
                self.wave_visual_bands(),
                self.wave_visual_pulse,
            );
            if self.effective_animation_quality() == AnimationQuality::Minimal {
                Duration::from_millis(360)
            } else {
                Duration::from_millis(120)
            }
        } else if self.debug_overlay
            || self.audio_loading
            || self.search_loading
            || self.shortcut_hint_mode.is_some()
            || (self.current_track.is_some() && !self.paused)
        {
            Duration::from_millis(250)
        } else {
            Duration::from_millis(600)
        }
    }

    fn connect_input(&mut self, cx: &mut Context<Self>) {
        let token = self.token_input.read(cx).value().trim().to_string();
        if token.is_empty() {
            self.show_error(
                self.tr(
                    "Вставьте OAuth-токен или используйте вход через устройство",
                    "Paste an OAuth token or use device sign-in",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        self.connect_token(token, true, cx);
    }

    fn connect_token(&mut self, token: String, persist: bool, cx: &mut Context<Self>) {
        self.connecting = true;
        self.error = None;
        self.status = self.tr("Проверяю токен…", "Checking token…").into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let mut last_error = None;
                    for attempt in 0..3 {
                        if attempt > 0 {
                            std::thread::sleep(Duration::from_millis(700 + attempt * 700));
                        }
                        let client = YandexClient::new(token.clone());
                        match client.account() {
                            Ok(account) => return Ok((token, account)),
                            Err(err) => last_error = Some(err),
                        }
                    }
                    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("account request failed")))
                })
                .await;
            this.update(cx, |this, cx| {
                this.connecting = false;
                match outcome {
                    Ok((token, account)) => {
                        if persist {
                            let _ = save_token(&token);
                        }
                        this.token = token;
                        this.account = Some(account);
                        this.status = "Подключено".into();
                        this.page = Page::Home;
                        this.load_home(cx);
                        this.load_sidebar_playlists(cx);
                        cx.spawn(async move |this, cx| {
                            // Полная коллекция тяжелее первого кадра: даём Home и sidebar
                            // появиться сразу, а album/artist/liked metadata подключаем
                            // следующей параллельной волной без блокировки UI.
                            cx.background_executor()
                                .timer(Duration::from_millis(700))
                                .await;
                            this.update(cx, |this, cx| this.load_library(cx)).ok();
                        })
                        .detach();
                        this.load_liked_playlist_keys(cx);
                        // Первая Wave batch — маленький JSON и нужна почти каждому
                        // сеансу. Запрашиваем её сразу после входа без autoplay,
                        // чтобы открытие/запуск Волны не начинался с холодного
                        // rotor round-trip через десятки секунд просмотра других разделов.
                        // Аудио первого трека на старте prefetch-им только в Eager:
                        // это осознанно агрессивный режим, а Balanced не должен
                        // заранее качать мегабайты без явного открытия Волны.
                        this.wave_prefetch_start_pending =
                            this.prefetch_mode == PrefetchMode::Eager;
                        this.load_wave(false, cx);
                    }
                    Err(err) => {
                        this.show_error(format!(
                            "{}: {err:#}",
                            this.tr("Не удалось войти", "Sign-in failed")
                        ));
                        this.status = this.tr("Нужен вход", "Sign-in required").into();
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn start_device_login(&mut self, cx: &mut Context<Self>) {
        if self.device_code.is_some() {
            self.show_notice(
                self.tr(
                    "Код устройства уже активен. Введите его или дождитесь истечения.",
                    "A device code is already active. Enter it or wait for it to expire.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        self.error = None;
        self.status = self
            .tr("Запрашиваю код устройства…", "Requesting device code…")
            .into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let code_result = cx
                .background_spawn(async move { request_device_code() })
                .await;
            let Ok(code) = code_result else {
                this.update(cx, |this, cx| {
                    this.show_error(format!(
                        "{}: {}",
                        this.tr("Device Flow не стартовал", "Device Flow did not start"),
                        code_result.err().unwrap()
                    ));
                    cx.notify();
                })
                .ok();
                return;
            };
            let device_code = code.device_code.clone();
            let user_code = code.user_code.clone();
            let interval = code.interval.max(3);
            let ui = DeviceCodeUi {
                user_code: user_code.clone(),
                verification_url: code.verification_url.clone(),
                expires_in: code.expires_in,
            };
            this.update(cx, |this, cx| {
                this.device_code = Some(ui);
                this.status = format!(
                    "{} {}",
                    this.tr("Введите код", "Enter code"),
                    code.user_code
                );
                cx.notify();
            })
            .ok();
            let _ = open::that(&code.verification_url);

            let deadline = Instant::now() + Duration::from_secs(code.expires_in);
            while Instant::now() < deadline {
                cx.background_executor()
                    .timer(Duration::from_secs(interval))
                    .await;
                let dc = device_code.clone();
                let polled = cx
                    .background_spawn(async move { poll_device_token(&dc) })
                    .await;
                match polled {
                    Ok(Some(token)) => {
                        this.update(cx, |this, cx| {
                            this.device_code = None;
                            this.connect_token(token, true, cx);
                        })
                        .ok();
                        return;
                    }
                    Ok(None) => {}
                    Err(err) => {
                        this.update(cx, |this, cx| {
                            if this
                                .device_code
                                .as_ref()
                                .is_some_and(|active| active.user_code == user_code)
                            {
                                this.device_code = None;
                            }
                            this.show_error(format!(
                                "{}: {err:#}. {}",
                                this.tr(
                                    "Вход через устройство не завершился",
                                    "Device sign-in did not complete"
                                ),
                                this.tr("Запросите новый код.", "Request a new code.")
                            ));
                            cx.notify();
                        })
                        .ok();
                        return;
                    }
                }
            }
            this.update(cx, |this, cx| {
                if this
                    .device_code
                    .as_ref()
                    .is_some_and(|active| active.user_code == user_code)
                {
                    this.device_code = None;
                }
                this.status = this.tr("Нужен вход", "Sign-in required").into();
                this.show_error(
                    this.tr(
                        "Код устройства истёк. Нажмите «Войти через ya.ru/device» ещё раз.",
                        "The device code expired. Click “Sign in via ya.ru/device” again.",
                    )
                    .into(),
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_home(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.home_loading {
            return;
        }
        self.home_loading = true;
        self.home_failed = false;
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).home() })
                .await;
            this.update(cx, |this, cx| {
                this.home_loading = false;
                match result {
                    Ok(home) => {
                        let mut urls: Vec<String> = home
                            .personal_playlists
                            .iter()
                            .flat_map(|p| [p.cover_url("100x100"), p.cover_url("400x400")])
                            .collect();
                        urls.extend(
                            home.new_playlists
                                .iter()
                                .flat_map(|p| [p.cover_url("100x100"), p.cover_url("400x400")]),
                        );
                        urls.extend(
                            home.new_albums
                                .iter()
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        urls.extend(cover_urls_for_tracks(&home.chart));
                        urls.extend(
                            this.history
                                .iter()
                                .take(16)
                                .map(|entry| entry.track.cover_url("100x100")),
                        );
                        this.prefetch_covers(urls, cx);
                        this.home = Some(home);
                    }
                    Err(err) => {
                        this.home_failed = true;
                        this.show_error(format!("{}: {err:#}", this.tr("Главная", "Home")));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_liked_playlist_keys(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() {
            return;
        }
        let Some(account) = self.account.clone() else {
            return;
        };
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).liked_playlist_keys(account.uid)
                })
                .await;
            this.update(cx, |this, cx| {
                if let Ok(keys) = result {
                    this.liked_playlist_keys = keys.into_iter().collect();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn load_sidebar_playlists(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.library.is_some() {
            return;
        }
        let Some(account) = self.account.clone() else {
            return;
        };
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(
                    async move { YandexClient::new(token).user_playlists(account.uid) },
                )
                .await;
            this.update(cx, |this, cx| {
                if let Ok(playlists) = result {
                    if this.library.is_none() {
                        let urls: Vec<String> = playlists
                            .iter()
                            .take(24)
                            .map(|playlist| playlist.cover_url("100x100"))
                            .collect();
                        this.prefetch_covers(urls, cx);
                        this.library = Some(Arc::new(LibraryData {
                            liked_tracks: Vec::new(),
                            liked_track_ids: Vec::new(),
                            liked_tracks_cursor: 0,
                            playlists,
                            albums: Vec::new(),
                            artists: Vec::new(),
                            podcasts: Vec::new(),
                        }));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn load_library(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.library_loading {
            return;
        }
        let Some(account) = self.account.clone() else {
            return;
        };
        self.library_loading = true;
        self.library_failed = false;
        self.library_generation = self.library_generation.wrapping_add(1);
        self.liked_tracks_loading = false;
        let generation = self.library_generation;
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    let disliked_ids = client.disliked_track_ids(account.uid).unwrap_or_default();
                    client
                        .library(account.uid)
                        .map(|library| (library, disliked_ids))
                })
                .await;
            this.update(cx, |this, cx| {
                this.library_loading = false;
                if this.library_generation != generation {
                    return;
                }
                match result {
                    Ok((library, disliked_ids)) => {
                        this.library_retry_count = 0;
                        this.disliked_ids = disliked_ids.into_iter().collect();
                        // Sidebar playlist covers are always visible and the first liked rows are
                        // the next most likely viewport content. Large album/artist variants go last:
                        // the bounded prefetch must not starve visible 100x100 row covers.
                        let mut urls: Vec<String> = library
                            .playlists
                            .iter()
                            .map(|p| p.cover_url("100x100"))
                            .collect();
                        urls.extend(cover_urls_for_tracks(&library.liked_tracks));
                        urls.extend(library.playlists.iter().map(|p| p.cover_url("400x400")));
                        urls.extend(
                            library
                                .albums
                                .iter()
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        urls.extend(
                            library
                                .artists
                                .iter()
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        urls.extend(
                            library
                                .podcasts
                                .iter()
                                .take(12)
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        this.prefetch_covers(urls, cx);
                        this.liked_ids = library.liked_track_ids.iter().cloned().collect();
                        this.library = Some(Arc::new(library));
                        this.load_loved_releases(cx);
                    }
                    Err(err) => {
                        this.library_retry_count = this.library_retry_count.saturating_add(1);
                        if this.library_retry_count <= 2 && this.library.is_none() {
                            this.show_notice(
                                this.tr(
                                    "Моя музыка временно не ответила — повторяю загрузку",
                                    "My music temporarily did not respond — retrying",
                                )
                                .into(),
                            );
                            cx.spawn(async move |this, cx| {
                                cx.background_executor()
                                    .timer(Duration::from_millis(2500))
                                    .await;
                                this.update(cx, |this, cx| {
                                    if this.library_generation == generation
                                        && this.library.is_none()
                                        && !this.library_loading
                                    {
                                        this.load_library(cx);
                                    }
                                })
                                .ok();
                            })
                            .detach();
                        } else {
                            this.library_failed = true;
                            this.show_error(format!(
                                "{}: {err:#}",
                                this.tr("Моя музыка", "My music")
                            ));
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn play_loaded_liked_tracks(&mut self, cx: &mut Context<Self>) {
        let tracks = self
            .library
            .as_ref()
            .map(|library| library.liked_tracks.clone())
            .unwrap_or_default();
        let playable: Vec<Track> = tracks
            .into_iter()
            .filter(|track| track.available && track.duration_ms > 0)
            .collect();
        if playable.is_empty() {
            self.show_error("В коллекции нет доступных треков".into());
            cx.notify();
        } else {
            self.play_tracks(playable, 0, cx);
        }
    }

    fn play_liked_collection(&mut self, cx: &mut Context<Self>) {
        let fully_loaded = self
            .library
            .as_ref()
            .is_some_and(|library| library.liked_tracks_cursor >= library.liked_track_ids.len());
        if fully_loaded {
            self.play_loaded_liked_tracks(cx);
        } else {
            self.load_liked_track_batch(true, true, cx);
        }
    }

    fn load_more_liked_tracks(&mut self, cx: &mut Context<Self>) {
        self.load_liked_track_batch(false, false, cx);
    }

    // Большие коллекции подгружаются страницами. Метаданные остальных тысяч треков
    // не нужны для первого экрана, но остаются доступны при прокрутке вниз или перед play-all.
    fn load_liked_track_batch(
        &mut self,
        all_remaining: bool,
        autoplay_after: bool,
        cx: &mut Context<Self>,
    ) {
        if self.token.is_empty() {
            return;
        }
        if self.liked_tracks_loading {
            // Автодогрузка могла уже забрать следующую страницу. Если пользователь в это
            // время нажал «Слушать», не теряем intent: после завершения страницы запросим
            // оставшуюся коллекцию и запустим воспроизведение.
            if autoplay_after {
                self.liked_tracks_autoplay_pending = true;
                self.status = self
                    .tr("Жду загрузку коллекции…", "Waiting for collection loading…")
                    .into();
                cx.notify();
            }
            return;
        }
        let Some(snapshot) = self.library.clone() else {
            return;
        };
        let total = snapshot.liked_track_ids.len();
        let cursor = snapshot.liked_tracks_cursor.min(total);
        if cursor >= total {
            if autoplay_after {
                self.play_loaded_liked_tracks(cx);
            }
            return;
        }
        let end = if all_remaining {
            total
        } else {
            (cursor + LIKED_TRACKS_PAGE_SIZE).min(total)
        };
        let request_ids: Vec<String> = snapshot.liked_track_ids[cursor..end].to_vec();
        if request_ids.is_empty() {
            return;
        }
        let generation = self.library_generation;
        self.liked_tracks_loading = true;
        self.status = if autoplay_after {
            "Загружаю всю коллекцию…".into()
        } else {
            "Загружаю ещё треки…".into()
        };
        cx.notify();
        let order: HashMap<String, usize> = request_ids
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, id)| (id, index))
            .collect();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).tracks(&request_ids) })
                .await;
            this.update(cx, |this, cx| {
                this.liked_tracks_loading = false;
                if this.library_generation != generation {
                    this.liked_tracks_autoplay_pending = false;
                    return;
                }
                match result {
                    Ok(mut fresh) => {
                        fresh.sort_by_key(|track| {
                            order.get(&track.id).copied().unwrap_or(usize::MAX)
                        });
                        let mut loaded_now = Vec::new();
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            let existing: HashSet<String> = library
                                .liked_tracks
                                .iter()
                                .map(|track| track.id.clone())
                                .collect();
                            fresh.retain(|track| !existing.contains(&track.id));
                            library.liked_tracks.extend(fresh.iter().cloned());
                            library.liked_tracks_cursor = end;
                            loaded_now = fresh;
                        }
                        this.prefetch_covers(cover_urls_for_tracks(&loaded_now), cx);
                        this.liked_tracks_retry_after = None;
                        this.status = "Подключено".into();
                        if autoplay_after {
                            this.play_loaded_liked_tracks(cx);
                        }
                    }
                    Err(err) => {
                        this.liked_tracks_autoplay_pending = false;
                        this.liked_tracks_retry_after =
                            Some(Instant::now() + Duration::from_secs(5));
                        this.show_error(format!("{}: {err:#}", this.tr("Моя музыка", "My music")));
                    }
                }
                if this.liked_tracks_autoplay_pending {
                    this.liked_tracks_autoplay_pending = false;
                    this.load_liked_track_batch(true, true, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn create_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.playlist_input.read(cx).value().trim().to_string();
        let Some(account) = self.account.clone() else {
            return;
        };
        if title.is_empty() {
            self.show_error("Введите название плейлиста".into());
            return;
        }
        self.error = None;
        self.playlist_input
            .update(cx, |input, cx| input.clean(window, cx));
        cx.notify();
        let token = self.token.clone();
        let visibility = if self.create_playlist_public {
            "public"
        } else {
            "private"
        }
        .to_string();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).create_playlist(account.uid, &title, &visibility)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(playlist) => {
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            library.playlists.insert(0, playlist);
                        }
                        this.show_notice("Плейлист создан".into());
                    }
                    Err(err) => this.show_error(format!("Плейлист: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn like_object(
        &mut self,
        object_type: &'static str,
        object_id: String,
        owner_uid: u64,
        kind: u64,
        like: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        self.error = None;
        cx.notify();
        let token = self.token.clone();
        let request_object_id = object_id.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    match object_type {
                        "album" => client.like_album(account.uid, &request_object_id, like),
                        "artist" => client.like_artist(account.uid, &request_object_id, like),
                        _ => client.like_playlist(account.uid, owner_uid, kind, like),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if object_type == "playlist" {
                            if like {
                                this.liked_playlist_keys.insert((owner_uid, kind));
                            } else {
                                this.liked_playlist_keys.remove(&(owner_uid, kind));
                            }
                        }
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            match object_type {
                                "album" => {
                                    if like {
                                        if let Some(DetailData::Album { album, .. }) = &this.detail
                                        {
                                            if !library
                                                .albums
                                                .iter()
                                                .any(|item| item.id == album.id)
                                            {
                                                library.albums.insert(0, album.clone());
                                            }
                                        }
                                    } else {
                                        library.albums.retain(|item| item.id != object_id);
                                    }
                                }
                                "artist" => {
                                    if like {
                                        if let Some(DetailData::Artist { artist, .. }) =
                                            &this.detail
                                        {
                                            if !library
                                                .artists
                                                .iter()
                                                .any(|item| item.id == artist.id)
                                            {
                                                library.artists.insert(0, artist.clone());
                                            }
                                        }
                                    } else {
                                        library.artists.retain(|item| item.id != object_id);
                                    }
                                }
                                _ => {
                                    if like {
                                        if let Some(DetailData::Playlist { playlist, .. }) =
                                            &this.detail
                                        {
                                            if !library.playlists.iter().any(|item| {
                                                item.kind == playlist.kind
                                                    && item.uid == playlist.uid
                                            }) {
                                                library.playlists.insert(0, playlist.clone());
                                            }
                                        }
                                    } else {
                                        library.playlists.retain(|item| {
                                            !(item.kind == kind && item.uid == owner_uid)
                                        });
                                    }
                                }
                            }
                        }
                        this.show_notice(if like {
                            "Добавлено в избранное".into()
                        } else {
                            "Убрано из избранного".into()
                        });
                        this.load_library(cx);
                    }
                    Err(err) => this.show_error(format!("Избранное: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn add_current_to_playlist(&mut self, playlist: crate::api::Playlist, cx: &mut Context<Self>) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let Some(track) = self.current_track.clone() else {
            self.show_error("Сначала запустите трек".into());
            return;
        };
        self.error = None;
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let moved_track = track.clone();
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_add_track(
                        account.uid,
                        playlist.kind,
                        playlist.revision,
                        &moved_track,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(DetailData::Playlist { playlist, tracks }) = &mut this.detail {
                            tracks.insert(0, track.clone());
                            playlist.revision += 1;
                            playlist.track_count = tracks.len() as u32;
                        }
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            if let Some(item) = library
                                .playlists
                                .iter_mut()
                                .find(|item| item.kind == playlist.kind && item.uid == playlist.uid)
                            {
                                item.revision += 1;
                                item.track_count += 1;
                            }
                        }
                        this.show_notice(format!("«{}» добавлен в плейлист", track.title));
                    }
                    Err(err) => this.show_error(format!("Добавление в плейлист: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn add_track_to_playlist(
        &mut self,
        playlist: crate::api::Playlist,
        track: Track,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        self.error = None;
        let playlist_uid = playlist.uid;
        let playlist_kind = playlist.kind;
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let added_track = track.clone();
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_add_track(
                        account.uid,
                        playlist.kind,
                        playlist.revision,
                        &added_track,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(DetailData::Playlist { playlist, tracks }) = &mut this.detail {
                            if playlist.kind == playlist_kind && playlist.uid == playlist_uid {
                                tracks.insert(0, track.clone());
                                playlist.revision += 1;
                                playlist.track_count = tracks.len() as u32;
                            }
                        }
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            if let Some(item) = library
                                .playlists
                                .iter_mut()
                                .find(|item| item.kind == playlist_kind && item.uid == playlist_uid)
                            {
                                item.revision += 1;
                                item.track_count += 1;
                            }
                        }
                        this.show_notice(format!("«{}» добавлен в плейлист", track.title));
                    }
                    Err(err) => this.show_error(format!("Добавление в плейлист: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_track_radio_for(&mut self, track: Track, cx: &mut Context<Self>) {
        self.page = Page::Wave;
        self.load_wave_with_seed(Some(format!("track:{}", track.id)), true, cx);
    }

    fn load_artist_radio_for(&mut self, artist_id: String, cx: &mut Context<Self>) {
        self.page = Page::Wave;
        self.load_wave_with_seed(Some(format!("artist:{artist_id}")), true, cx);
    }

    fn export_playlist(
        &mut self,
        playlist: crate::api::Playlist,
        tracks: Vec<Track>,
        cx: &mut Context<Self>,
    ) {
        let safe_title: String = playlist
            .title
            .chars()
            .map(|ch| {
                if ch.is_alphanumeric() || matches!(ch, '-' | '_') {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        let dir = config_dir().join("exports");
        let _ = fs::create_dir_all(&dir);
        let stem = format!("{}-{}", safe_title, playlist.kind);
        let json_path = dir.join(format!("{stem}.json"));
        let csv_path = dir.join(format!("{stem}.csv"));
        let text_path = dir.join(format!("{stem}.txt"));
        let export = PlaylistExport {
            app: "YandexFast".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            title: playlist.title.clone(),
            exported_at: chrono::Local::now().to_rfc3339(),
            tracks: tracks.clone(),
        };
        let result = serde_json::to_string_pretty(&export)
            .map_err(anyhow::Error::from)
            .and_then(|text| fs::write(&json_path, text).map_err(anyhow::Error::from))
            .and_then(|_| fs::write(&csv_path, playlist_csv(&tracks)).map_err(anyhow::Error::from))
            .and_then(|_| {
                fs::write(&text_path, playlist_text(&tracks)).map_err(anyhow::Error::from)
            });
        match result {
            Ok(()) => self.show_notice(format!(
                "Плейлист экспортирован в JSON, CSV и текст: {}",
                dir.display()
            )),
            Err(err) => self.show_error(format!("Экспорт плейлиста: {err:#}")),
        }
        cx.notify();
    }

    fn import_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.import_input.read(cx).value().trim().to_string();
        if input.is_empty() {
            self.show_notice("Укажите путь к JSON, CSV или текстовому списку плейлиста".into());
            return;
        }
        let Some(account) = self.account.clone() else {
            return;
        };
        let path = if input.contains('/') || input.contains('\\') {
            PathBuf::from(input.clone())
        } else {
            config_dir().join("exports").join(input.clone())
        };
        let token = self.token.clone();
        self.import_input
            .update(cx, |input, cx| input.clean(window, cx));
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let text = fs::read_to_string(&path)?;
                    let client = YandexClient::new(token);
                    let fallback_title = path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .filter(|stem| !stem.trim().is_empty())
                        .unwrap_or("Импортированный плейлист")
                        .to_string();
                    let (import_title, tracks) =
                        parse_playlist_import(&text, &fallback_title, &client)?;
                    if tracks.is_empty() {
                        anyhow::bail!("в файле нет треков");
                    }
                    let title = if import_title.trim().is_empty() {
                        "Импортированный плейлист"
                    } else {
                        import_title.trim()
                    };
                    let playlist = client.create_playlist(account.uid, title, "private")?;
                    let mut revision = playlist.revision;
                    let mut added = 0_usize;
                    for track in tracks.iter().rev().take(300) {
                        let mut track = track.clone();
                        if track.album_id.is_empty() {
                            // В старых/частично доступных элементах плейлиста Яндекс иногда
                            // не отдаёт albumId внутри списка. Догружаем полную metadata точечно,
                            // иначе change-relative API корректно отказывает такому треку.
                            if let Ok(full) = client.track(&track.id) {
                                track.album_id = full.album_id;
                            }
                        }
                        if track.album_id.is_empty() {
                            continue;
                        }
                        if client
                            .playlist_add_track(account.uid, playlist.kind, revision, &track)
                            .is_ok()
                        {
                            revision += 1;
                            added += 1;
                        }
                    }
                    Ok::<_, anyhow::Error>((playlist, added, tracks.len()))
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok((playlist, added, total)) => {
                        this.show_notice(format!(
                            "Плейлист «{}» импортирован: {} из {} треков",
                            playlist.title, added, total
                        ));
                        this.load_library(cx);
                    }
                    Err(err) => this.show_error(format!("Импорт плейлиста: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn rename_playlist(&mut self, playlist: crate::api::Playlist, cx: &mut Context<Self>) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let title = self
            .playlist_rename_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if title.chars().count() < 2 {
            self.show_error("Введите новое название плейлиста".into());
            cx.notify();
            return;
        }
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_rename(account.uid, playlist.kind, &title)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(updated) => {
                        if let Some(DetailData::Playlist { playlist, .. }) = &mut this.detail {
                            if playlist.kind == updated.kind {
                                playlist.title = updated.title.clone();
                                playlist.revision = updated.revision.max(playlist.revision);
                            }
                        }
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            if let Some(item) = library
                                .playlists
                                .iter_mut()
                                .find(|item| item.uid == updated.uid && item.kind == updated.kind)
                            {
                                item.title = updated.title.clone();
                                item.revision = updated.revision.max(item.revision);
                            }
                        }
                        this.show_notice(format!("Плейлист переименован в «{}»", updated.title));
                    }
                    Err(err) => this.show_error(format!("Переименование плейлиста: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn sync_playlist_update(&mut self, updated: &crate::api::Playlist) {
        if let Some(DetailData::Playlist { playlist, .. }) = &mut self.detail {
            if playlist.uid == updated.uid && playlist.kind == updated.kind {
                playlist.title = updated.title.clone();
                playlist.description = updated.description.clone();
                playlist.visibility = updated.visibility.clone();
                playlist.revision = updated.revision.max(playlist.revision);
                if !updated.cover_uri.is_empty() {
                    playlist.cover_uri = updated.cover_uri.clone();
                }
            }
        }
        if let Some(library) = &mut self.library {
            let library = Arc::make_mut(library);
            if let Some(item) = library
                .playlists
                .iter_mut()
                .find(|item| item.uid == updated.uid && item.kind == updated.kind)
            {
                item.title = updated.title.clone();
                item.description = updated.description.clone();
                item.visibility = updated.visibility.clone();
                item.revision = updated.revision.max(item.revision);
                if !updated.cover_uri.is_empty() {
                    item.cover_uri = updated.cover_uri.clone();
                }
            }
        }
    }

    fn set_playlist_description(
        &mut self,
        playlist: crate::api::Playlist,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let description = self.playlist_meta_input.read(cx).value().trim().to_string();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_set_description(
                        account.uid,
                        playlist.kind,
                        &description,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(updated) => {
                        this.sync_playlist_update(&updated);
                        this.show_notice("Описание плейлиста обновлено".into());
                    }
                    Err(err) => this.show_error(format!("Описание плейлиста: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        self.playlist_meta_input
            .update(cx, |input, cx| input.clean(window, cx));
    }

    fn toggle_playlist_visibility(
        &mut self,
        playlist: crate::api::Playlist,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let visibility = if playlist.visibility == "public" {
            "private"
        } else {
            "public"
        };
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_set_visibility(
                        account.uid,
                        playlist.kind,
                        visibility,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(updated) => {
                        this.sync_playlist_update(&updated);
                        this.show_notice(if updated.visibility == "public" {
                            "Плейлист стал публичным".into()
                        } else {
                            "Плейлист стал приватным".into()
                        });
                    }
                    Err(err) => this.show_error(format!("Видимость плейлиста: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn upload_playlist_cover(
        &mut self,
        playlist: crate::api::Playlist,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let input = self
            .playlist_cover_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if input.is_empty() {
            self.show_error("Укажите путь к PNG/JPEG обложке".into());
            cx.notify();
            return;
        }
        let path = PathBuf::from(input);
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_upload_cover(
                        account.uid,
                        playlist.kind,
                        &path,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.show_notice("Обложка плейлиста загружена".into());
                        this.open_playlist(playlist.clone(), None, cx);
                    }
                    Err(err) => this.show_error(format!("Обложка плейлиста: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        self.playlist_cover_input
            .update(cx, |input, cx| input.clean(window, cx));
    }

    fn move_queue_track(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from >= self.queue.len() || to >= self.queue.len() || from == to {
            return;
        }
        let track = self.queue.remove(from);
        self.queue.insert(to, track);
        if let Some(current) = self.queue_index {
            self.queue_index = Some(if current == from {
                to
            } else if from < current && to >= current {
                current - 1
            } else if from > current && to <= current {
                current + 1
            } else {
                current
            });
        }
        self.queue_selected.clear();
        self.queue_selection_anchor = None;
        self.prefetch_upcoming_audio(cx);
        cx.notify();
    }

    fn clear_queue_selection_deferred(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                std::thread::sleep(Duration::from_millis(OVERLAY_CLICK_GRACE_MS));
            })
            .await;
            this.update(cx, |this, cx| {
                this.queue_selected.clear();
                this.queue_selection_anchor = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn clear_detail_selection_deferred(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                std::thread::sleep(Duration::from_millis(OVERLAY_CLICK_GRACE_MS));
            })
            .await;
            this.update(cx, |this, cx| {
                this.detail_selected.clear();
                this.detail_selection_anchor = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove_selected_queue_tracks(&mut self, cx: &mut Context<Self>) {
        let mut indices: Vec<usize> = self.queue_selected.iter().copied().collect();
        indices.sort_unstable_by(|a, b| b.cmp(a));
        let mut removed = 0_usize;
        for index in indices {
            if index >= self.queue.len() || self.queue_index == Some(index) {
                continue;
            }
            self.queue.remove(index);
            removed += 1;
            if let Some(current) = self.queue_index {
                if index < current {
                    self.queue_index = Some(current - 1);
                }
            }
        }
        self.queue_selected.clear();
        self.queue_selection_anchor = None;
        if removed > 0 {
            self.prefetch_upcoming_audio(cx);
            self.show_notice(format!("Убрано из очереди: {removed}"));
        } else {
            self.show_notice("Текущий трек нельзя убрать из играющей очереди".into());
        }
        cx.notify();
    }

    fn bump_library_playlist_revision(&mut self, uid: u64, kind: u64) {
        if let Some(library) = &mut self.library {
            let library = Arc::make_mut(library);
            if let Some(item) = library
                .playlists
                .iter_mut()
                .find(|item| item.uid == uid && item.kind == kind)
            {
                item.revision += 1;
            }
        }
    }

    fn finish_detail_drag(&mut self, cx: &mut Context<Self>) {
        let Some(to) = self.detail_dragging.take() else {
            return;
        };
        let from = self.detail_drag_from.take().unwrap_or(to);
        let Some(original) = self.detail_drag_original.take() else {
            return;
        };
        let Some(playlist) = self.detail_drag_playlist.take() else {
            return;
        };
        if from == to || from >= original.len() || to >= original.len() {
            cx.notify();
            return;
        }
        let Some(track) = original.get(from).cloned() else {
            return;
        };
        let Some(account) = self.account.clone() else {
            return;
        };
        let playlist_uid = playlist.uid;
        let playlist_kind = playlist.kind;
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let moved_track = track.clone();
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_move_track(
                        account.uid,
                        playlist.kind,
                        playlist.revision,
                        from,
                        to,
                        &moved_track,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(DetailData::Playlist { playlist, .. }) = &mut this.detail {
                            if playlist.kind == playlist_kind {
                                playlist.revision += 1;
                            }
                        }
                        this.bump_library_playlist_revision(playlist_uid, playlist_kind);
                        this.show_notice("Порядок треков обновлён".into());
                    }
                    Err(err) => {
                        if let Some(DetailData::Playlist { playlist, tracks }) = &mut this.detail {
                            if playlist.kind == playlist_kind {
                                *tracks = original.clone();
                            }
                        }
                        this.show_error(format!("Изменение порядка: {err:#}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn move_playlist_track(
        &mut self,
        playlist: crate::api::Playlist,
        from: usize,
        to: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let Some(DetailData::Playlist { tracks, .. }) = &self.detail else {
            return;
        };
        let Some(track) = tracks.get(from).cloned() else {
            return;
        };
        if to >= tracks.len() || from == to {
            return;
        }
        let playlist_uid = playlist.uid;
        let playlist_kind = playlist.kind;
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let moved_track = track.clone();
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_move_track(
                        account.uid,
                        playlist.kind,
                        playlist.revision,
                        from,
                        to,
                        &moved_track,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(DetailData::Playlist { playlist, tracks }) = &mut this.detail {
                            if tracks.get(from).is_some_and(|item| item.id == track.id)
                                && to < tracks.len()
                            {
                                let item = tracks.remove(from);
                                tracks.insert(to, item);
                                playlist.revision += 1;
                            }
                        }
                        this.bump_library_playlist_revision(playlist_uid, playlist_kind);
                        this.show_notice("Порядок треков обновлён".into());
                    }
                    Err(err) => this.show_error(format!("Изменение порядка: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove_selected_playlist_tracks(
        &mut self,
        playlist: crate::api::Playlist,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let Some(DetailData::Playlist { tracks, .. }) = &self.detail else {
            return;
        };
        let mut indices: Vec<usize> = self.detail_selected.iter().copied().collect();
        indices.sort_unstable_by(|a, b| b.cmp(a));
        let selected_tracks: Vec<(usize, Track)> = indices
            .into_iter()
            .filter_map(|index| tracks.get(index).cloned().map(|track| (index, track)))
            .collect();
        if selected_tracks.is_empty() {
            return;
        }
        self.detail_selected.clear();
        self.detail_selection_anchor = None;
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    let mut revision = playlist.revision;
                    let mut removed = 0_usize;
                    for (index, track) in selected_tracks.into_iter().take(80) {
                        if client
                            .playlist_remove_track(
                                account.uid,
                                playlist.kind,
                                revision,
                                index,
                                &track,
                            )
                            .is_ok()
                        {
                            revision += 1;
                            removed += 1;
                        }
                    }
                    Ok::<_, anyhow::Error>(removed)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(removed) => {
                        this.show_notice(format!("Убрано из плейлиста: {removed}"));
                        this.open_playlist(playlist, None, cx);
                    }
                    Err(err) => this.show_error(format!("Плейлист: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove_playlist_track(
        &mut self,
        playlist: crate::api::Playlist,
        position: usize,
        track: Track,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let moved_track = track.clone();
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).playlist_remove_track(
                        account.uid,
                        playlist.kind,
                        playlist.revision,
                        position,
                        &moved_track,
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(DetailData::Playlist { playlist, tracks }) = &mut this.detail {
                            if tracks.get(position).is_some_and(|item| item.id == track.id) {
                                tracks.remove(position);
                                playlist.revision += 1;
                                playlist.track_count = tracks.len() as u32;
                            }
                        }
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            if let Some(item) = library
                                .playlists
                                .iter_mut()
                                .find(|item| item.kind == playlist.kind && item.uid == playlist.uid)
                            {
                                item.revision += 1;
                                item.track_count = item.track_count.saturating_sub(1);
                            }
                        }
                        this.show_notice(format!("«{}» убран из плейлиста", track.title));
                    }
                    Err(err) => this.show_error(format!("Удаление из плейлиста: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn delete_playlist(&mut self, kind: u64, cx: &mut Context<Self>) {
        let Some(account) = self.account.clone() else {
            return;
        };
        self.error = None;
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).delete_playlist(account.uid, kind)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(library) = &mut this.library {
                            let library = Arc::make_mut(library);
                            library.playlists.retain(|p| p.kind != kind);
                        }
                        this.detail = None;
                        this.open_main_page(Page::Library, cx);
                        this.show_notice("Плейлист удалён".into());
                    }
                    Err(err) => this.show_error(format!("Удаление плейлиста: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_yandex_link(&mut self, link: YandexLink, cx: &mut Context<Self>) {
        match link {
            YandexLink::Track(track_id) => {
                self.search_loading = true;
                cx.notify();
                let token = self.token.clone();
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_spawn(async move { YandexClient::new(token).track(&track_id) })
                        .await;
                    this.update(cx, |this, cx| {
                        this.search_loading = false;
                        match result {
                            Ok(track) => this.play_tracks(vec![track], 0, cx),
                            Err(err) => this.show_error(format!("Ссылка на трек: {err:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
            YandexLink::Album(album_id) => self.open_album(album_id, None, cx),
            YandexLink::Artist(artist_id) => self.open_artist(
                Artist {
                    id: artist_id,
                    ..Default::default()
                },
                None,
                cx,
            ),
            YandexLink::Playlist(uid, kind) => self.open_playlist(
                Playlist {
                    uid,
                    kind,
                    ..Default::default()
                },
                None,
                cx,
            ),
        }
    }

    fn cycle_search_filter(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Search {
            return;
        }
        self.search_filter = match self.search_filter {
            SearchFilter::All => SearchFilter::Tracks,
            SearchFilter::Tracks => SearchFilter::Albums,
            SearchFilter::Albums => SearchFilter::Artists,
            SearchFilter::Artists => SearchFilter::Playlists,
            SearchFilter::Playlists => SearchFilter::Books,
            SearchFilter::Books => SearchFilter::All,
        };
        cx.notify();
    }

    fn perform_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().trim().to_string();
        self.query = query.clone();
        self.search_generation = self.search_generation.wrapping_add(1);
        let request_query_generation = self.search_generation;
        if query.is_empty() || self.token.is_empty() {
            return;
        }
        if let Some(link) = parse_yandex_music_link(&query) {
            self.search_results = None;
            self.open_yandex_link(link, cx);
            return;
        }
        local::push_recent_search(&mut self.recent_searches, &query);
        self.page = Page::Search;
        self.search_loading = true;
        self.error = None;
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).search(&query) })
                .await;
            this.update(cx, |this, cx| {
                if this.search_generation != request_query_generation {
                    return;
                }
                this.search_loading = false;
                match result {
                    Ok(results) => {
                        let mut urls: Vec<String> = cover_urls_for_tracks(&results.tracks);
                        urls.extend(cover_urls_for_tracks(&results.podcast_episodes));
                        urls.extend(
                            results
                                .albums
                                .iter()
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        urls.extend(
                            results
                                .artists
                                .iter()
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        urls.extend(
                            results
                                .podcasts
                                .iter()
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        urls.extend(
                            results
                                .playlists
                                .iter()
                                .flat_map(|p| [p.cover_url("100x100"), p.cover_url("400x400")]),
                        );
                        this.prefetch_covers(urls, cx);
                        this.search_results = Some(results);
                    }
                    Err(err) => this.show_error(format!("{}: {err:#}", this.tr("Поиск", "Search"))),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // Detail-запросы медленные и пользователь может уйти на другую страницу до ответа.
    // Поколение делает такие ответы stale и не даёт старому альбому перезаписать новый.
    fn invalidate_detail_requests(&mut self) -> u64 {
        self.detail_selected.clear();
        self.detail_selection_anchor = None;
        self.detail_generation = self.detail_generation.wrapping_add(1);
        self.detail_generation
    }

    fn push_detail_page(&mut self, page: Page) {
        if self.page != page {
            self.nav_history.push(NavEntry {
                page: self.page,
                detail: self.detail.clone(),
            });
            self.nav_forward.clear();
            self.page = page;
        }
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        self.invalidate_detail_requests();
        self.detail_loading = false;
        if let Some(entry) = self.nav_history.pop() {
            self.nav_forward.push(NavEntry {
                page: self.page,
                detail: self.detail.clone(),
            });
            self.page = entry.page;
            self.detail = entry.detail;
            cx.notify();
        }
    }

    fn go_forward(&mut self, cx: &mut Context<Self>) {
        self.invalidate_detail_requests();
        self.detail_loading = false;
        if let Some(entry) = self.nav_forward.pop() {
            self.nav_history.push(NavEntry {
                page: self.page,
                detail: self.detail.clone(),
            });
            self.page = entry.page;
            self.detail = entry.detail;
            cx.notify();
        }
    }

    fn open_album(
        &mut self,
        album_id: String,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if let Some(window) = window {
            self.detail_filter_input
                .update(cx, |input, cx| input.clean(window, cx));
        }
        self.push_detail_page(Page::AlbumDetail);
        self.detail = None;
        self.detail_loading = true;
        let request_generation = self.invalidate_detail_requests();
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).album_tracks(&album_id) })
                .await;
            this.update(cx, |this, cx| {
                if this.detail_generation != request_generation {
                    return;
                }
                this.detail_loading = false;
                match result {
                    Ok((album, tracks)) => {
                        let mut urls = cover_urls_for_tracks(&tracks);
                        urls.insert(0, crate::api::cover_url(&album.cover_uri, "400x400"));
                        this.prefetch_covers(urls, cx);
                        this.detail = Some(DetailData::Album { album, tracks });
                    }
                    Err(err) => this.show_error(format!("Альбом: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_artist(&mut self, artist: Artist, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if let Some(window) = window {
            self.detail_filter_input
                .update(cx, |input, cx| input.clean(window, cx));
        }
        self.push_detail_page(Page::ArtistDetail);
        self.detail = None;
        self.detail_loading = true;
        let request_generation = self.invalidate_detail_requests();
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let artist_id = artist.id.clone();
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    let full_artist = client
                        .artist_info(&artist_id)
                        .unwrap_or_else(|_| artist.clone());
                    let tracks = client.artist_tracks(&artist_id)?;
                    let albums = client.artist_albums(&artist_id).unwrap_or_default();
                    let similar_artists = client.similar_artists(&artist_id).unwrap_or_default();
                    Ok::<_, anyhow::Error>((full_artist, tracks, albums, similar_artists))
                })
                .await;
            this.update(cx, |this, cx| {
                if this.detail_generation != request_generation {
                    return;
                }
                this.detail_loading = false;
                match result {
                    Ok((artist, tracks, albums, similar_artists)) => {
                        let mut urls = cover_urls_for_tracks(&tracks);
                        urls.extend(
                            albums
                                .iter()
                                .map(|a| crate::api::cover_url(&a.cover_uri, "400x400")),
                        );
                        urls.insert(0, crate::api::cover_url(&artist.cover_uri, "400x400"));
                        this.prefetch_covers(urls, cx);
                        this.detail = Some(DetailData::Artist {
                            artist,
                            tracks,
                            albums,
                            similar_artists,
                        });
                    }
                    Err(err) => this.show_error(format!("Артист: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_playlist(
        &mut self,
        playlist: Playlist,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if let Some(window) = window {
            self.detail_filter_input
                .update(cx, |input, cx| input.clean(window, cx));
        }
        self.push_detail_page(Page::PlaylistDetail);
        self.detail = None;
        self.detail_loading = true;
        let request_generation = self.invalidate_detail_requests();
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    match client.playlist_tracks(playlist.uid, playlist.kind) {
                        Ok((pl, tracks)) if !tracks.is_empty() => Ok((pl, tracks)),
                        _ if !playlist.generated_type.is_empty() => {
                            let tracks =
                                client.generated_playlist_tracks(&playlist.generated_type)?;
                            Ok((playlist, tracks))
                        }
                        other => other,
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if this.detail_generation != request_generation {
                    return;
                }
                this.detail_loading = false;
                match result {
                    Ok((playlist, tracks)) => {
                        let mut urls = cover_urls_for_tracks(&tracks);
                        urls.insert(0, playlist.cover_url("400x400"));
                        this.prefetch_covers(urls, cx);
                        this.detail = Some(DetailData::Playlist { playlist, tracks });
                    }
                    Err(err) => this.show_error(format!("Плейлист: {err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn play_album_card(&mut self, album_id: String, cx: &mut Context<Self>) {
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).album_tracks(&album_id) })
                .await;
            this.update(cx, |this, cx| match result {
                Ok((_, tracks)) => {
                    let playable: Vec<Track> = tracks
                        .into_iter()
                        .filter(|track| track.available && track.duration_ms > 0)
                        .collect();
                    if playable.is_empty() {
                        this.show_error(
                            this.tr(
                                "В этом списке нет доступных треков",
                                "No available tracks in this list",
                            )
                            .into(),
                        );
                    } else {
                        this.play_tracks(playable, 0, cx);
                    }
                }
                Err(err) => {
                    let entity = this.tr("Альбом", "Album");
                    this.show_error(format!("{entity}: {err:#}"));
                }
            })
            .ok();
        })
        .detach();
    }

    fn play_artist_card(&mut self, artist_id: String, cx: &mut Context<Self>) {
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).artist_tracks(&artist_id) })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(tracks) => {
                    let playable: Vec<Track> = tracks
                        .into_iter()
                        .filter(|track| track.available && track.duration_ms > 0)
                        .collect();
                    if playable.is_empty() {
                        this.show_error(
                            this.tr(
                                "В этом списке нет доступных треков",
                                "No available tracks in this list",
                            )
                            .into(),
                        );
                    } else {
                        this.play_tracks(playable, 0, cx);
                    }
                }
                Err(err) => {
                    let entity = this.tr("Артист", "Artist");
                    this.show_error(format!("{entity}: {err:#}"));
                }
            })
            .ok();
        })
        .detach();
    }

    fn play_playlist_card(&mut self, playlist: Playlist, cx: &mut Context<Self>) {
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    match client.playlist_tracks(playlist.uid, playlist.kind) {
                        Ok((_, tracks)) if !tracks.is_empty() => Ok(tracks),
                        _ if !playlist.generated_type.is_empty() => {
                            client.generated_playlist_tracks(&playlist.generated_type)
                        }
                        Ok((_, tracks)) => Ok(tracks),
                        Err(err) => Err(err),
                    }
                })
                .await;
            this.update(cx, |this, cx| match result {
                Ok(tracks) => {
                    let playable: Vec<Track> = tracks
                        .into_iter()
                        .filter(|track| track.available && track.duration_ms > 0)
                        .collect();
                    if playable.is_empty() {
                        this.show_error(
                            this.tr(
                                "В этом списке нет доступных треков",
                                "No available tracks in this list",
                            )
                            .into(),
                        );
                    } else {
                        this.play_tracks(playable, 0, cx);
                    }
                }
                Err(err) => {
                    let entity = this.tr("Плейлист", "Playlist");
                    this.show_error(format!("{entity}: {err:#}"));
                }
            })
            .ok();
        })
        .detach();
    }

    fn play_card_action(&mut self, action: CardAction, cx: &mut Context<Self>) {
        match action {
            CardAction::Album(id) => self.play_album_card(id, cx),
            CardAction::Artist(artist) => self.play_artist_card(artist.id, cx),
            CardAction::Playlist(playlist) => self.play_playlist_card(playlist, cx),
        }
    }

    fn load_wave(&mut self, autoplay: bool, cx: &mut Context<Self>) {
        self.load_wave_with_seed(None, autoplay, cx);
    }

    fn start_wave(&mut self, cx: &mut Context<Self>) {
        if self.wave_loading {
            self.wave_autoplay_after_load = true;
            cx.notify();
            return;
        }
        if self.wave_tracks.is_empty() {
            self.load_wave(true, cx);
        } else {
            let tracks = self.wave_tracks.clone();
            self.play_tracks_with_mode(tracks, 0, true, cx);
        }
    }

    fn load_track_radio(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current_track.clone() else {
            return;
        };
        self.load_track_radio_for(track, cx);
    }

    fn load_wave_with_seed(
        &mut self,
        seed: Option<String>,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if self.token.is_empty() {
            return;
        }
        self.wave_loading = true;
        self.wave_seed = seed.clone();
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).wave_session_new(seed.as_deref())
                })
                .await;
            this.update(cx, |this, cx| {
                this.wave_loading = false;
                let should_autoplay = autoplay || this.wave_autoplay_after_load;
                this.wave_autoplay_after_load = false;
                match result {
                    Ok(batch) => {
                        this.prefetch_covers(cover_urls_for_tracks(&batch.tracks), cx);
                        this.wave_session_id = if batch.session_id.is_empty() {
                            None
                        } else {
                            Some(batch.session_id)
                        };
                        this.wave_batch_by_track = batch
                            .tracks
                            .iter()
                            .map(|track| (track.id.clone(), batch.batch_id.clone()))
                            .collect();
                        this.wave_radio_started = false;
                        this.wave_tracks = batch.tracks;
                        if !should_autoplay && this.wave_prefetch_start_pending {
                            this.prefetch_wave_start(cx);
                        }
                        this.wave_prefetch_start_pending = false;
                        if should_autoplay && this.wave_tracks.is_empty() {
                            this.show_error(
                                this.tr(
                                    "Яндекс не вернул треки для этой волны",
                                    "Yandex returned no tracks for this wave",
                                )
                                .into(),
                            );
                        }
                        if should_autoplay && !this.wave_tracks.is_empty() {
                            let tracks = this.wave_tracks.clone();
                            this.play_tracks_with_mode(tracks, 0, true, cx);
                        }
                    }
                    Err(err) => {
                        this.show_error(format!("{}: {err:#}", this.tr("Моя волна", "My Vibe")))
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_loved_releases(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.loved_releases_loading || !self.loved_releases.is_empty() {
            return;
        }
        let artist_ids: Vec<String> = self
            .library
            .as_ref()
            .map(|library| {
                library
                    .artists
                    .iter()
                    .take(4)
                    .map(|artist| artist.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        if artist_ids.is_empty() {
            return;
        }
        self.loved_releases_loading = true;
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let albums = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    let mut albums = Vec::new();
                    for artist_id in artist_ids {
                        if let Ok(mut artist_albums) = client.artist_albums(&artist_id) {
                            albums.append(&mut artist_albums);
                        }
                    }
                    let mut seen = HashSet::new();
                    albums.retain(|album| !album.id.is_empty() && seen.insert(album.id.clone()));
                    albums.sort_by(|a, b| b.year.cmp(&a.year));
                    albums.truncate(10);
                    albums
                })
                .await;
            this.update(cx, |this, cx| {
                this.loved_releases_loading = false;
                let cover_urls: Vec<String> = albums
                    .iter()
                    .map(|album| crate::api::cover_url(&album.cover_uri, "400x400"))
                    .collect();
                this.prefetch_covers(cover_urls, cx);
                this.loved_releases = albums;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_discovery_mix(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() {
            return;
        }
        let mut seed_ids: Vec<String> = self
            .history
            .iter()
            .map(|entry| entry.track.id.clone())
            .collect();
        if let Some(library) = self.library.as_ref() {
            seed_ids.extend(
                library
                    .liked_tracks
                    .iter()
                    .take(4)
                    .map(|track| track.id.clone()),
            );
        }
        seed_ids.dedup();
        seed_ids.truncate(4);
        if seed_ids.is_empty() {
            self.show_error("Пока нет истории или лайков для discovery mix".into());
            return;
        }
        self.status = self
            .tr(
                "Собираю discovery mix из серверных похожих треков",
                "Building discovery mix from server similar tracks",
            )
            .into();
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    let mut tracks = Vec::new();
                    for seed in seed_ids {
                        if let Ok(similar) = client.similar_tracks(&seed) {
                            tracks.extend(similar.into_iter().take(8));
                        }
                    }
                    let mut seen = HashSet::new();
                    tracks.retain(|track| {
                        track.available && !track.id.is_empty() && seen.insert(track.id.clone())
                    });
                    tracks.shuffle(&mut rand::rng());
                    tracks.truncate(36);
                    tracks
                })
                .await;
            this.update(cx, |this, cx| {
                if result.is_empty() {
                    this.show_error("Яндекс не вернул похожие треки для discovery mix".into());
                } else {
                    this.status = "Discovery mix собран из similar-tracks API".into();
                    this.play_tracks(result, 0, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_stations(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.stations_loading {
            return;
        }
        self.stations_loading = true;
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).rotor_stations() })
                .await;
            this.update(cx, |this, cx| {
                this.stations_loading = false;
                match result {
                    Ok(stations) => {
                        let mut prefetch_order = stations.clone();
                        prefetch_order.sort_by_key(|station| match station.kind.as_str() {
                            "mood" => 0,
                            "genre" => 1,
                            "activity" => 2,
                            _ => 3,
                        });
                        let covers: Vec<String> = prefetch_order
                            .iter()
                            .take(96)
                            .map(|station| station.image_url.clone())
                            .filter(|url| !url.is_empty())
                            .collect();
                        this.stations = stations;
                        this.prefetch_covers(covers, cx);
                    }
                    Err(err) => {
                        this.show_error(format!("{}: {err:#}", this.tr("Станции", "Stations")))
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn handle_horizontal_swipe(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.command_palette_visible || self.onboarding_visible || self.mini_player {
            return;
        }
        let (x, y) = match event.delta {
            ScrollDelta::Pixels(point) => (f32::from(point.x), f32::from(point.y)),
            ScrollDelta::Lines(point) => (point.x * 32.0, point.y * 32.0),
        };
        match event.touch_phase {
            TouchPhase::Started => {
                self.swipe_x = x;
                self.swipe_y = y;
                return;
            }
            TouchPhase::Moved => {
                self.swipe_x += x;
                self.swipe_y += y;
                return;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {}
        }
        let total_x = self.swipe_x + x;
        let total_y = self.swipe_y + y;
        self.swipe_x = 0.0;
        self.swipe_y = 0.0;
        if event.touch_phase != TouchPhase::Ended
            || total_x.abs() < 110.0
            || total_x.abs() < total_y.abs() * 1.35
        {
            return;
        }

        let viewport_height: f32 = window.viewport_size().height.into();
        let event_y: f32 = event.position.y.into();
        let over_player = event_y > viewport_height - 150.0;
        // Swipe left advances like turning a page; swipe right returns to the
        // previous track/page. Exact platform sign can differ, but the pair is
        // intentionally symmetric so the reverse gesture always undoes it.
        if over_player || self.page == Page::Queue {
            if total_x < 0.0 {
                self.next_track(true, cx);
            } else {
                self.previous_track(cx);
            }
        } else if total_x > 0.0 && !self.nav_history.is_empty() {
            self.go_back(cx);
        } else if total_x < 0.0 && !self.nav_forward.is_empty() {
            self.go_forward(cx);
        }
        cx.notify();
    }

    fn keyboard_tracks(&self, cx: &mut Context<Self>) -> (Vec<Track>, bool) {
        match self.page {
            Page::Queue => (self.queue.clone(), self.queue_is_wave),
            Page::Library if self.library_tab == LibraryTab::Tracks => (
                self.library
                    .as_ref()
                    .map(|library| library.liked_tracks.clone())
                    .unwrap_or_default(),
                false,
            ),
            Page::Search => {
                let Some(results) = self.search_results.as_ref() else {
                    return (Vec::new(), false);
                };
                match self.search_filter {
                    SearchFilter::All | SearchFilter::Tracks => (results.tracks.clone(), false),
                    SearchFilter::Books => (results.podcast_episodes.clone(), false),
                    _ => (Vec::new(), false),
                }
            }
            Page::AlbumDetail | Page::ArtistDetail | Page::PlaylistDetail => {
                let tracks = match self.detail.as_ref() {
                    Some(DetailData::Album { tracks, .. })
                    | Some(DetailData::Artist { tracks, .. })
                    | Some(DetailData::Playlist { tracks, .. }) => tracks.clone(),
                    None => Vec::new(),
                };
                (self.filtered_detail_tracks(&tracks, cx), false)
            }
            _ => (Vec::new(), false),
        }
    }

    fn move_track_keyboard_focus(
        &mut self,
        direction: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.command_palette_visible {
            self.move_command_palette_selection(direction, cx);
            return;
        }
        if self.onboarding_visible {
            return;
        }
        let (tracks, _) = self.keyboard_tracks(cx);
        if tracks.is_empty() {
            self.focused_track_index = None;
            cx.notify();
            return;
        }
        let len = tracks.len();
        let next = match self.focused_track_index {
            Some(index) if direction < 0 => {
                if index == 0 {
                    len - 1
                } else {
                    index - 1
                }
            }
            Some(index) => (index + 1) % len,
            None if direction < 0 => len - 1,
            None => 0,
        };
        self.focused_track_index = Some(next.min(len - 1));
        if self.page == Page::Library && self.library_tab == LibraryTab::Tracks {
            self.liked_tracks_scroll
                .scroll_to_item(next, ScrollStrategy::Nearest);
        }
        // После первой стрелки фокус intentionally уходит из поля поиска обратно
        // в список: иначе Enter продолжал бы submit input, а не запуск выбранного трека.
        self.root_focus.focus(window, cx);
        cx.notify();
    }

    fn activate_keyboard_track(&mut self, cx: &mut Context<Self>) {
        if self.command_palette_visible || self.onboarding_visible {
            return;
        }
        let (tracks, wave) = self.keyboard_tracks(cx);
        let Some(index) = self.focused_track_index else {
            if !tracks.is_empty() {
                self.focused_track_index = Some(0);
                cx.notify();
            }
            return;
        };
        if index < tracks.len() {
            self.play_tracks_with_mode(tracks, index, wave, cx);
        }
    }

    fn focused_keyboard_track(&mut self, cx: &mut Context<Self>) -> Option<Track> {
        let (tracks, _) = self.keyboard_tracks(cx);
        self.focused_track_index
            .and_then(|index| tracks.get(index).cloned())
    }

    fn queue_focused_track_next(&mut self, cx: &mut Context<Self>) {
        if let Some(track) = self.focused_keyboard_track(cx) {
            self.queue_track_next(track, cx);
        }
    }

    fn queue_focused_track_end(&mut self, cx: &mut Context<Self>) {
        if let Some(track) = self.focused_keyboard_track(cx) {
            self.queue_track_end(track, cx);
        }
    }

    fn like_focused_track(&mut self, cx: &mut Context<Self>) {
        if let Some(track) = self.focused_keyboard_track(cx) {
            self.toggle_track_like(track, cx);
        }
    }

    fn play_tracks_shuffled(&mut self, mut tracks: Vec<Track>, cx: &mut Context<Self>) {
        tracks.shuffle(&mut rand::rng());
        self.play_tracks(tracks, 0, cx);
    }

    fn play_tracks(&mut self, tracks: Vec<Track>, index: usize, cx: &mut Context<Self>) {
        self.play_tracks_with_mode(tracks, index, false, cx);
    }

    fn toggle_or_play_track_row(
        &mut self,
        track: &Track,
        tracks: &TrackRowQueue,
        index: usize,
        wave: bool,
        cx: &mut Context<Self>,
    ) {
        if self
            .current_track
            .as_ref()
            .is_some_and(|current| current.id == track.id)
        {
            self.toggle_play(cx);
            return;
        }
        let queue = match tracks {
            TrackRowQueue::Snapshot(tracks) => tracks.as_ref().clone(),
            TrackRowQueue::LikedLibrary => self
                .library
                .as_ref()
                .map(|library| library.liked_tracks.clone())
                .unwrap_or_default(),
        };
        self.play_tracks_with_mode(queue, index, wave, cx);
    }

    fn play_tracks_with_mode(
        &mut self,
        tracks: Vec<Track>,
        index: usize,
        wave: bool,
        cx: &mut Context<Self>,
    ) {
        if tracks.is_empty() {
            return;
        }
        self.queue = tracks;
        self.queue_is_wave = wave;
        self.queue_index = Some(index.min(self.queue.len().saturating_sub(1)));
        self.play_current(cx);
    }

    fn record_current_listen(&mut self, completed: bool, skipped: bool) {
        if self.listen_recorded_generation == self.generation {
            return;
        }
        let Some(track) = self.current_track.clone() else {
            return;
        };
        self.listen_recorded_generation = self.generation;
        let seconds = self.position.clamp(0.0, self.duration.max(self.position));
        if seconds >= 3.0 || completed || skipped {
            self.stats.add_listen(&track, seconds, completed, skipped);
            local::save_stats(&self.stats);
            local::push_history(&mut self.history, &track, self.position, completed);
        }
    }

    // Позиции книг/подкастов храним локально и только для треков, где Яндекс
    // явно присылает rememberPosition=true. Музыку этот файл не трогает.
    fn persist_playback_position(&mut self, force: bool) {
        let Some(track) = self.current_track.clone() else {
            return;
        };
        if !track.remember_position {
            return;
        }
        let position = self.position;
        let duration = track.duration_ms as f64 / 1000.0;
        let worth_saving = position >= 10.0 && position + 10.0 < duration;
        let existing = self.playback_positions.get(&track.id).copied();
        let changed = existing.is_none_or(|old| (old - position).abs() >= 2.0);
        if worth_saving && (force || changed) {
            self.playback_positions.insert(track.id.clone(), position);
            self.position_save_last = position;
            save_playback_positions(&self.playback_positions);
            if force || (position - self.position_sync_last).abs() >= 30.0 {
                self.position_sync_last = position;
                self.send_stream_position(&track, position, false);
            }
        } else if !worth_saving && position < 10.0 {
            self.clear_playback_position(&track.id);
        }
    }

    // Синхронизация идёт через тот же streams/progress/sync endpoint, что использует
    // официальный клиент. Ошибки фоновой синхронизации не должны прерывать прослушивание.
    fn send_stream_position(&self, track: &Track, position: f64, finished: bool) {
        if !track.remember_position || self.token.is_empty() || track.duration_ms == 0 {
            return;
        }
        let token = self.token.clone();
        let track_id = track.id.clone();
        let duration = track.duration_ms as f64 / 1000.0;
        std::thread::spawn(move || {
            let _ = YandexClient::new(token).sync_stream_position(
                &track_id,
                position.max(0.0),
                duration,
                finished,
            );
        });
    }

    fn clear_playback_position(&mut self, track_id: &str) {
        if self.playback_positions.remove(track_id).is_some() {
            save_playback_positions(&self.playback_positions);
        }
    }

    fn play_current(&mut self, cx: &mut Context<Self>) {
        self.record_current_listen(false, false);
        self.persist_playback_position(true);
        if self.sleep_fade_active {
            self.sleep_fade_active = false;
            self.player.cancel_sleep_fade();
        }
        let Some(index) = self.queue_index else {
            return;
        };
        let Some(track) = self.queue.get(index).cloned() else {
            return;
        };
        let local_position = self.playback_positions.get(&track.id).copied();
        let server_position = (!track.stream_finished)
            .then_some(track.stream_position_sec)
            .flatten();
        let resume_position = track
            .remember_position
            .then(|| server_position.or(local_position))
            .flatten()
            .filter(|position| {
                *position >= 10.0 && *position + 10.0 < track.duration_ms as f64 / 1000.0
            });
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.current_track = Some(track.clone());
        self.lyrics = None;
        self.lyrics_track_id = None;
        self.lyrics_loading = false;
        self.now_playing_sync_lyrics = false;
        self.now_playing_play_queue = false;
        self.prefetch_covers(
            vec![track.cover_url("120x120"), track.cover_url("400x400")],
            cx,
        );
        if self.queue_is_wave && track.lyrics_available {
            self.request_lyrics(cx);
        }
        self.duration = track.duration_ms as f64 / 1000.0;
        self.position = resume_position.unwrap_or(0.0);
        self.position_save_last = self.position;
        self.position_sync_last = self.position;
        self.audio_loading = true;
        self.audio_output_failed = false;
        self.stream_quality_label.clear();
        self.audio_envelope = None;
        self.audio_buffer_probe = None;
        self.last_buffer_percent = 0;
        self.media_track_id = None;
        self.paused = false;
        self.playback_intent_paused = false;
        self.status = format!(
            "{} {} — {}",
            self.tr("Загружаю", "Loading"),
            track.artist_line(),
            track.title
        );
        let audio_key = stream_quality_key(&track.id, self.lossless, self.efficient);
        let cached_audio = self.audio_prefetch_cache.remove(&audio_key);
        // Держим только ближайшие один-два потока и только в памяти. При переходе
        // второй prefetch остаётся полезным, а устаревшие ветки очереди сразу evict-ятся.
        // На диск аудио не пишется даже для prefetch — это принципиальное ограничение клиента.
        let upcoming_keys = self.upcoming_audio_keys();
        self.audio_prefetch_cache
            .retain(|key, _| upcoming_keys.contains(key));
        cx.notify();
        self.player.stop();
        let token = self.token.clone();
        let lossless = self.lossless;
        let efficient = self.efficient;
        // Для seek-resume и глав аудиокниг держим поток только в памяти: progressive reader
        // умеет HTTP Range, но AAC/MP4 decoder не всегда корректно переживает прыжок внутрь
        // недогруженного compressed stream. На диск аудио по-прежнему не пишется.
        let force_memory_audio = self.pending_resume_position.is_some()
            || resume_position.is_some()
            || track.remember_position;
        cx.spawn(async move |this, cx| {
            let prepared = cx
                .background_spawn(async move {
                    if let Some(prepared) = cached_audio {
                        Ok(prepared)
                    } else {
                        prepare_audio(token, track, lossless, efficient, !force_memory_audio)
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.audio_loading = false;
                    match prepared {
                        Ok(prepared) => {
                            let info = prepared.info.clone();
                            let prepared_position = prepared.stream_position;
                            let prepared_finished = prepared.stream_finished;
                            this.stream_quality_label = if info.bitrate > 0 {
                                format!("{} · {} · {} kbps", info.quality, info.codec, info.bitrate)
                            } else {
                                format!("{} · {}", info.quality, info.codec)
                            };
                            this.status = this.stream_quality_label.clone();
                            if this.queue_is_wave && !this.wave_radio_started {
                                this.wave_radio_started = true;
                                this.send_wave_feedback("radioStarted", None, None, None);
                            }
                            if let Some(track) = this.current_track.clone() {
                                this.send_wave_feedback("trackStarted", Some(track), None, None);
                            }
                            let analysis_data = prepared.data.try_clone();
                            this.audio_buffer_probe = prepared.data.try_clone();
                            this.player.load(prepared.data, generation);
                            let explicit_resume = this.pending_resume_position.take();
                            let effective_resume =
                                explicit_resume.or(resume_position).or_else(|| {
                                    (!prepared_finished)
                                        .then_some(prepared_position)
                                        .flatten()
                                        .filter(|position| {
                                            *position >= 10.0 && *position + 10.0 < this.duration
                                        })
                                });
                            if let Some(position) = effective_resume {
                                this.player.seek(position);
                                this.show_notice(format!("Продолжаю с {}", fmt_secs(position)));
                            }
                            if this.effective_animation_quality() != AnimationQuality::Eco {
                                if let Some(analysis_data) = analysis_data {
                                    this.start_audio_analysis(analysis_data, generation, cx);
                                }
                            }
                            if let Some(track) = this.current_track.clone() {
                                this.start_cover_palette_analysis(&track, generation, cx);
                            }
                            this.sync_media_metadata();
                            this.prefetch_upcoming_audio(cx);
                        }
                        Err(err) => {
                            this.show_error(format!("Поток: {err:#}"));
                            this.status = "Ошибка потока".into();
                        }
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        self.maybe_refill_wave(cx);
        if matches!(self.page, Page::NowPlaying | Page::Lyrics | Page::Wave) {
            self.request_lyrics(cx);
        }
    }

    fn start_cover_palette_analysis(
        &mut self,
        track: &Track,
        generation: u64,
        cx: &mut Context<Self>,
    ) {
        if self.cover_palette_track_id.as_deref() == Some(track.id.as_str()) {
            return;
        }
        self.cover_palette_track_id = Some(track.id.clone());
        self.cover_palette = None;
        let url = track.cover_url("400x400");
        let track_id = track.id.clone();
        let style = self.animation_style;
        cx.spawn(async move |this, cx| {
            let palette = cx
                .background_spawn(async move {
                    let palette = download_and_analyze_palette(url);
                    if let Some(accent) = palette {
                        let fallback = [accent; 6];
                        let colors = wave_scene_colors(accent, fallback, true);
                        // Тяжёлая часть procedural texture считается заранее в background,
                        // поэтому смена палитры не создаёт main-thread stutter на новом треке.
                        let _ = wave_scene_texture(&colors, style);
                    }
                    palette
                })
                .await;
            this.update(cx, |this, cx| {
                if this.generation == generation
                    && this.cover_palette_track_id.as_deref() == Some(track_id.as_str())
                {
                    this.cover_palette = palette;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn start_audio_analysis(&mut self, data: AudioData, generation: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let envelope = cx
                .background_spawn(async move { analyze_audio_envelope(data) })
                .await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.audio_envelope = envelope;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn prefetch_wave_start(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.prefetch_mode == PrefetchMode::Off || self.queue_is_wave {
            return;
        }
        let Some(track) = self
            .wave_tracks
            .iter()
            .find(|track| track.available && track.duration_ms > 0)
            .cloned()
        else {
            return;
        };
        if track.duration_ms > 6 * 60 * 1000 {
            return;
        }
        let key = stream_quality_key(&track.id, self.lossless, self.efficient);
        if self.audio_prefetch_cache.contains_key(&key)
            || !self.audio_prefetch_keys.insert(key.clone())
        {
            return;
        }
        let token = self.token.clone();
        let lossless = self.lossless;
        let efficient = self.efficient;
        let prefetch_mode = self.prefetch_mode;
        let generation = self.generation;
        let expected_track_id = track.id.clone();
        cx.spawn(async move |this, cx| {
            let prefetch_delay = match prefetch_mode {
                PrefetchMode::Off => return,
                PrefetchMode::Balanced => 500,
                PrefetchMode::Eager => 150,
            };
            cx.background_executor()
                .timer(Duration::from_millis(prefetch_delay))
                .await;
            let still_needed = this
                .update(cx, |this, _| {
                    let valid = this.generation == generation
                        && this
                            .wave_tracks
                            .iter()
                            .find(|track| track.available && track.duration_ms > 0)
                            .is_some_and(|track| track.id == expected_track_id);
                    if !valid {
                        this.audio_prefetch_keys.remove(&key);
                    }
                    valid
                })
                .unwrap_or(false);
            if !still_needed {
                return;
            }
            let prepared = cx
                .background_spawn(
                    async move { prepare_audio(token, track, lossless, efficient, true) },
                )
                .await;
            this.update(cx, |this, _| {
                this.audio_prefetch_keys.remove(&key);
                let still_valid = this.generation == generation
                    && this
                        .wave_tracks
                        .iter()
                        .find(|track| track.available && track.duration_ms > 0)
                        .is_some_and(|track| track.id == expected_track_id);
                if !still_valid {
                    return;
                }
                if let Ok(prepared) = prepared {
                    if this.audio_prefetch_cache.len() < 2 {
                        this.audio_prefetch_cache.insert(key, prepared);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn upcoming_track_indices(&self) -> Vec<usize> {
        if self.queue.len() < 2 || self.repeat == RepeatMode::One {
            return Vec::new();
        }
        let Some(current) = self.queue_index else {
            return Vec::new();
        };
        let mut indices = Vec::new();
        for step in 1..=2 {
            let index = if current + step < self.queue.len() {
                current + step
            } else if self.repeat == RepeatMode::All {
                (current + step) % self.queue.len()
            } else {
                break;
            };
            if index != current
                && !indices.contains(&index)
                && self
                    .queue
                    .get(index)
                    .is_some_and(|track| track.available && track.duration_ms > 0)
            {
                indices.push(index);
            }
        }
        indices
    }

    fn prefetch_track_indices(&self) -> Vec<usize> {
        let limit = match self.prefetch_mode {
            PrefetchMode::Off => 0,
            // Balanced оптимизирует самый вероятный переход и не скачивает лишний
            // трек при быстром skip; Eager deliberately готовит оба следующих.
            PrefetchMode::Balanced => 1,
            PrefetchMode::Eager => 2,
        };
        self.upcoming_track_indices()
            .into_iter()
            .take(limit)
            .collect()
    }

    fn upcoming_audio_keys(&self) -> HashSet<String> {
        self.prefetch_track_indices()
            .into_iter()
            .filter_map(|index| self.queue.get(index))
            .filter(|track| track.duration_ms <= 6 * 60 * 1000)
            .map(|track| stream_quality_key(&track.id, self.lossless, self.efficient))
            .collect()
    }

    fn prefetch_upcoming_audio(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.prefetch_mode == PrefetchMode::Off {
            return;
        }
        let wanted_keys = self.upcoming_audio_keys();
        self.audio_prefetch_cache
            .retain(|key, _| wanted_keys.contains(key));
        for (prefetch_order, next) in self.prefetch_track_indices().into_iter().enumerate() {
            let Some(track) = self.queue.get(next).cloned() else {
                continue;
            };
            // Длинные главы и миксы могут весить десятки мегабайт, особенно в lossless.
            // Их не prefetch-им заранее: память и трафик важнее, а переход между
            // главами не чувствителен к подготовке так же сильно, как переход между песнями.
            if track.duration_ms > 6 * 60 * 1000 {
                continue;
            }
            let key = stream_quality_key(&track.id, self.lossless, self.efficient);
            if self.audio_prefetch_cache.contains_key(&key)
                || !self.audio_prefetch_keys.insert(key.clone())
            {
                continue;
            }
            let token = self.token.clone();
            let lossless = self.lossless;
            let efficient = self.efficient;
            let prefetch_mode = self.prefetch_mode;
            let generation = self.generation;
            let expected_track_id = track.id.clone();
            cx.spawn(async move |this, cx| {
                // Даём текущему progressive-потоку забрать первые секунды аудио до того,
                // как начнём качать следующий трек. Второй кандидат стартует чуть позже,
                // чтобы оба fetch не конкурировали за первый аудио-буфер текущего трека.
                let prefetch_delay = match prefetch_mode {
                    PrefetchMode::Off => return,
                    PrefetchMode::Balanced => 2500 + prefetch_order as u64 * 550,
                    PrefetchMode::Eager => 650 + prefetch_order as u64 * 260,
                };
                cx.background_executor()
                    .timer(Duration::from_millis(prefetch_delay))
                    .await;
                let still_needed = this
                    .update(cx, |this, _| {
                        let valid = this.generation == generation
                            && this
                                .prefetch_track_indices()
                                .into_iter()
                                .filter_map(|index| this.queue.get(index))
                                .any(|track| track.id == expected_track_id);
                        if !valid {
                            this.audio_prefetch_keys.remove(&key);
                        }
                        valid
                    })
                    .unwrap_or(false);
                if !still_needed {
                    return;
                }
                let prepared = cx
                    .background_spawn(async move {
                        prepare_audio(token, track, lossless, efficient, false)
                    })
                    .await;
                this.update(cx, |this, _| {
                    this.audio_prefetch_keys.remove(&key);
                    let wanted = this.upcoming_audio_keys();
                    this.audio_prefetch_cache
                        .retain(|cached_key, _| wanted.contains(cached_key));
                    if this.generation != generation || !wanted.contains(&key) {
                        return;
                    }
                    if let Ok(prepared) = prepared {
                        if this.audio_prefetch_cache.len() < 2 {
                            this.audio_prefetch_cache.insert(key, prepared);
                        }
                    }
                })
                .ok();
            })
            .detach();
        }
    }

    fn send_wave_feedback(
        &self,
        event_type: &'static str,
        track: Option<Track>,
        total_played_seconds: Option<f64>,
        track_length_seconds: Option<f64>,
    ) {
        if !self.queue_is_wave || self.token.is_empty() {
            return;
        }
        let Some(session_id) = self.wave_session_id.clone() else {
            return;
        };
        let batch_id = track
            .as_ref()
            .and_then(|track| self.wave_batch_by_track.get(&track.id).cloned());
        let token = self.token.clone();
        std::thread::spawn(move || {
            let _ = YandexClient::new(token).wave_feedback(
                &session_id,
                batch_id.as_deref(),
                event_type,
                track.as_ref(),
                total_played_seconds,
                track_length_seconds,
            );
        });
    }

    fn maybe_refill_wave(&mut self, cx: &mut Context<Self>) {
        if !self.queue_is_wave || self.wave_refill_loading || self.token.is_empty() {
            return;
        }
        let Some(index) = self.queue_index else {
            return;
        };
        if index + 2 < self.queue.len() {
            return;
        }
        let Some(session_id) = self.wave_session_id.clone() else {
            return;
        };
        self.wave_refill_loading = true;
        let token = self.token.clone();
        let queued_ids: Vec<String> = self.queue.iter().map(|track| track.id.clone()).collect();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).wave_session_tracks(&session_id, &queued_ids)
                })
                .await;
            this.update(cx, |this, cx| {
                this.wave_refill_loading = false;
                if !this.queue_is_wave {
                    return;
                }
                match result {
                    Ok(batch) => {
                        let existing: HashSet<String> =
                            this.queue.iter().map(|track| track.id.clone()).collect();
                        let batch_id = batch.batch_id.clone();
                        let fresh: Vec<Track> = batch
                            .tracks
                            .into_iter()
                            .filter(|track| !existing.contains(&track.id))
                            .collect();
                        if !fresh.is_empty() {
                            for track in &fresh {
                                this.wave_batch_by_track
                                    .insert(track.id.clone(), batch_id.clone());
                            }
                            this.prefetch_covers(cover_urls_for_tracks(&fresh), cx);
                            this.wave_tracks.extend(fresh.iter().cloned());
                            this.queue.extend(fresh);
                        }
                    }
                    Err(err) => {
                        this.show_error(format!("{}: {err:#}", this.tr("Моя волна", "My Vibe")))
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn finish_current_listen(&mut self) {
        self.record_current_listen(true, false);
        if let Some(track) = self.current_track.clone() {
            self.clear_playback_position(&track.id);
            self.send_stream_position(&track, self.duration, true);
            self.send_wave_feedback(
                "trackFinished",
                Some(track),
                Some(self.duration),
                Some(self.duration),
            );
        }
    }

    fn next_track(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.queue.is_empty() {
            return;
        }
        let len = self.queue.len();
        let current = self.queue_index.unwrap_or(0);
        if !manual && self.repeat == RepeatMode::One {
            self.play_current(cx);
            return;
        }
        if manual {
            self.record_current_listen(false, true);
            if let Some(track) = self.current_track.clone() {
                self.send_wave_feedback("skip", Some(track), Some(self.position), None);
            }
        }
        let next = if self.shuffle && !self.queue_is_wave && len > 1 {
            let mut n = (rand::random::<u32>() as usize) % len;
            if n == current {
                n = (n + 1) % len;
            }
            n
        } else if current + 1 < len {
            current + 1
        } else if self.repeat == RepeatMode::All {
            0
        } else {
            return;
        };
        self.queue_index = Some(next);
        self.play_current(cx);
    }

    fn previous_track(&mut self, cx: &mut Context<Self>) {
        if self.queue.is_empty() {
            return;
        }
        if self.position > 4.0 {
            self.player.seek(0.0);
            return;
        }
        let current = self.queue_index.unwrap_or(0);
        let prev = if current == 0 {
            self.queue.len() - 1
        } else {
            current - 1
        };
        self.queue_index = Some(prev);
        self.play_current(cx);
    }

    fn text_input_focused(&self, window: &Window, cx: &App) -> bool {
        [
            &self.token_input,
            &self.search_input,
            &self.command_input,
            &self.playlist_input,
            &self.playlist_rename_input,
            &self.playlist_meta_input,
            &self.playlist_cover_input,
            &self.import_input,
            &self.detail_filter_input,
            &self.library_filter_input,
        ]
        .iter()
        .any(|input| input.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    fn handle_root_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_held {
            return;
        }
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let plain_space = keystroke.key == "space" && !modifiers.modified();
        let mini_shortcut = keystroke.key.eq_ignore_ascii_case("m")
            && modifiers.control
            && modifiers.shift
            && !modifiers.alt
            && !modifiers.platform
            && !modifiers.function;
        if plain_space && !self.text_input_focused(window, cx) {
            self.toggle_play(cx);
            window.prevent_default();
            cx.stop_propagation();
            cx.notify();
        } else if mini_shortcut {
            self.toggle_mini_player(window, cx);
            window.prevent_default();
            cx.stop_propagation();
        }
    }

    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        if self.current_track.is_none() {
            return;
        }
        if self.player.is_empty() {
            self.playback_intent_paused = false;
            self.play_current(cx);
        } else if self.playback_intent_paused {
            self.playback_intent_paused = false;
            self.player.resume();
            self.publish_media_playback_state();
        } else {
            self.playback_intent_paused = true;
            self.player.pause();
            self.publish_media_playback_state();
            // Пауза — естественная точка синхронизации книги: если приложение закроют
            // сразу после неё, официальный клиент всё равно увидит актуальную позицию.
            self.persist_playback_position(true);
        }
    }

    fn seek_by(&mut self, delta: f64) {
        if self.duration > 0.0 {
            self.player
                .seek((self.position + delta).clamp(0.0, self.duration));
        }
    }

    fn add_bookmark_here(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current_track.clone() else {
            return;
        };
        if !track.remember_position {
            self.show_notice("Закладки доступны для книг и подкастов".into());
            cx.notify();
            return;
        }
        let position = self.position.max(0.0);
        let entries = self.bookmarks.entry(track.id.clone()).or_default();
        if entries.iter().any(|old| (*old - position).abs() < 10.0) {
            self.show_notice("Такая закладка уже есть".into());
        } else {
            entries.push(position);
            entries.sort_by(|a, b| a.total_cmp(b));
            entries.truncate(12);
            local::save_bookmarks(&self.bookmarks);
            self.show_notice(format!("Закладка добавлена на {}", fmt_secs(position)));
        }
        cx.notify();
    }

    fn publish_media_transport_state(&mut self) {
        if let Some(media) = self.media.as_mut() {
            media.set_volume(f64::from(self.volume));
            media.set_shuffle(self.shuffle);
        }
    }

    fn publish_media_playback_state(&mut self) {
        if let Some(media) = self.media.as_mut() {
            media.update_playback(self.playback_intent_paused, self.position);
        }
    }

    fn volume_by(&mut self, delta: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.volume = (self.volume + delta).clamp(0.0, 1.0);
        self.player.volume(self.volume);
        self.publish_media_transport_state();
        self.persist_settings();
        self.volume_slider.update(cx, |state, cx| {
            state.set_value(self.volume * 100.0, window, cx)
        });
        cx.notify();
    }

    fn toggle_mute(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.volume > 0.001 {
            self.muted_volume = Some(self.volume);
            self.volume = 0.0;
        } else {
            self.volume = self.muted_volume.take().unwrap_or(0.82);
        }
        self.player.volume(self.volume);
        self.persist_settings();
        self.volume_slider.update(cx, |state, cx| {
            state.set_value(self.volume * 100.0, window, cx)
        });
        cx.notify();
    }

    fn show_queue_focus_current(&mut self, cx: &mut Context<Self>) {
        self.open_main_page(Page::Queue, cx);
        self.focused_track_index = self.queue_index;
    }

    fn show_queue_focus_current_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_queue_focus_current(cx);
        self.root_focus.focus(window, cx);
    }

    fn open_main_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.command_palette_visible = false;
        self.context_menu = None;
        self.focused_track_index = None;
        self.invalidate_detail_requests();
        self.detail_loading = false;
        if page == Page::Settings && self.page != Page::Settings {
            // cpal enumeration и recursive cache scan могут быть заметно дорогими,
            // поэтому они запускаются только при входе в настройки и уходят в
            // background, а не повторяются на каждый position-tick render.
            self.refresh_output_devices(cx);
            self.refresh_visual_cache_sizes(cx);
        }
        let should_load_stations = page == Page::Stations && self.stations.is_empty();
        let should_retry_home = matches!(page, Page::Home | Page::Chart)
            && self.home.is_none()
            && self.home_failed
            && !self.home_loading;
        let should_load_loved_releases =
            page == Page::Home && self.loved_releases.is_empty() && !self.loved_releases_loading;
        let opened_wave = page == Page::Wave && self.page != Page::Wave;
        self.page = page;
        if should_load_stations {
            self.load_stations(cx);
        }
        if should_retry_home {
            self.load_home(cx);
        }
        if should_load_loved_releases {
            self.load_loved_releases(cx);
        }
        if opened_wave {
            // Пользователь почти всегда открывает Волну ради запуска. Если batch
            // уже пришла со стартовой фоновой загрузки, audio prefetch первого
            // трека начинается сразу; если batch ещё в полёте, completion сама
            // продолжит этот pending intent. В отличие от batch JSON, аудио не
            // prefetch-им просто при входе в приложение в Balanced mode.
            self.wave_prefetch_start_pending = true;
            if self.wave_tracks.is_empty() {
                if !self.wave_loading {
                    self.load_wave(false, cx);
                }
            } else {
                self.prefetch_wave_start(cx);
                self.wave_prefetch_start_pending = false;
            }
        }
        self.page_transition_epoch = self.page_transition_epoch.wrapping_add(1);
        self.nav_history.clear();
        self.nav_forward.clear();
        cx.notify();
    }

    fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.shuffle = !self.shuffle;
        self.publish_media_transport_state();
        cx.notify();
    }

    fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.repeat = match self.repeat {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        cx.notify();
    }

    fn dislike_current(&mut self, cx: &mut Context<Self>) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let Some(track) = self.current_track.clone() else {
            return;
        };
        let undoing = self.disliked_ids.contains(&track.id);
        let track_id = track.id.clone();
        if undoing {
            self.disliked_ids.remove(&track_id);
            self.status = self.tr("Убираю дизлайк", "Removing dislike").into();
        } else {
            self.disliked_ids.insert(track_id.clone());
            self.send_wave_feedback("dislike", Some(track), Some(self.position), None);
            self.status = self
                .tr("Не нравится — переключаю", "Disliked — skipping")
                .into();
        }
        cx.notify();
        let token = self.token.clone();
        let request_track_id = track_id.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    if undoing {
                        client.undislike_track(account.uid, &request_track_id)
                    } else {
                        client.dislike_track(account.uid, &request_track_id)
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if let Err(err) = result {
                    if undoing {
                        this.disliked_ids.insert(track_id.clone());
                    } else {
                        this.disliked_ids.remove(&track_id);
                    }
                    this.show_error(format!("Дизлайк: {err:#}"));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        if !undoing {
            self.next_track(true, cx);
        }
    }

    fn apply_like_state(&mut self, track: Track, liked: bool, library_index: Option<usize>) {
        if liked {
            self.liked_ids.insert(track.id.clone());
        } else {
            self.liked_ids.remove(&track.id);
        }
        if let Some(library) = &mut self.library {
            let library = Arc::make_mut(library);
            let removed_index = library
                .liked_track_ids
                .iter()
                .position(|id| id == &track.id);
            library.liked_tracks.retain(|item| item.id != track.id);
            library.liked_track_ids.retain(|id| id != &track.id);
            if let Some(index) = removed_index {
                if index < library.liked_tracks_cursor {
                    library.liked_tracks_cursor = library.liked_tracks_cursor.saturating_sub(1);
                }
            }
            if liked {
                let index = library_index.unwrap_or(0).min(library.liked_tracks.len());
                library.liked_track_ids.insert(index, track.id.clone());
                library.liked_tracks.insert(index, track);
                if index <= library.liked_tracks_cursor {
                    library.liked_tracks_cursor += 1;
                }
            }
            library.liked_tracks_cursor = library
                .liked_tracks_cursor
                .min(library.liked_track_ids.len());
        }
    }

    fn queue_track_next(&mut self, track: Track, cx: &mut Context<Self>) {
        let insert_at = self
            .queue_index
            .map(|index| index + 1)
            .unwrap_or(self.queue.len())
            .min(self.queue.len());
        self.queue.insert(insert_at, track);
        self.show_notice("Трек будет следующим".into());
        self.prefetch_upcoming_audio(cx);
        cx.notify();
    }

    fn queue_track_end(&mut self, track: Track, cx: &mut Context<Self>) {
        self.queue.push(track);
        self.show_notice("Трек добавлен в конец очереди".into());
        self.prefetch_upcoming_audio(cx);
        cx.notify();
    }

    fn toggle_track_like(&mut self, track: Track, cx: &mut Context<Self>) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let liked = self.liked_ids.contains(&track.id);
        let previous_library_index = self.library.as_ref().and_then(|library| {
            library
                .liked_tracks
                .iter()
                .position(|item| item.id == track.id)
        });
        self.apply_like_state(track.clone(), !liked, None);
        cx.notify();
        let token = self.token.clone();
        let track_id = track.id.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).like_track(account.uid, &track_id, !liked)
                })
                .await;
            this.update(cx, |this, cx| {
                if let Err(err) = result {
                    this.apply_like_state(track, liked, previous_library_index);
                    this.show_error(format!("Лайк: {err:#}"));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn toggle_like_current(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current_track.clone() else {
            return;
        };
        let liked = self.liked_ids.contains(&track.id);
        self.send_wave_feedback(
            if liked { "unlike" } else { "like" },
            Some(track.clone()),
            None,
            None,
        );
        self.toggle_track_like(track, cx);
    }

    fn prefetch_covers(&mut self, urls: Vec<String>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let retry_scheduled = cx
                .background_spawn(async move { prefetch_cover_urls(urls) })
                .await;
            this.update(cx, |_, cx| cx.notify()).ok();
            if retry_scheduled {
                // Retry-потоки не имеют доступа к UI. Даём им завершиться и затем
                // отдельно просим перерисовку, иначе восстановленные обложки могли
                // оставаться placeholder до случайного клика или следующего трека.
                cx.background_spawn(async move {
                    std::thread::sleep(Duration::from_secs(20));
                })
                .await;
                this.update(cx, |_, cx| cx.notify()).ok();
                cx.background_spawn(async move {
                    std::thread::sleep(Duration::from_secs(42));
                })
                .await;
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        })
        .detach();
    }

    fn request_lyrics(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current_track.clone() else {
            return;
        };
        self.lyrics = None;
        self.lyrics_track_id = Some(track.id.clone());
        self.lyrics_loading = true;
        cx.notify();
        let token = self.token.clone();
        let request_track_id = track.id.clone();
        let use_word_sync = self.word_synced_lyrics;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    if use_word_sync {
                        if let Ok(Some(lyricsfile)) = client.lrclib_lyricsfile(&track) {
                            let lines = parse_lrclib_lyricsfile(&lyricsfile);
                            if lines.iter().any(|line| !line.words.is_empty()) {
                                return Ok::<_, anyhow::Error>(lines);
                            }
                        }
                    }
                    if let Ok(lrc) = client.synced_lyrics(&track.id) {
                        let lines = parse_lrc(&lrc);
                        if !lines.is_empty() {
                            return Ok::<_, anyhow::Error>(lines);
                        }
                    }
                    client
                        .lyrics(&track.id)
                        .map(|text| plain_lyric_lines(&text))
                })
                .await;
            this.update(cx, |this, cx| {
                if this
                    .current_track
                    .as_ref()
                    .is_some_and(|track| track.id == request_track_id)
                {
                    this.lyrics_loading = false;
                    match result {
                        Ok(lines) => this.lyrics = Some(lines),
                        Err(_) => this.lyrics = Some(Vec::new()),
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn open_context_menu(
        &mut self,
        target: ContextMenuTarget,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.command_palette_visible || self.onboarding_visible || self.changelog_visible {
            cx.stop_propagation();
            return;
        }
        self.eq_preset_menu_open = false;
        self.context_menu = Some(ContextMenuState {
            x: position.x.into(),
            y: position.y.into(),
            target,
        });
        cx.stop_propagation();
        cx.notify();
    }

    fn open_track_modal(
        &mut self,
        track: Track,
        tracks: TrackRowQueue,
        index: usize,
        wave: bool,
        cx: &mut Context<Self>,
    ) {
        if self.command_palette_visible || self.onboarding_visible || self.changelog_visible {
            return;
        }
        self.context_menu = None;
        self.track_modal_generation = self.track_modal_generation.wrapping_add(1);
        let request_generation = self.track_modal_generation;
        self.track_modal = Some(TrackModalState {
            album: None,
            lyrics: None,
            lyrics_expanded: false,
            similar_tracks: Vec::new(),
            details_loading: true,
            track: track.clone(),
            tracks,
            index,
            wave,
        });
        cx.notify();

        let token = self.token.clone();
        let track_id = track.id.clone();
        let album_id = track.album_id.clone();
        let lyrics_available = track.lyrics_available;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
                    let album = if album_id.is_empty() {
                        None
                    } else {
                        client.album_tracks(&album_id).map(|(album, _)| album).ok()
                    };
                    let similar_tracks = client.similar_tracks(&track_id).unwrap_or_default();
                    let lyrics = if lyrics_available {
                        client
                            .lyrics(&track_id)
                            .or_else(|_| client.synced_lyrics(&track_id))
                            .ok()
                            .filter(|lyrics| !lyrics.trim().is_empty())
                    } else {
                        None
                    };
                    (album, lyrics, similar_tracks)
                })
                .await;
            this.update(cx, |this, cx| {
                if this.track_modal_generation != request_generation {
                    return;
                }
                let (album, lyrics, similar_tracks) = result;
                let mut urls = cover_urls_for_tracks(&similar_tracks);
                if let Some(album) = &album {
                    urls.insert(0, crate::api::cover_url(&album.cover_uri, "200x200"));
                }
                this.prefetch_covers(urls, cx);
                if let Some(state) = &mut this.track_modal {
                    state.album = album;
                    state.lyrics = lyrics;
                    state.similar_tracks = similar_tracks;
                    state.details_loading = false;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_current_track_context_menu(
        &mut self,
        track: Track,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let (queue, index) =
            if let Some(index) = self.queue.iter().position(|queued| queued.id == track.id) {
                (self.queue.clone(), index)
            } else {
                (vec![track.clone()], 0)
            };
        self.open_context_menu(
            ContextMenuTarget::Track {
                track,
                tracks: TrackRowQueue::Snapshot(Arc::new(queue)),
                index,
                wave: self.queue_is_wave,
            },
            position,
            cx,
        );
    }

    fn close_context_menu_deferred(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                std::thread::sleep(Duration::from_millis(OVERLAY_CLICK_GRACE_MS));
            })
            .await;
            this.update(cx, |this, cx| {
                if this.context_menu.take().is_some() {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn copy_share_link(&mut self, url: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(url));
        self.show_notice("Ссылка скопирована".into());
        self.close_context_menu_deferred(cx);
    }

    fn logout(&mut self, cx: &mut Context<Self>) {
        let _ = fs::remove_file(config_dir().join("token"));
        self.generation = self.generation.wrapping_add(1);
        self.player.stop();
        self.token.clear();
        self.account = None;
        self.home = None;
        self.library = None;
        self.search_results = None;
        self.detail = None;
        self.wave_tracks.clear();
        self.wave_seed = None;
        self.queue.clear();
        self.queue_index = None;
        self.current_track = None;
        self.position = 0.0;
        self.duration = 0.0;
        self.audio_loading = false;
        self.error = None;
        self.error_at = None;
        self.status = self.tr("Готов", "Ready").into();
        self.context_menu = None;
        cx.notify();
    }

    fn render_context_menu(
        &mut self,
        cx: &mut Context<Self>,
        viewport_width: f32,
        viewport_height: f32,
        reserve_player_space: bool,
    ) -> Option<Stateful<Div>> {
        let menu = self.context_menu.clone()?;
        let sound_settings_menu = matches!(&menu.target, ContextMenuTarget::PlayerSoundSettings);
        let menu_width = if sound_settings_menu { 430.0 } else { 275.0 };
        let owned_playlist_rows = self
            .account
            .as_ref()
            .map(|account| {
                self.library
                    .as_ref()
                    .map(|library| {
                        library
                            .playlists
                            .iter()
                            .filter(|playlist| playlist.uid == account.uid)
                            .take(4)
                            .count() as f32
                    })
                    .unwrap_or(0.0)
            })
            .unwrap_or(0.0);
        let row_count = match &menu.target {
            ContextMenuTarget::Track { track, .. } => {
                8.0 + owned_playlist_rows
                    + f32::from(!track.album_id.is_empty())
                    + f32::from(!track.artist_ids.is_empty())
            }
            ContextMenuTarget::Playlist(_) | ContextMenuTarget::Account => 4.0,
            ContextMenuTarget::Album(_) => 4.0,
            ContextMenuTarget::Artist(_) => 5.0,
            ContextMenuTarget::PlayerSoundSettings => 14.0,
        };
        // Generic context menu rows are exactly 36px: label-m line-height 20px
        // plus 8px vertical padding. Overflow is handled by the scrollable menu,
        // not by compacting rows.
        let row_height = 36.0;
        let sound_menu_height: f32 = if self.eq_enabled { 622.0 } else { 374.0 };
        let right_margin = if sound_settings_menu { 48.0 } else { 8.0 };
        let x = menu
            .x
            .clamp(8.0, (viewport_width - menu_width - right_margin).max(8.0));
        // У нижнего края учитываем высоту bottom player: иначе последние строки
        // menu у нижних треков/current-track визуально залезают на плеер. В
        // полноэкранной Волне плеер скрыт, поэтому там оставляем только безопасный
        // внешний отступ.
        let bottom_reserve = if reserve_player_space {
            if sound_settings_menu {
                120.0
            } else {
                132.0
            }
        } else {
            24.0
        };
        let menu_height = if sound_settings_menu {
            sound_menu_height.min((viewport_height - bottom_reserve - 48.0).max(240.0))
        } else {
            row_count * row_height + 16.0
        };
        let y = if sound_settings_menu {
            (viewport_height - menu_height - bottom_reserve).max(8.0)
        } else {
            menu.y.clamp(
                8.0,
                (viewport_height - menu_height - bottom_reserve).max(8.0),
            )
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        macro_rules! menu_row {
            ($id:expr, $label:expr, $handler:expr) => {{
                let handler = $handler;
                let row_id = $id.to_string();
                let icon = if row_id.ends_with("-play") {
                    Some(IconName::Play)
                } else if row_id.ends_with("-play-next") {
                    Some(IconName::SkipForward)
                } else if row_id.ends_with("-queue-end") {
                    Some(IconName::ListMusic)
                } else if row_id.ends_with("-like") {
                    Some(IconName::Heart)
                } else if row_id.ends_with("-radio") {
                    Some(IconName::Radio)
                } else if row_id.contains("-add-playlist") {
                    Some(IconName::Plus)
                } else if row_id.ends_with("-artist") {
                    Some(IconName::UserRound)
                } else if row_id.ends_with("-album") {
                    Some(IconName::Music)
                } else if row_id.ends_with("-copy-text") || row_id.ends_with("-copy") {
                    Some(IconName::Share)
                } else if row_id.ends_with("-browser") {
                    Some(IconName::Globe)
                } else if row_id.ends_with("-pin") {
                    Some(IconName::Bookmark)
                } else if row_id.ends_with("-settings") {
                    Some(IconName::Settings)
                } else if row_id.ends_with("-diagnostics") {
                    Some(IconName::Activity)
                } else if row_id.ends_with("-logout") {
                    Some(IconName::Close)
                } else if row_id.ends_with("-open") {
                    Some(IconName::ChevronRight)
                } else {
                    None
                };
                let row = div()
                    .id(row_id)
                    .h_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_medium()
                    .text_color(color_muted())
                    .hover(|this| this.bg(color_fg().opacity(0.08)).text_color(color_fg()))
                    .when_some(icon, |this, icon| {
                        this.child(Icon::new(icon).size_5().text_color(color_muted()))
                    })
                    .child($label)
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        handler(event, window, cx);
                    });
                rows.push(row.py_2().into_any_element());
            }};
        }

        match &menu.target {
            ContextMenuTarget::Track {
                track,
                tracks,
                index,
                wave,
            } => {
                let track = track.clone();
                let tracks = tracks.clone();
                let index = *index;
                let wave = *wave;
                let play_tracks = tracks.clone();
                menu_row!(
                    "context-track-play",
                    self.tr("Слушать", "Play"),
                    cx.listener(move |this, _, _, cx| {
                        let queue = match &play_tracks {
                            TrackRowQueue::Snapshot(tracks) => tracks.as_ref().clone(),
                            TrackRowQueue::LikedLibrary => this
                                .library
                                .as_ref()
                                .map(|library| library.liked_tracks.clone())
                                .unwrap_or_default(),
                        };
                        this.play_tracks_with_mode(queue, index, wave, cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let next_track = track.clone();
                menu_row!(
                    "context-track-play-next",
                    self.tr("Играть следующим", "Play next"),
                    cx.listener(move |this, _, _, cx| {
                        this.queue_track_next(next_track.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let end_track = track.clone();
                menu_row!(
                    "context-track-queue-end",
                    self.tr("Добавить в конец очереди", "Add to end of queue"),
                    cx.listener(move |this, _, _, cx| {
                        this.queue_track_end(end_track.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let like_track = track.clone();
                let liked = self.liked_ids.contains(&track.id);
                menu_row!(
                    "context-track-like",
                    if liked {
                        self.tr("Убрать лайк", "Unlike")
                    } else {
                        self.tr("Лайк", "Like")
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_track_like(like_track.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let radio_track = track.clone();
                menu_row!(
                    "context-track-radio",
                    self.tr("Радио по треку", "Track radio"),
                    cx.listener(move |this, _, _, cx| {
                        this.load_track_radio_for(radio_track.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                if let Some(account) = self.account.clone() {
                    let owned_playlists: Vec<Playlist> = self
                        .library
                        .as_ref()
                        .map(|library| {
                            library
                                .playlists
                                .iter()
                                .filter(|playlist| playlist.uid == account.uid)
                                .take(4)
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default();
                    for playlist in owned_playlists {
                        let add_track = track.clone();
                        let playlist_id = format!(
                            "context-track-add-playlist-{}-{}",
                            playlist.uid, playlist.kind
                        );
                        let label = format!(
                            "{}: {}",
                            self.tr("В плейлист", "To playlist"),
                            playlist.title
                        );
                        menu_row!(
                            playlist_id,
                            label,
                            cx.listener(move |this, _, _, cx| {
                                this.add_track_to_playlist(playlist.clone(), add_track.clone(), cx);
                                this.close_context_menu_deferred(cx);
                            })
                        );
                    }
                }
                if !track.album_id.is_empty() {
                    let album_id = track.album_id.clone();
                    menu_row!(
                        "context-track-album",
                        self.tr("Открыть альбом", "Open album"),
                        cx.listener(move |this, _, window, cx| {
                            this.open_album(album_id.clone(), Some(window), cx);
                            this.close_context_menu_deferred(cx);
                        })
                    );
                }
                if let Some(artist_id) = track.artist_ids.first().cloned() {
                    let artist_name = track
                        .artists
                        .first()
                        .cloned()
                        .unwrap_or_else(|| self.tr("Исполнитель", "Artist").into());
                    menu_row!(
                        "context-track-artist",
                        self.tr("Открыть исполнителя", "Open artist"),
                        cx.listener(move |this, _, window, cx| {
                            this.open_artist(
                                Artist {
                                    id: artist_id.clone(),
                                    name: artist_name.clone(),
                                    cover_uri: String::new(),
                                    average_color: String::new(),
                                    genres: Vec::new(),
                                },
                                Some(window),
                                cx,
                            );
                            this.close_context_menu_deferred(cx);
                        })
                    );
                }
                let copy_text_track = track.clone();
                menu_row!(
                    "context-track-copy-text",
                    self.tr("Копировать название и исполнителя", "Copy title and artist"),
                    cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(format!(
                            "{} — {}",
                            copy_text_track.artist_line(),
                            copy_text_track.title
                        )));
                        this.show_notice("Название трека скопировано".into());
                        this.close_context_menu_deferred(cx);
                    })
                );
                let url = format!("https://music.yandex.ru/track/{}", track.id);
                let copy_url = url.clone();
                menu_row!(
                    "context-track-copy",
                    self.tr("Поделиться — копировать ссылку", "Share — copy link"),
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-track-browser",
                    self.tr("Открыть в браузере", "Open in browser"),
                    cx.listener(move |this, _, _, cx| {
                        let _ = open::that(&url);
                        this.close_context_menu_deferred(cx);
                    })
                );
            }
            ContextMenuTarget::Playlist(playlist) => {
                let playlist = playlist.clone();
                let open_playlist = playlist.clone();
                menu_row!(
                    "context-playlist-open",
                    self.tr("Открыть плейлист", "Open playlist"),
                    cx.listener(move |this, _, window, cx| {
                        this.open_playlist(open_playlist.clone(), Some(window), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let pin_playlist = playlist.clone();
                let pinned = self
                    .pinned_playlists
                    .contains(&Self::playlist_key(&playlist));
                menu_row!(
                    "context-playlist-pin",
                    if pinned {
                        self.tr("Открепить", "Unpin")
                    } else {
                        self.tr("Закрепить", "Pin")
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_playlist_pin(pin_playlist.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let url = format!(
                    "https://music.yandex.ru/users/{}/playlists/{}",
                    playlist.uid, playlist.kind
                );
                let copy_url = url.clone();
                menu_row!(
                    "context-playlist-copy",
                    self.tr("Поделиться — копировать ссылку", "Share — copy link"),
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-playlist-browser",
                    self.tr("Открыть в браузере", "Open in browser"),
                    cx.listener(move |this, _, _, cx| {
                        let _ = open::that(&url);
                        this.close_context_menu_deferred(cx);
                    })
                );
            }
            ContextMenuTarget::Album(album_id) => {
                let album_id = album_id.clone();
                let open_id = album_id.clone();
                menu_row!(
                    "context-album-open",
                    self.tr("Открыть альбом", "Open album"),
                    cx.listener(move |this, _, window, cx| {
                        this.open_album(open_id.clone(), Some(window), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let pin_album_id = album_id.clone();
                let album_pinned = self.pinned_albums.contains(&album_id);
                menu_row!(
                    "context-album-pin",
                    if album_pinned {
                        self.tr("Открепить", "Unpin")
                    } else {
                        self.tr("Закрепить", "Pin")
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_album_pin(pin_album_id.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let url = format!("https://music.yandex.ru/album/{album_id}");
                let copy_url = url.clone();
                menu_row!(
                    "context-album-copy",
                    self.tr("Поделиться — копировать ссылку", "Share — copy link"),
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-album-browser",
                    self.tr("Открыть в браузере", "Open in browser"),
                    cx.listener(move |this, _, _, cx| {
                        let _ = open::that(&url);
                        this.close_context_menu_deferred(cx);
                    })
                );
            }
            ContextMenuTarget::Artist(artist) => {
                let artist = artist.clone();
                let open_artist = artist.clone();
                menu_row!(
                    "context-artist-open",
                    self.tr("Открыть исполнителя", "Open artist"),
                    cx.listener(move |this, _, window, cx| {
                        this.open_artist(open_artist.clone(), Some(window), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let pin_artist = artist.clone();
                let artist_pinned = self.pinned_artists.contains(&artist.id);
                menu_row!(
                    "context-artist-pin",
                    if artist_pinned {
                        self.tr("Открепить", "Unpin")
                    } else {
                        self.tr("Закрепить", "Pin")
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_artist_pin(pin_artist.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let artist_radio_id = artist.id.clone();
                menu_row!(
                    "context-artist-radio",
                    self.tr("Радио по исполнителю", "Artist radio"),
                    cx.listener(move |this, _, _, cx| {
                        this.load_artist_radio_for(artist_radio_id.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let url = format!("https://music.yandex.ru/artist/{}", artist.id);
                let copy_url = url.clone();
                menu_row!(
                    "context-artist-copy",
                    self.tr("Поделиться — копировать ссылку", "Share — copy link"),
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-artist-browser",
                    self.tr("Открыть в браузере", "Open in browser"),
                    cx.listener(move |this, _, _, cx| {
                        let _ = open::that(&url);
                        this.close_context_menu_deferred(cx);
                    })
                );
            }
            ContextMenuTarget::PlayerSoundSettings => {
                rows.insert(
                    0,
                    div()
                        .h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px_5()
                        .pt_5()
                        .pb_4()
                        .child(
                            div()
                                .text_size(px(24.))
                                .line_height(px(26.))
                                .font_bold()
                                .text_color(color_fg())
                                .child(self.tr("Настройки звука", "Sound settings")),
                        )
                        .child(
                            div()
                                .id("sound-settings-close")
                                .size(px(32.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_color(color_muted())
                                .hover(|this| {
                                    this.bg(color_fg().opacity(0.075)).text_color(color_fg())
                                })
                                .child(Icon::new(IconName::Close).size_5())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_context_menu_deferred(cx)
                                })),
                        )
                        .into_any_element(),
                );
                for (id, target_lossless, target_efficient, russian, english, description_russian, description_english) in [
                    (
                        "sound-quality-superb",
                        true,
                        false,
                        "Превосходное",
                        "Superb",
                        "Музыка в lossless и других высококачественных форматах для быстрого интернета и хорошей акустики",
                        "Music in lossless and other high-quality formats for fast internet connections and superior acoustic systems",
                    ),
                    (
                        "sound-quality-balanced",
                        false,
                        false,
                        "Оптимальное",
                        "Balanced",
                        "Сбалансированный звук для большинства устройств",
                        "Balanced sound for most devices",
                    ),
                    (
                        "sound-quality-efficient",
                        false,
                        true,
                        "Экономичное",
                        "Efficient",
                        "Стабильное звучание при медленном интернете",
                        "Stable sound with a slow internet connection",
                    ),
                ] {
                    let selected = self.lossless == target_lossless && self.efficient == target_efficient;
                    let row = div()
                        .id(id)
                        .v_flex()
                        .w_full()
                        .gap_1()
                        .px_6()
                        .py_3()
                        .cursor_pointer()
                        .hover(|this| this.bg(color_fg().opacity(0.08)))
                        .child(
                            div()
                                .h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(color_fg())
                                        .child(self.tr(russian, english)),
                                )
                                .when(selected, |this| {
                                    this.child(Icon::new(IconName::Check).size_5().text_color(color_fg()))
                                }),
                        )
                        .child(
                            div()
                                .w_full()
                                .whitespace_normal()
                                .text_xs()
                                .line_height(px(18.))
                                .text_color(color_muted())
                                .child(self.tr(description_russian, description_english)),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.lossless = target_lossless;
                            this.efficient = target_efficient;
                            this.persist_settings();
                            this.close_context_menu_deferred(cx);
                        }));
                    rows.push(row.into_any_element());
                }
                let eq_enabled = self.eq_enabled;
                rows.push(
                    div()
                        .h_flex()
                        .w_full()
                        .px_6()
                        .pt_6()
                        .when(!eq_enabled, |this| this.pb_8())
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_base()
                                .font_medium()
                                .text_color(color_fg())
                                .child(self.tr("Эквалайзер", "Equalizer")),
                        )
                        .child(canonical_switch("sound-eq-toggle", eq_enabled).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.set_eq_enabled(!this.eq_enabled, cx);
                            }),
                        ))
                        .into_any_element(),
                );
                let frequency_sliders = self
                    .eq_sliders
                    .iter()
                    .zip([
                        "60", "170", "310", "600", "1k", "3k", "6k", "12k", "14k", "16k",
                    ])
                    .map(|(slider, label)| {
                        div()
                            .v_flex()
                            .w(px(24.))
                            .items_center()
                            .child(
                                div()
                                    .h(px(144.))
                                    .pb_2()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(Slider::new(slider).vertical().disabled(!eq_enabled)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .line_height(px(12.))
                                    .text_color(color_muted())
                                    .child(label),
                            )
                            .into_any_element()
                    })
                    .collect::<Vec<_>>();
                let preamp_column = div()
                    .v_flex()
                    .w(px(58.))
                    .items_center()
                    .child(
                        div()
                            .h_flex()
                            .w_full()
                            .items_end()
                            .gap_1()
                            .child(
                                div()
                                    .h(px(144.))
                                    .pb_2()
                                    .w(px(28.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        Slider::new(&self.eq_preamp_slider)
                                            .vertical()
                                            .disabled(!eq_enabled),
                                    ),
                            )
                            .child(
                                div()
                                    .v_flex()
                                    .h(px(144.))
                                    .justify_between()
                                    .text_xs()
                                    .text_color(color_muted())
                                    .child(div().child("+12"))
                                    .child(div().child("0"))
                                    .child(div().child("-12")),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_xs()
                            .line_height(px(12.))
                            .text_center()
                            .text_color(color_muted())
                            .child(self.tr("уровень", "level")),
                    );
                if eq_enabled {
                    rows.push(
                        div()
                            .px_6()
                            .pt_4()
                            .child(
                                div()
                                    .h_flex()
                                    .w_full()
                                    .gap_2()
                                    .items_end()
                                    .child(preamp_column)
                                    .child(
                                        div()
                                            .h_flex()
                                            .flex_1()
                                            .justify_between()
                                            .items_end()
                                            .children(frequency_sliders),
                                    ),
                            )
                            .into_any_element(),
                    );
                    rows.push(
                        div()
                            .px_6()
                            .pt_4()
                            .pb_8()
                            .child(
                                div()
                                    .id("sound-eq-preset-select")
                                    .h_flex()
                                    .w_full()
                                    .h(px(46.))
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .pl_4()
                                    .pr_3()
                                    .rounded(px(32.))
                                    .border_1()
                                    .border_color(canonical_outline_stroke(false, false))
                                    .cursor_pointer()
                                    .hover(|this| {
                                        this.border_color(canonical_outline_stroke(true, false))
                                    })
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(18.))
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(self.eq_preset_label(self.eq_preset)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(18.))
                                            .text_color(color_fg())
                                            .child(if self.eq_preset_menu_open {
                                                "⌃"
                                            } else {
                                                "⌄"
                                            }),
                                    )
                                    .when(eq_enabled, |this| {
                                        this.on_click(cx.listener(|this, _, _, cx| {
                                            this.eq_preset_menu_open = !this.eq_preset_menu_open;
                                            cx.notify();
                                        }))
                                    }),
                            )
                            .into_any_element(),
                    );
                }
            }
            ContextMenuTarget::Account => {
                menu_row!(
                    "context-account-settings",
                    self.tr("Настройки аккаунта", "Account settings"),
                    cx.listener(move |this, _, _, cx| {
                        this.open_main_page(Page::Settings, cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-account-diagnostics",
                    self.tr("Скопировать диагностику", "Copy diagnostics"),
                    cx.listener(move |this, _, _, cx| {
                        this.copy_diagnostics_report(cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-account-browser",
                    self.tr("Открыть аккаунт в браузере", "Open account in browser"),
                    cx.listener(move |this, _, _, cx| {
                        let _ = open::that("https://passport.yandex.ru/profile");
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-account-logout",
                    self.tr("Выйти", "Log out"),
                    cx.listener(move |this, _, _, cx| this.logout(cx))
                );
            }
        }

        let eq_preset_dropdown = if sound_settings_menu && self.eq_preset_menu_open {
            let items = EqPreset::CANONICAL
                .into_iter()
                .enumerate()
                .map(|(index, preset)| {
                    let selected = self.eq_preset == preset;
                    div()
                        .id(format!("sound-eq-preset-option-{index}"))
                        .h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_4()
                        .cursor_pointer()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(color_fg())
                        .hover(|this| this.bg(color_fg().opacity(0.08)))
                        .child(self.eq_preset_label(preset))
                        .when(selected, |this| {
                            this.child(Icon::new(IconName::Check).size_5().text_color(color_fg()))
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_eq_preset(preset, window, cx);
                        }))
                        .into_any_element()
                })
                .collect::<Vec<_>>();
            Some(
                deferred(
                    anchored()
                        .position(point(px(x + 26.), px(y + menu_height - 513.)))
                        .child(
                            div()
                                .id("sound-eq-preset-dropdown")
                                .w(px(378.))
                                .h(px(500.))
                                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                                .overflow_y_scrollbar()
                                .v_flex()
                                .rounded(px(12.))
                                .bg(gpui_kit::Hsla {
                                    h: 0.0,
                                    s: 0.0,
                                    l: if light_theme() { 0.9 } else { 41.0 / 255.0 },
                                    a: 1.0,
                                })
                                .shadow_lg()
                                .children(items),
                        ),
                )
                .with_priority(10)
                .into_any_element(),
            )
        } else {
            None
        };

        Some(
            div()
                .id("context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_click(cx.listener(|this, _, _, cx| this.close_context_menu_deferred(cx)))
                .child(
                    div()
                        .id("context-menu-panel")
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(menu_width))
                        .v_flex()
                        .when(!sound_settings_menu, |this| this.p_2())
                        .rounded(px(16.))
                        .bg(color_panel())
                        .shadow_lg()
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(
                            div().relative().w_full().child(
                                div()
                                    .id("context-menu-rows")
                                    .v_flex()
                                    .max_h(px(if sound_settings_menu {
                                        menu_height
                                    } else {
                                        (viewport_height - 34.0).max(160.0)
                                    }))
                                    .overflow_y_scrollbar()
                                    .when(sound_settings_menu, |this| this.pt_4())
                                    .children(rows),
                            ),
                        ),
                )
                .when_some(eq_preset_dropdown, |this, dropdown| this.child(dropdown)),
        )
    }

    fn render_track_modal(&mut self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let state = self.track_modal.clone()?;
        let track = state.track.clone();
        let long_title = track.title.chars().count() > 25;
        let title_size = if long_title { 26.0 } else { 48.0 };
        let title_line_height = if long_title { 28.0 } else { 48.0 };
        let listen_label = self.tr("Слушать", "Play");
        let track_label = self.tr("Трек", "Track");
        let album_label_key = state
            .album
            .as_ref()
            .map(|album| album_content_label(&album.content_type))
            .unwrap_or("Альбом");
        let album_label = self.tr(album_label_key, "Album");

        let close_button = div()
            .id("track-modal-close")
            .absolute()
            .top(px(24.))
            .right(px(32.))
            .size(px(32.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(color_fg().opacity(0.08))
            .text_color(color_fg())
            .hover(|this| this.bg(color_fg().opacity(0.12)).text_color(color_fg()))
            .child(Icon::new(IconName::Close).size_5())
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.track_modal = None;
                cx.notify();
            }));

        let play_state = state.clone();
        let listen_button = div()
            .id("track-modal-listen")
            .h(px(40.))
            .px_5()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(color_yellow())
            .text_color(color_black())
            .text_size(px(14.))
            .line_height(px(20.))
            .font_medium()
            .hover(|this| this.bg(color_yellow_hover()))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(Icon::new(IconName::Play).size_5().text_color(color_black()))
                    .child(listen_label),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_or_play_track_row(
                    &play_state.track,
                    &play_state.tracks,
                    play_state.index,
                    play_state.wave,
                    cx,
                );
            }));

        let like_track = track.clone();
        let like_button = div()
            .id("track-modal-like")
            .size(px(40.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(color_fg().opacity(0.08))
            .text_color(color_fg())
            .hover(|this| this.bg(color_fg().opacity(0.12)).text_color(color_fg()))
            .child(Icon::new(IconName::Heart).size_5())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_track_like(like_track.clone(), cx);
            }));

        let menu_track = track.clone();
        let menu_tracks = state.tracks.clone();
        let menu_index = state.index;
        let menu_wave = state.wave;
        let menu_button = div()
            .id("track-modal-overflow")
            .size(px(40.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(color_fg().opacity(0.08))
            .text_color(color_fg())
            .hover(|this| this.bg(color_fg().opacity(0.12)).text_color(color_fg()))
            .child(Icon::new(IconName::Ellipsis).size_5())
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let position = event.position();
                this.open_context_menu(
                    ContextMenuTarget::Track {
                        track: menu_track.clone(),
                        tracks: menu_tracks.clone(),
                        index: menu_index,
                        wave: menu_wave,
                    },
                    point(position.x - px(255.), position.y),
                    cx,
                );
            }));

        let album_cover_uri = state
            .album
            .as_ref()
            .map(|album| album.cover_uri.clone())
            .filter(|cover_uri| !cover_uri.is_empty())
            .unwrap_or_else(|| track.cover_uri.clone());
        let album_cover_url = crate::api::cover_url(&album_cover_uri, "200x200");
        let album_title = state
            .album
            .as_ref()
            .map(|album| album.title.clone())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| track.album_title.clone());
        let album_meta = state.album.as_ref().and_then(|album| {
            (album.track_count > 0)
                .then(|| fmt_collection_item_count(&album.content_type, album.track_count as usize))
        });
        let album_id = track.album_id.clone();
        let album_row = if album_id.is_empty() || album_title.is_empty() {
            None
        } else {
            Some(
                div()
                    .id("track-modal-album")
                    .h_flex()
                    .w_full()
                    .items_center()
                    .gap_4()
                    .cursor_pointer()
                    .child(cover(album_cover_url, 58.0, false))
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .justify_center()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(20.))
                                    .line_height(px(22.))
                                    .font_bold()
                                    .text_color(color_fg())
                                    .child(album_title),
                            )
                            .when_some(album_meta, |this, meta| {
                                this.child(
                                    div()
                                        .truncate()
                                        .text_size(px(14.))
                                        .line_height(px(20.))
                                        .font_medium()
                                        .text_color(color_muted())
                                        .child(meta),
                                )
                            }),
                    )
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size_5()
                            .text_color(color_muted()),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.track_modal = None;
                        this.open_album(album_id.clone(), Some(window), cx);
                    })),
            )
        };

        let mut sections: Vec<AnyElement> = Vec::new();
        if let Some(album_row) = album_row {
            sections.push(
                div()
                    .v_flex()
                    .w_full()
                    .gap_5()
                    .px_8()
                    .child(
                        div()
                            .text_size(px(24.))
                            .line_height(px(26.))
                            .font_bold()
                            .text_color(color_fg())
                            .child(album_label),
                    )
                    .child(album_row)
                    .into_any_element(),
            );
        }
        if let Some(lyrics) = state.lyrics.as_ref() {
            let lines = lyrics
                .lines()
                .filter(|line| !line.trim().is_empty())
                .collect::<Vec<_>>();
            let expandable = lines.len() > 4;
            let preview = if state.lyrics_expanded {
                lines.join("\n")
            } else {
                lines.iter().take(4).copied().collect::<Vec<_>>().join("\n")
            };
            if !preview.is_empty() {
                let collapsed_with_fade = expandable && !state.lyrics_expanded;
                sections.push(
                    div()
                        .v_flex()
                        .w_full()
                        .gap_2()
                        .px_8()
                        .child(
                            div()
                                .text_size(px(24.))
                                .line_height(px(26.))
                                .font_bold()
                                .text_color(color_fg())
                                .child(self.tr("Текст песни", "Lyrics")),
                        )
                        .child(
                            div()
                                .relative()
                                .text_size(px(16.))
                                .line_height(px(24.))
                                .font_medium()
                                .text_color(color_muted())
                                .child(preview)
                                .when(collapsed_with_fade, |this| {
                                    this.child(
                                        div()
                                            .absolute()
                                            .bottom_0()
                                            .left_0()
                                            .right_0()
                                            .h(px(24.))
                                            .bg(linear_gradient(
                                                180.,
                                                linear_color_stop(color_panel().opacity(0.0), 0.),
                                                linear_color_stop(color_panel(), 1.),
                                            )),
                                    )
                                }),
                        )
                        .when(collapsed_with_fade, |this| {
                            this.child(
                                div()
                                    .id("track-modal-read-more")
                                    .mt_2()
                                    .cursor_pointer()
                                    .text_size(px(16.))
                                    .line_height(px(20.))
                                    .font_medium()
                                    .text_color(color_muted())
                                    .hover(|this| this.text_color(color_fg()))
                                    .child(self.tr("Читать полностью", "Read all"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(state) = &mut this.track_modal {
                                            state.lyrics_expanded = true;
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        .into_any_element(),
                );
            }
        }
        if !state.similar_tracks.is_empty() {
            let similar = state.similar_tracks.clone();
            let similar_queue = Arc::new(similar.clone());
            let mut rows: Vec<AnyElement> = Vec::new();
            for pair_start in (0..similar.len().min(8)).step_by(2) {
                let mut pair = div().h_flex().w_full().gap_4();
                for column in 0..2 {
                    let index = pair_start + column;
                    if let Some(similar_track) = similar.get(index) {
                        pair = pair.child(div().flex_1().min_w_0().child(self.track_row(
                            similar_track.clone(),
                            index,
                            TrackRowQueue::Snapshot(similar_queue.clone()),
                            false,
                            None,
                            false,
                            false,
                            false,
                            "modal-similar",
                            cx,
                        )));
                    }
                }
                rows.push(pair.into_any_element());
            }
            sections.push(
                div()
                    .v_flex()
                    .w_full()
                    .gap_4()
                    .child(
                        div()
                            .px_8()
                            .text_size(px(24.))
                            .line_height(px(26.))
                            .font_bold()
                            .text_color(color_fg())
                            .child(self.tr("Похожие треки", "Similar tracks")),
                    )
                    .child(div().v_flex().w_full().px_4().gap_0().children(rows))
                    .into_any_element(),
            );
        }

        let header = div()
            .v_flex()
            .w_full()
            .px_8()
            .items_center()
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_medium()
                    .text_color(color_muted())
                    .text_center()
                    .child(track_label),
            )
            .child(
                div()
                    .mt_2()
                    .px_8()
                    .text_size(px(title_size))
                    .line_height(px(title_line_height))
                    .font_bold()
                    .text_color(color_fg())
                    .text_center()
                    .child(track.title.clone()),
            )
            .child(
                div()
                    .mt_2()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_medium()
                    .text_color(color_muted())
                    .text_center()
                    .child(track.artist_line()),
            )
            .child(
                div()
                    .h_flex()
                    .mt_6()
                    .items_center()
                    .justify_center()
                    .gap_4()
                    .child(listen_button)
                    .child(like_button)
                    .child(menu_button),
            );

        Some(
            div().id("track-modal-backdrop").absolute().inset_0().child(
                div().h_flex().size_full().justify_end().p_4().child(
                    div()
                        .id("track-modal-panel")
                        .w(px(430.))
                        .max_w(px(430.))
                        .h_full()
                        .rounded(px(16.))
                        .border_1()
                        .border_color(color_border())
                        .bg(color_panel())
                        .shadow_lg()
                        .overflow_hidden()
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(
                            div().relative().size_full().child(close_button).child(
                                div()
                                    .id("track-modal-scroll")
                                    .size_full()
                                    .overflow_y_scrollbar()
                                    .py_6()
                                    .child(
                                        div().v_flex().w_full().child(header).child(
                                            div()
                                                .v_flex()
                                                .w_full()
                                                .mt(px(38.))
                                                .gap_8()
                                                .children(sections),
                                        ),
                                    ),
                            ),
                        ),
                ),
            ),
        )
    }

    fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.is_some() {
            self.context_menu = None;
            cx.notify();
            return;
        }
        if self.track_modal.is_some() {
            self.track_modal = None;
            cx.notify();
            return;
        }
        if self.command_palette_visible || self.onboarding_visible || self.changelog_visible {
            self.command_palette_visible = false;
            self.onboarding_visible = false;
            if self.changelog_visible {
                self.dismiss_changelog(cx);
                return;
            }
            cx.notify();
            return;
        }
        if matches!(self.page, Page::NowPlaying | Page::Lyrics) {
            self.page = self.return_page;
            self.page_transition_epoch = self.page_transition_epoch.wrapping_add(1);
            cx.notify();
        } else if matches!(
            self.page,
            Page::AlbumDetail | Page::ArtistDetail | Page::PlaylistDetail
        ) {
            self.go_back(cx);
        }
    }

    fn open_lyrics(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Lyrics && self.page != Page::NowPlaying {
            self.return_page = self.page;
        }
        self.page = Page::Lyrics;
        self.page_transition_epoch = self.page_transition_epoch.wrapping_add(1);
        let lyrics_match = self
            .current_track
            .as_ref()
            .is_some_and(|track| self.lyrics_track_id.as_ref() == Some(&track.id));
        if (!lyrics_match || self.lyrics.is_none()) && !self.lyrics_loading {
            self.request_lyrics(cx);
        } else {
            cx.notify();
        }
    }

    fn open_now_playing(&mut self, cx: &mut Context<Self>) {
        if self.current_track.is_none() {
            return;
        }
        if self.page != Page::Lyrics && self.page != Page::NowPlaying {
            self.return_page = self.page;
        }
        self.page = Page::NowPlaying;
        self.now_playing_sync_lyrics = false;
        self.now_playing_play_queue = false;
        self.page_transition_epoch = self.page_transition_epoch.wrapping_add(1);
        let lyrics_match = self
            .current_track
            .as_ref()
            .is_some_and(|track| self.lyrics_track_id.as_ref() == Some(&track.id));
        if (!lyrics_match || self.lyrics.is_none()) && !self.lyrics_loading {
            self.request_lyrics(cx);
        } else {
            cx.notify();
        }
    }

    fn toggle_wave_focus_mode(&mut self, cx: &mut Context<Self>) {
        self.wave_focus_mode = !self.wave_focus_mode;
        self.show_notice(if self.wave_focus_mode {
            "Фокус-режим: панель скрыта".into()
        } else {
            "Фокус-режим выключен".into()
        });
        cx.notify();
    }

    fn tr<'a>(&self, russian: &'a str, english: &'a str) -> &'a str {
        localized_interface_text(self.interface_language, russian, english)
    }

    fn eq_preset_label(&self, preset: EqPreset) -> &'static str {
        match preset {
            EqPreset::Default => self.tr("По умолчанию", "Default"),
            EqPreset::Custom => self.tr("Своя настройка", "Custom settings"),
            EqPreset::Classical => self.tr("Классическая музыка", "Classical Music"),
            EqPreset::Club | EqPreset::LegacyVocal => self.tr("Клубная музыка", "Club music"),
            EqPreset::Dance => self.tr("Танцевальная музыка", "Dance music"),
            EqPreset::BassBoost => self.tr("Усиление НЧ", "Enhanced bass"),
            EqPreset::BassAndTrebleBoost => self.tr("Усиление НЧ и ВЧ", "Enhanced bass and treble"),
            EqPreset::TrebleBoost => self.tr("Усиление ВЧ", "Enhanced treble"),
            EqPreset::Speakers => self.tr("Колонки ноутбука", "Laptop speakers"),
            EqPreset::LargeHall => self.tr("Большой зал", "Large Hall"),
            EqPreset::Concert => self.tr("Концерт", "Live"),
            EqPreset::Party => self.tr("Вечеринка", "Partying"),
            EqPreset::Pop => self.tr("Поп", "Pop"),
            EqPreset::Reggae => self.tr("Регги", "Reggae"),
            EqPreset::Rock => self.tr("Рок", "Rock"),
            EqPreset::Ska => self.tr("Ска", "Ska"),
            EqPreset::Soft => self.tr("Мягкое звучание", "Soft"),
            EqPreset::SoftRock => self.tr("Софт-рок", "Soft rock"),
            EqPreset::Techno => self.tr("Техно", "Techno"),
        }
    }

    fn set_interface_language(
        &mut self,
        language: InterfaceLanguage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.interface_language = language;
        if let Some(tray) = self.tray.as_mut() {
            tray.set_language(language.code());
        }

        let token_placeholder = self.tr("OAuth-токен Яндекс Музыки", "Yandex Music OAuth token");
        let search_placeholder = self.tr("Трек, альбом, исполнитель", "Track, album, artist");
        let command_placeholder = self.tr(
            "Действие, трек, плейлист, настройка… · Ctrl+N/P",
            "Action, track, playlist, setting… · Ctrl+N/P",
        );
        let playlist_placeholder = self.tr("Название плейлиста", "Playlist name");
        let rename_placeholder = self.tr("Новое название", "New name");
        let description_placeholder = self.tr("Описание плейлиста", "Playlist description");
        let cover_placeholder = self.tr("Путь к PNG/JPEG обложке", "Path to PNG/JPEG cover");
        let import_placeholder = self.tr(
            "Путь к JSON/CSV/TXT плейлиста",
            "Path to JSON/CSV/TXT playlist",
        );
        let detail_filter_placeholder = self.tr("Поиск в списке треков", "Search track list");
        let library_filter_placeholder = self.tr("Фильтр коллекции", "Collection filter");

        self.token_input.update(cx, |state, cx| {
            state.set_placeholder(token_placeholder, window, cx)
        });
        self.search_input.update(cx, |state, cx| {
            state.set_placeholder(search_placeholder, window, cx)
        });
        self.command_input.update(cx, |state, cx| {
            state.set_placeholder(command_placeholder, window, cx)
        });
        self.playlist_input.update(cx, |state, cx| {
            state.set_placeholder(playlist_placeholder, window, cx)
        });
        self.playlist_rename_input.update(cx, |state, cx| {
            state.set_placeholder(rename_placeholder, window, cx)
        });
        self.playlist_meta_input.update(cx, |state, cx| {
            state.set_placeholder(description_placeholder, window, cx)
        });
        self.playlist_cover_input.update(cx, |state, cx| {
            state.set_placeholder(cover_placeholder, window, cx)
        });
        self.import_input.update(cx, |state, cx| {
            state.set_placeholder(import_placeholder, window, cx)
        });
        self.detail_filter_input.update(cx, |state, cx| {
            state.set_placeholder(detail_filter_placeholder, window, cx)
        });
        self.library_filter_input.update(cx, |state, cx| {
            state.set_placeholder(library_filter_placeholder, window, cx)
        });

        self.persist_settings();
        cx.notify();
    }

    fn command_palette_items(&self, cx: &App) -> Vec<CommandPaletteItem> {
        let query = self.command_input.read(cx).value().trim().to_lowercase();
        let mut items = vec![
            CommandPaletteItem::action("home", self.tr("Перейти: Для вас", "Go: Home")),
            CommandPaletteItem::action("wave", self.tr("Перейти: Моя волна", "Go: My Vibe")),
            CommandPaletteItem::action(
                "library",
                self.tr("Перейти: Моя коллекция", "Go: My Collection"),
            ),
            CommandPaletteItem::action("chart", self.tr("Перейти: Чарт", "Go: Chart")),
            CommandPaletteItem::action("settings", self.tr("Перейти: Настройки", "Go: Settings")),
            CommandPaletteItem::action(
                "settings-animations",
                self.tr(
                    "Настройки: анимации и визуал",
                    "Settings: animations and visual",
                ),
            ),
            CommandPaletteItem::action(
                "settings-audio",
                self.tr("Настройки: звук и устройство", "Settings: audio and device"),
            ),
            CommandPaletteItem::action(
                "settings-privacy",
                self.tr(
                    "Настройки: кэш и приватность",
                    "Settings: cache and privacy",
                ),
            ),
            CommandPaletteItem::action("search", self.tr("Перейти: Поиск", "Go: Search")),
            CommandPaletteItem::action("queue", self.tr("Показать очередь", "Show queue")),
            CommandPaletteItem::action(
                "history",
                self.tr("Открыть историю прослушивания", "Open listening history"),
            ),
            CommandPaletteItem::action(
                "stats",
                self.tr(
                    "Открыть статистику прослушивания",
                    "Open listening statistics",
                ),
            ),
            CommandPaletteItem::action("mini", self.tr("Мини-плеер", "Mini player")),
            CommandPaletteItem::action("now", self.tr("Сейчас играет", "Playing now")),
            CommandPaletteItem::action("lyrics", self.tr("Текст песни", "Lyrics")),
            CommandPaletteItem::action(
                "wavefocus",
                self.tr("Фокус-режим Волны", "Wave focus mode"),
            ),
            CommandPaletteItem::action("startwave", self.tr("Запустить волну", "Start My Vibe")),
            CommandPaletteItem::action("discovery", self.tr("Discovery mix", "Discovery mix")),
            CommandPaletteItem::action("play", self.tr("Пауза / воспроизведение", "Pause / play")),
            CommandPaletteItem::action("next", self.tr("Следующий трек", "Next track")),
            CommandPaletteItem::action("prev", self.tr("Предыдущий трек", "Previous track")),
            CommandPaletteItem::action(
                "like",
                self.tr("Лайк текущего трека", "Like current track"),
            ),
            CommandPaletteItem::action("radio", self.tr("Радио по треку", "Track radio")),
            CommandPaletteItem::action("shuffle", self.tr("Перемешать", "Shuffle")),
            CommandPaletteItem::action("repeat", self.tr("Повтор", "Repeat")),
            CommandPaletteItem::action(
                "sleep",
                self.tr("Таймер сна 30 минут", "Sleep timer 30 minutes"),
            ),
            CommandPaletteItem::action(
                "sleepoff",
                self.tr("Выключить таймер сна", "Disable sleep timer"),
            ),
        ];
        if !query.is_empty() {
            if let Some(library) = self.library.as_ref() {
                items.extend(
                    library
                        .liked_tracks
                        .iter()
                        .filter(|track| {
                            format!("{} {}", track.title, track.artist_line())
                                .to_lowercase()
                                .contains(&query)
                        })
                        .take(6)
                        .map(|track| {
                            CommandPaletteItem::object(
                                format!("track:{}", track.id),
                                format!("{} — {}", track.title, track.artist_line()),
                                "Трек",
                            )
                        }),
                );
                items.extend(
                    library
                        .playlists
                        .iter()
                        .filter(|playlist| {
                            format!("{} {}", playlist.title, playlist.owner)
                                .to_lowercase()
                                .contains(&query)
                        })
                        .take(4)
                        .map(|playlist| {
                            CommandPaletteItem::object(
                                format!("playlist:{}:{}", playlist.uid, playlist.kind),
                                format!("{} · {}", playlist.title, playlist.owner),
                                "Плейлист",
                            )
                        }),
                );
                items.extend(
                    library
                        .albums
                        .iter()
                        .filter(|album| {
                            format!("{} {}", album.title, album.artists.join(", "))
                                .to_lowercase()
                                .contains(&query)
                        })
                        .take(4)
                        .map(|album| {
                            CommandPaletteItem::object(
                                format!("album:{}", album.id),
                                format!("{} · {}", album.title, album.artists.join(", ")),
                                "Альбом",
                            )
                        }),
                );
                items.extend(
                    library
                        .artists
                        .iter()
                        .filter(|artist| artist.name.to_lowercase().contains(&query))
                        .take(4)
                        .map(|artist| {
                            CommandPaletteItem::object(
                                format!("artist:{}", artist.id),
                                artist.name.clone(),
                                "Артист",
                            )
                        }),
                );
            }
            items.extend(
                self.history
                    .iter()
                    .filter(|entry| {
                        format!("{} {}", entry.track.title, entry.track.artist_line())
                            .to_lowercase()
                            .contains(&query)
                    })
                    .take(4)
                    .map(|entry| {
                        CommandPaletteItem::object(
                            format!("track:{}", entry.track.id),
                            format!("{} — {}", entry.track.title, entry.track.artist_line()),
                            "История",
                        )
                    }),
            );
        }
        items
            .into_iter()
            .filter(|item| {
                query.is_empty()
                    || item.label.to_lowercase().contains(&query)
                    || item.command.contains(&query)
            })
            .take(24)
            .collect()
    }

    fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_palette_visible = !self.command_palette_visible;
        self.command_index = 0;
        if self.command_palette_visible {
            self.command_input.update(cx, |input, cx| {
                input.set_value("", window, cx);
            });
            // Input появляется только в следующем кадре. Фокус после первого кадра
            // всё ещё может опередить paint, поэтому ждём второй frame boundary.
            cx.on_next_frame(window, |_this, window, cx| {
                cx.on_next_frame(window, |this, window, cx| {
                    if !this.command_palette_visible {
                        return;
                    }
                    let input = this.command_input.clone();
                    input.update(cx, |input, cx| {
                        input.focus_handle(cx).focus(window, cx);
                    });
                });
            });
        }
        cx.notify();
    }

    fn toggle_mini_player(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mini_player = !self.mini_player;
        self.persist_settings();
        if self.mini_player {
            self.normal_window_size = Some(window.viewport_size());
            window.resize(size(
                px(460.),
                px(if self.mini_player_expanded {
                    306.
                } else {
                    168.
                }),
            ));
        } else {
            window.resize(
                self.normal_window_size
                    .take()
                    .unwrap_or_else(|| size(px(1180.), px(780.))),
            );
        }
        // После resize/unmount прежнего input keyboard focus иногда остаётся
        // на уже удалённом элементе; root focus делает shortcuts доступными
        // сразу и в маленьком окне, и после возврата в основной интерфейс.
        window.activate_window();
        self.root_focus.focus(window, cx);
        cx.on_next_frame(window, |this, window, cx| {
            window.activate_window();
            this.root_focus.focus(window, cx);
        });
        cx.notify();
    }

    fn toggle_mini_player_expanded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mini_player_expanded = !self.mini_player_expanded;
        self.persist_settings();
        if self.mini_player {
            window.resize(size(
                px(460.),
                px(if self.mini_player_expanded {
                    306.
                } else {
                    168.
                }),
            ));
        }
        cx.notify();
    }

    fn request_mini_player_toggle(&mut self, cx: &mut Context<Self>) {
        // Command palette не имеет прямого доступа к Window. Запрос помечается
        // здесь, а фактический resize выполняется в следующем render.
        self.mini_player_requested = true;
        cx.notify();
    }

    fn render_mini_player(&mut self, cx: &mut Context<Self>) -> Div {
        let progress = if self.duration > 0.0 {
            (self.position / self.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        div()
            .h_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .gap_3()
            .p_3()
            .when_some(self.current_track.clone(), |this, track| {
                this.child(cover(
                    track.cover_url("300x300"),
                    if self.mini_player_expanded {
                        108.0
                    } else {
                        82.0
                    },
                    false,
                ))
                .child(
                    div()
                        .v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .font_semibold()
                                .text_color(color_fg())
                                .child(track.title.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_sm()
                                .text_color(color_muted())
                                .child(track.artist_line()),
                        )
                        .child(if self.mini_player_expanded {
                            div()
                                .v_flex()
                                .w_full()
                                .gap_1()
                                .child(Slider::new(&self.seek_slider))
                                .child(
                                    div()
                                        .h_flex()
                                        .justify_between()
                                        .text_xs()
                                        .text_color(color_dim())
                                        .child(fmt_secs(self.position))
                                        .child(fmt_secs(self.duration)),
                                )
                        } else {
                            div()
                                .h(px(4.))
                                .w_full()
                                .rounded_full()
                                .bg(color_fg().opacity(0.12))
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(progress))
                                        .rounded_full()
                                        .bg(color_yellow()),
                                )
                        })
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("mini-prev")
                                        .ghost()
                                        .small()
                                        .icon(IconName::SkipBack)
                                        .accessibility_label(
                                            self.tr("Предыдущий трек", "Previous track"),
                                        )
                                        .disabled(self.current_track.is_none())
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.previous_track(cx)),
                                        ),
                                )
                                .child(
                                    Button::new("mini-play")
                                        .primary()
                                        .accessibility_label(
                                            self.tr("Пауза или воспроизведение", "Pause or play"),
                                        )
                                        .disabled(self.current_track.is_none())
                                        .icon(if self.paused || self.player_empty {
                                            IconName::Play
                                        } else {
                                            IconName::Pause
                                        })
                                        .loading(self.audio_loading)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.toggle_play(cx)),
                                        ),
                                )
                                .child(
                                    Button::new("mini-next")
                                        .ghost()
                                        .small()
                                        .icon(IconName::SkipForward)
                                        .accessibility_label(
                                            self.tr("Следующий трек", "Next track"),
                                        )
                                        .disabled(self.current_track.is_none())
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.next_track(true, cx)),
                                        ),
                                )
                                .child(
                                    Button::new("mini-like")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Heart)
                                        .accessibility_label(self.tr("Лайк", "Like"))
                                        .selected(self.liked_ids.contains(&track.id))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_like_current(cx)
                                        })),
                                )
                                .when(self.mini_player_expanded, |this| {
                                    this.child(
                                        Button::new("mini-dislike")
                                            .ghost()
                                            .small()
                                            .icon(IconName::ThumbsDown)
                                            .accessibility_label(self.tr("Не нравится", "Dislike"))
                                            .selected(self.disliked_ids.contains(&track.id))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.dislike_current(cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("mini-shuffle")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Shuffle)
                                            .accessibility_label(self.tr("Перемешать", "Shuffle"))
                                            .selected(self.shuffle)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_shuffle(cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("mini-repeat")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Repeat)
                                            .accessibility_label(self.tr("Повтор", "Repeat"))
                                            .selected(self.repeat != RepeatMode::Off)
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.cycle_repeat(cx)),
                                            ),
                                    )
                                    .child(
                                        Button::new("mini-lyrics")
                                            .ghost()
                                            .small()
                                            .icon(IconName::MicVocal)
                                            .accessibility_label(self.tr("Текст", "Lyrics"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.toggle_mini_player(window, cx);
                                                this.open_lyrics(cx);
                                            })),
                                    )
                                }),
                        ),
                )
            })
            .when(self.current_track.is_none(), |this| {
                this.child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_color(color_muted())
                        .child(self.tr(
                            "Выберите трек для mini player",
                            "Choose a track for mini player",
                        )),
                )
            })
            .child(
                Button::new("mini-expand-mode")
                    .ghost()
                    .icon(if self.mini_player_expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronUp
                    })
                    .accessibility_label(if self.mini_player_expanded {
                        "Компактный mini player"
                    } else {
                        "Расширенный mini player"
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_mini_player_expanded(window, cx)
                    })),
            )
            .child(
                Button::new("mini-restore")
                    .ghost()
                    .icon(IconName::Maximize)
                    .accessibility_label(self.tr("Развернуть окно", "Restore window"))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.toggle_mini_player(window, cx)),
                    ),
            )
    }

    fn run_command_palette_item(&mut self, command: &str, cx: &mut Context<Self>) {
        self.command_palette_visible = false;
        if let Some(track_id) = command.strip_prefix("track:") {
            if let Some(library) = self.library.as_ref() {
                if let Some(index) = library
                    .liked_tracks
                    .iter()
                    .position(|track| track.id == track_id)
                {
                    let tracks = library.liked_tracks.clone();
                    self.play_tracks(tracks, index, cx);
                    return;
                }
            }
            if let Some(track) = self
                .history
                .iter()
                .find(|entry| entry.track.id == track_id)
                .map(|entry| entry.track.clone())
            {
                self.play_tracks(vec![track], 0, cx);
            }
            return;
        }
        if let Some(album_id) = command.strip_prefix("album:") {
            self.open_album(album_id.to_string(), None, cx);
            return;
        }
        if let Some(artist_id) = command.strip_prefix("artist:") {
            if let Some(artist) = self.library.as_ref().and_then(|library| {
                library
                    .artists
                    .iter()
                    .find(|artist| artist.id == artist_id)
                    .cloned()
            }) {
                self.open_artist(artist, None, cx);
            }
            return;
        }
        if let Some(playlist_ref) = command.strip_prefix("playlist:") {
            let mut parts = playlist_ref.split(':');
            if let (Some(uid), Some(kind)) = (
                parts.next().and_then(|value| value.parse::<u64>().ok()),
                parts.next().and_then(|value| value.parse::<u64>().ok()),
            ) {
                if let Some(playlist) = self.library.as_ref().and_then(|library| {
                    library
                        .playlists
                        .iter()
                        .find(|playlist| playlist.uid == uid && playlist.kind == kind)
                        .cloned()
                }) {
                    self.open_playlist(playlist, None, cx);
                }
            }
            return;
        }
        match command {
            "home" => self.open_main_page(Page::Home, cx),
            "wave" => self.open_main_page(Page::Wave, cx),
            "library" => self.open_main_page(Page::Library, cx),
            "chart" => self.open_main_page(Page::Chart, cx),
            "settings" | "settings-animations" | "settings-audio" | "settings-privacy" => {
                self.open_main_page(Page::Settings, cx)
            }
            "search" => self.open_main_page(Page::Search, cx),
            "queue" => self.show_queue_focus_current(cx),
            "history" => {
                self.library_tab = LibraryTab::History;
                self.open_main_page(Page::Library, cx);
            }
            "stats" => {
                self.library_tab = LibraryTab::Stats;
                self.open_main_page(Page::Library, cx);
            }
            "mini" => self.request_mini_player_toggle(cx),
            "now" => self.open_now_playing(cx),
            "lyrics" => self.open_lyrics(cx),
            "wavefocus" => self.toggle_wave_focus_mode(cx),
            "startwave" => {
                self.open_main_page(Page::Wave, cx);
                self.start_wave(cx);
            }
            "discovery" => self.load_discovery_mix(cx),
            "play" => self.toggle_play(cx),
            "next" => self.next_track(true, cx),
            "prev" => self.previous_track(cx),
            "like" => self.toggle_like_current(cx),
            "radio" => self.load_track_radio(cx),
            "shuffle" => self.toggle_shuffle(cx),
            "repeat" => self.cycle_repeat(cx),
            "sleep" => self.set_sleep_timer(Some(30), cx),
            "sleepoff" => self.set_sleep_timer(None, cx),
            _ => {}
        }
        cx.notify();
    }

    fn move_command_palette_selection(&mut self, direction: isize, cx: &mut Context<Self>) {
        if !self.command_palette_visible {
            return;
        }
        let len = self.command_palette_items(cx).len().min(9);
        if len == 0 {
            self.command_index = 0;
        } else {
            let current = self.command_index.min(len - 1) as isize;
            self.command_index = (current + direction).rem_euclid(len as isize) as usize;
        }
        cx.notify();
    }

    fn run_first_command_palette_item(&mut self, cx: &mut Context<Self>) {
        let items = self.command_palette_items(cx);
        if items.is_empty() {
            return;
        }
        let index = self.command_index.min(items.len() - 1);
        let command = items[index].command.clone();
        self.run_command_palette_item(&command, cx);
    }

    fn dismiss_onboarding(&mut self, cx: &mut Context<Self>) {
        self.onboarding_seen = true;
        self.onboarding_visible = false;
        self.persist_settings();
        cx.notify();
    }

    fn render_onboarding(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("onboarding-backdrop")
            .absolute()
            .inset_0()
            .bg(SCRIM_BLACK.opacity(0.64))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .child(
                div()
                    .v_flex()
                    .w(px(560.))
                    .gap_4()
                    .p_6()
                    .rounded_3xl()
                    .bg(color_panel().opacity(0.98))
                    .border_1()
                    .border_color(color_fg().opacity(0.08))
                    .shadow_lg()
                    .child(div().text_2xl().font_bold().text_color(color_fg()).child(self.tr("Добро пожаловать в YandexFast", "Welcome to YandexFast")))
                    .child(muted(self.tr("Быстрый старт: запустите Мою волну, зажмите Cmd/Ctrl для подсказок, откройте Cmd/Ctrl+K для команд, а в книгах используйте ±15 секунд, скорость и закладки.", "Quick start: launch My Vibe, hold Cmd/Ctrl for hints, open Cmd/Ctrl+K for commands, and use ±15 seconds, speed and bookmarks in books.")))
                    .child(muted(self.tr("Волна показывает karaoke-строки, фон подстраивается под обложку, а в библиотеке есть локальная история и статистика. Скачивания треков нет — только стриминг.", "Wave shows karaoke lines, the background adapts to the cover, and the library contains local history and statistics. There is no track downloading — streaming only.")))
                    .child(
                        Button::new("onboarding-start")
                            .primary()
                            .label(self.tr("Понятно, начать", "Got it, start"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.dismiss_onboarding(cx);
                            })),
                    ),
            )
    }

    fn render_changelog_overlay(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (version, lines) = latest_changelog();
        let changelog_width = (self.viewport_width - 80.0).clamp(300.0, 620.0);
        let changelog_height = self
            .observed_window_size
            .map(|(_, height)| height as f32 - 80.0)
            .unwrap_or(640.0)
            .clamp(360.0, 640.0);
        div()
            .id("changelog-backdrop")
            .absolute()
            .inset_0()
            .bg(SCRIM_BLACK.opacity(0.66))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .child(
                div()
                    .v_flex()
                    .w(px(changelog_width))
                    .max_h(px(changelog_height))
                    .gap_3()
                    .p_6()
                    .rounded_3xl()
                    .bg(color_panel().opacity(0.985))
                    .border_1()
                    .border_color(color_fg().opacity(0.08))
                    .shadow_lg()
                    .child(
                        div()
                            .text_2xl()
                            .font_bold()
                            .text_color(color_fg())
                            .child(format!("Что нового в {version}")),
                    )
                    .child(muted("Короткие release notes встроены в приложение, поэтому после обновления не нужно открывать GitHub."))
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_h_0()
                            .gap_2()
                            .overflow_y_scrollbar()
                            .children(lines.into_iter().map(|line| {
                                let heading = line.starts_with("###");
                                let clean = line.trim_start_matches("### ").replace("**", "").replace('`', "");
                                if heading {
                                    div()
                                        .pt_1()
                                        .text_size(px(14.5))
                                        .line_height(px(21.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color_accent_text())
                                        .child(clean)
                                        .into_any_element()
                                } else if let Some(bullet) = clean.strip_prefix("- ") {
                                    div()
                                        .h_flex()
                                        .w_full()
                                        .gap_2()
                                        .items_start()
                                        .child(
                                            div()
                                                .mt(px(6.))
                                                .w(px(5.))
                                                .h(px(5.))
                                                .rounded_full()
                                                .flex_shrink_0()
                                                .bg(color_yellow().opacity(0.82)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(13.5))
                                                .line_height(px(18.5))
                                                .text_color(color_fg().opacity(0.84))
                                                .child(bullet.to_string()),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_size(px(13.5))
                                        .line_height(px(18.5))
                                        .text_color(color_fg().opacity(0.82))
                                        .child(clean)
                                        .into_any_element()
                                }
                            })),
                    )
                    .child(
                        Button::new("changelog-close")
                            .primary()
                            .label(self.tr("Понятно", "Got it"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.dismiss_changelog(cx);
                            })),
                    ),
            )
    }

    fn render_command_palette(&mut self, cx: &mut Context<Self>) -> Div {
        let items = self.command_palette_items(cx);
        let has_items = !items.is_empty();
        let palette_width = (self.viewport_width - 80.0).clamp(280.0, 600.0);
        div()
            .absolute()
            .top(px(86.))
            .left(relative(0.5))
            .ml(-px(palette_width / 2.0))
            .w(px(palette_width))
            .v_flex()
            .gap_2()
            .p_3()
            .rounded_2xl()
            .bg(color_black())
            .border_1()
            .border_color(color_fg().opacity(0.08))
            .shadow_lg()
            .child(Input::new(&self.command_input).rounded_xl())
            .when(!has_items, |this| {
                this.child(
                    div()
                        .px_3()
                        .py_4()
                        .text_center()
                        .text_color(color_muted())
                        .child(self.tr("Команда не найдена", "Command not found")),
                )
            })
            .children(items.into_iter().take(9).enumerate().map(|(index, item)| {
                let command = item.command.clone();
                let selected = index == self.command_index;
                div()
                    .id(format!("command-{}-{index}", item.command))
                    .h_flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded_xl()
                    .bg(if selected {
                        color_fg().opacity(0.11)
                    } else {
                        color_fg().opacity(0.045)
                    })
                    .cursor_pointer()
                    .text_color(color_fg())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(item.label.clone()),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_full()
                            .bg(color_fg().opacity(if selected { 0.12 } else { 0.07 }))
                            .text_xs()
                            .text_color(color_muted())
                            .child(match item.category {
                                "Действие" => self.tr("Действие", "Action"),
                                "Трек" => self.tr("Трек", "Track"),
                                "Плейлист" => self.tr("Плейлист", "Playlist"),
                                "Альбом" => self.tr("Альбом", "Album"),
                                "Артист" => self.tr("Артист", "Artist"),
                                "История" => self.tr("История", "History"),
                                category => category,
                            }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.run_command_palette_item(&command, cx);
                        this.root_focus.focus(window, cx);
                    }))
            }))
    }

    fn nav_item(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        page: Page,
        cx: &mut Context<Self>,
    ) -> ListItem {
        let active = self.page == page;
        let shortcut = match page {
            Page::Home => Some("1"),
            Page::Wave => Some("2"),
            Page::Library => Some("3"),
            Page::Chart => Some("4"),
            Page::Settings => Some("5"),
            Page::Stations => Some("6"),
            Page::Search => Some("F"),
            _ => None,
        }
        .filter(|_| self.navigation_hints_visible());
        let collapsed = self.collapsed_sidebar();
        let item = ListItem::new(id).rounded_3xl();
        let item = item.py_3();
        let item = if collapsed {
            item.px_3()
        } else {
            item.pl_3().pr_8()
        };
        item.accessibility_label(label)
            .child(
                div()
                    .relative()
                    .h_flex()
                    .w_full()
                    .gap_4()
                    .items_center()
                    .when(collapsed, |this| this.justify_center())
                    .text_color(color_fg())
                    .child(Icon::new(icon).size_6().text_color(if active {
                        color_fg()
                    } else {
                        color_muted()
                    }))
                    .when(!collapsed, |this| {
                        this.child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(if active { color_fg() } else { color_muted() })
                                .child(label),
                        )
                        .child(div().flex_1())
                    })
                    .when_some(shortcut.filter(|_| !collapsed), |this, shortcut| {
                        this.child(inline_shortcut_badge(shortcut))
                    })
                    .when_some(shortcut.filter(|_| collapsed), |this, shortcut| {
                        this.child(overlay_shortcut_badge(shortcut))
                    }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if id == "nav-nonmusic" {
                    this.library_tab = LibraryTab::Podcasts;
                }
                this.open_main_page(page, cx);
                this.root_focus.focus(window, cx);
            }))
    }

    fn smart_home_collections(&self) -> Vec<(&'static str, String, String, Vec<Track>)> {
        let mut known: HashMap<String, Track> = HashMap::new();
        for track in self
            .library
            .as_ref()
            .map(|library| library.liked_tracks.as_slice())
            .unwrap_or(&[])
            .iter()
            .chain(self.history.iter().map(|entry| &entry.track))
        {
            known
                .entry(track.id.clone())
                .or_insert_with(|| track.clone());
        }
        if known.len() < 8 {
            return Vec::new();
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let recent_ids: HashSet<String> = self
            .history
            .iter()
            .take(80)
            .map(|entry| entry.track.id.clone())
            .collect();
        let mut ranked: Vec<(String, u64)> = self
            .stats
            .seconds_by_track
            .iter()
            .filter(|(id, seconds)| known.contains_key(*id) && **seconds >= 20)
            .map(|(id, seconds)| (id.clone(), *seconds))
            .collect();
        ranked.sort_by_key(|(_, seconds)| std::cmp::Reverse(*seconds));
        let ranked_ids: Vec<String> = ranked.into_iter().map(|(id, _)| id).collect();
        let mut collections = Vec::new();
        let collect_unique = |ids: Vec<String>, limit: usize| {
            let mut seen = HashSet::new();
            let mut tracks = Vec::new();
            for id in ids {
                if seen.insert(id.clone()) {
                    if let Some(track) = known.get(&id) {
                        tracks.push(track.clone());
                    }
                }
                if tracks.len() >= limit {
                    break;
                }
            }
            tracks
        };
        let frequent = collect_unique(ranked_ids.clone(), 10);
        if frequent.len() >= 4 {
            collections.push((
                "smart-frequent",
                self.tr("Часто слушаемое", "Often played").to_string(),
                self.tr("Ваши самые повторяемые треки", "Your most replayed tracks")
                    .to_string(),
                frequent,
            ));
        }
        let forgotten: Vec<String> = self
            .library
            .as_ref()
            .map(|library| library.liked_tracks.as_slice())
            .unwrap_or(&[])
            .iter()
            .filter(|track| !recent_ids.contains(&track.id))
            .map(|track| track.id.clone())
            .collect();
        let forgotten = collect_unique(forgotten, 10);
        if forgotten.len() >= 4 {
            collections.push((
                "smart-forgotten",
                self.tr("Забытые любимые", "Forgotten favorites")
                    .to_string(),
                self.tr(
                    "Лайкнутые треки, которые давно не звучали",
                    "Liked tracks you have not played lately",
                )
                .to_string(),
                forgotten,
            ));
        }
        let mut older = self
            .history
            .iter()
            .filter(|entry| now.saturating_sub(entry.played_at) >= 7 * 24 * 3600)
            .map(|entry| entry.track.id.clone())
            .collect::<Vec<_>>();
        older.reverse();
        let rediscover = collect_unique(older, 10);
        if rediscover.len() >= 4 {
            collections.push((
                "smart-rediscover",
                self.tr("Вернуться к старому", "Rediscover").to_string(),
                self.tr(
                    "Треки из истории недели назад и раньше",
                    "Tracks from a week ago and earlier",
                )
                .to_string(),
                rediscover,
            ));
        }
        let focus: Vec<String> = self
            .library
            .as_ref()
            .map(|library| library.liked_tracks.as_slice())
            .unwrap_or(&[])
            .iter()
            .filter(|track| (80_000..=230_000).contains(&track.duration_ms))
            .map(|track| track.id.clone())
            .collect();
        let focus = collect_unique(focus, 10);
        if focus.len() >= 4 {
            collections.push((
                "smart-focus",
                self.tr("Короткий фокус", "Short focus").to_string(),
                self.tr(
                    "Компактные треки для рабочего ритма",
                    "Compact tracks for a work rhythm",
                )
                .to_string(),
                focus,
            ));
        }
        // Разные коллекции часто пересекаются по трекам и альбомам. Сдвигаем
        // первый элемент так, чтобы обложки в одной полке не повторялись.
        let mut used_covers = HashSet::new();
        for (_, _, _, tracks) in &mut collections {
            let unique_index = tracks
                .iter()
                .position(|track| !used_covers.contains(&track.cover_url("400x400")));
            if let Some(index) = unique_index {
                tracks.rotate_left(index);
                if let Some(track) = tracks.first() {
                    used_covers.insert(track.cover_url("400x400"));
                }
            }
        }
        collections
    }

    fn smart_collection_card(
        &self,
        key: &'static str,
        title: String,
        subtitle: String,
        tracks: Vec<Track>,
        cx: &mut Context<Self>,
    ) -> ListItem {
        let cover_url = tracks
            .first()
            .map(|track| track.cover_url("400x400"))
            .unwrap_or_default();
        let play_tracks = tracks.clone();
        ListItem::new(key)
            .w(px(172.))
            .flex_shrink_0()
            .accessibility_label(format!("{title}, {subtitle}"))
            .child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(cover(cover_url, 172.0, false))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .font_semibold()
                            .text_color(color_fg())
                            .child(title),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_xs()
                            .text_color(color_muted())
                            .child(format!("{} · {} треков", subtitle, tracks.len())),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.play_tracks(play_tracks.clone(), 0, cx);
            }))
    }

    fn card(
        &self,
        action: CardAction,
        title: String,
        subtitle: String,
        cover_url: String,
        cx: &mut Context<Self>,
    ) -> ListItem {
        let id = match &action {
            CardAction::Album(id) => format!("album-card-{id}"),
            CardAction::Artist(a) => format!("artist-card-{}", a.id),
            CardAction::Playlist(p) => format!("playlist-card-{}-{}", p.uid, p.kind),
        };
        let context_action = action.clone();
        let artist_card = matches!(action, CardAction::Artist(_));
        let element_id = id.clone();
        let (liked, pinned) = match &action {
            CardAction::Album(album_id) => (
                self.library
                    .as_ref()
                    .is_some_and(|library| library.albums.iter().any(|item| item.id == *album_id)),
                self.pinned_albums.contains(album_id),
            ),
            CardAction::Artist(artist) => (
                self.library
                    .as_ref()
                    .is_some_and(|library| library.artists.iter().any(|item| item.id == artist.id)),
                self.pinned_artists.contains(&artist.id),
            ),
            CardAction::Playlist(playlist) => (
                self.liked_playlist_keys
                    .contains(&(playlist.uid, playlist.kind))
                    || self.library.as_ref().is_some_and(|library| {
                        library
                            .playlists
                            .iter()
                            .any(|item| item.kind == playlist.kind && item.uid == playlist.uid)
                    }),
                self.pinned_playlists
                    .contains(&Self::playlist_key(playlist)),
            ),
        };
        let play_action = action.clone();
        let like_action = action.clone();
        let pin_action = action.clone();
        let menu_action = action.clone();
        let carousel_width = self.content_width_estimate();
        let carousel_card_width = if self.viewport_width >= 1690.0 && self.viewport_width <= 1920.0
        {
            carousel_width / 7.0 - 16.0 * 6.0 / 7.0
        } else if self.viewport_width >= 1400.0 && self.viewport_width < 1690.0 {
            carousel_width / 6.0 - 16.0 * 5.0 / 6.0
        } else if self.viewport_width >= 1240.0 && self.viewport_width < 1400.0 {
            carousel_width / 5.0 - 16.0 * 4.0 / 5.0
        } else {
            carousel_width
        };
        let card_width = carousel_card_width.clamp(170.0, 210.0);
        let cover_radius = if artist_card { card_width / 2.0 } else { 8.0 };
        let card_controls_enabled = self.viewport_width >= 768.0;
        let show_card_like = self.viewport_width > 1150.0 && card_width >= 172.0;
        let cover_with_controls = div()
            .relative()
            .group("entity-card")
            .size(px(card_width))
            .child(cover(cover_url.clone(), card_width, artist_card))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(cover_radius))
                    .bg(color_black().opacity(if light_theme() { 0.5 } else { 0.64 }))
                    .p_3()
                    .v_flex()
                    .justify_between()
                    .invisible()
                    .when(card_controls_enabled, |this| {
                        this.group_hover("entity-card", |style| style.visible())
                    })
                    .child(div().h_flex().w_full().justify_end().child({
                        Button::new(format!("card-pin-{element_id}"))
                            .secondary()
                            .rounded_full()
                            .with_size(px(32.))
                            .icon(if pinned {
                                IconName::BookmarkCheck
                            } else {
                                IconName::Bookmark
                            })
                            .selected(pinned)
                            .accessibility_label(if pinned {
                                self.tr("Открепить", "Unpin")
                            } else {
                                self.tr("Закрепить", "Pin")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                match pin_action.clone() {
                                    CardAction::Album(album_id) => {
                                        this.toggle_album_pin(album_id, cx)
                                    }
                                    CardAction::Artist(artist) => {
                                        this.toggle_artist_pin(artist, cx)
                                    }
                                    CardAction::Playlist(playlist) => {
                                        this.toggle_playlist_pin(playlist, cx)
                                    }
                                }
                            }))
                    }))
                    .child(
                        div()
                            .h_flex()
                            .w_full()
                            .items_end()
                            .justify_between()
                            .child(
                                Button::new(format!("card-play-{element_id}"))
                                    .primary()
                                    .rounded_full()
                                    .with_size(px(48.))
                                    .icon(IconName::Play)
                                    .accessibility_label(self.tr("Слушать", "Play"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.play_card_action(play_action.clone(), cx)
                                    })),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new(format!("card-menu-{element_id}"))
                                            .secondary()
                                            .rounded_full()
                                            .with_size(px(32.))
                                            .icon(IconName::Ellipsis)
                                            .accessibility_label(
                                                self.tr("Контекстное меню", "Context menu"),
                                            )
                                            .on_click(cx.listener(
                                                move |this, event: &ClickEvent, _, cx| {
                                                    cx.stop_propagation();
                                                    let target = match menu_action.clone() {
                                                        CardAction::Album(id) => {
                                                            ContextMenuTarget::Album(id)
                                                        }
                                                        CardAction::Artist(artist) => {
                                                            ContextMenuTarget::Artist(artist)
                                                        }
                                                        CardAction::Playlist(playlist) => {
                                                            ContextMenuTarget::Playlist(playlist)
                                                        }
                                                    };
                                                    this.open_context_menu(
                                                        target,
                                                        event.position(),
                                                        cx,
                                                    );
                                                },
                                            )),
                                    )
                                    .when(show_card_like, |this| {
                                        this.child(
                                            Button::new(format!("card-like-{element_id}"))
                                                .secondary()
                                                .rounded_full()
                                                .with_size(px(32.))
                                                .icon(Icon::new(IconName::Heart).text_color(
                                                    if liked {
                                                        color_accent_text()
                                                    } else {
                                                        color_fg()
                                                    },
                                                ))
                                                .selected(liked)
                                                .accessibility_label(if liked {
                                                    self.tr("В избранном", "Liked")
                                                } else {
                                                    self.tr("В избранное", "Add to favorites")
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    match like_action.clone() {
                                                        CardAction::Album(id) => this.like_object(
                                                            "album", id, 0, 0, !liked, cx,
                                                        ),
                                                        CardAction::Artist(artist) => this
                                                            .like_object(
                                                                "artist", artist.id, 0, 0, !liked,
                                                                cx,
                                                            ),
                                                        CardAction::Playlist(playlist) => this
                                                            .like_object(
                                                                "playlist",
                                                                String::new(),
                                                                playlist.uid,
                                                                playlist.kind,
                                                                !liked,
                                                                cx,
                                                            ),
                                                    }
                                                })),
                                        )
                                    }),
                            ),
                    ),
            );
        ListItem::new(id)
            .w(px(card_width))
            .flex_shrink_0()
            .accessibility_label(format!("{title}, {subtitle}"))
            .child(
                div().v_flex().gap_2().child(cover_with_controls).child(
                    div()
                        .v_flex()
                        .w_full()
                        .min_h(px(60.))
                        .gap_1()
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_medium()
                                .text_color(color_fg())
                                .child(title),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_medium()
                                .text_color(color_muted())
                                .child(subtitle),
                        ),
                ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    let target = match context_action.clone() {
                        CardAction::Album(id) => ContextMenuTarget::Album(id),
                        CardAction::Artist(artist) => ContextMenuTarget::Artist(artist),
                        CardAction::Playlist(playlist) => ContextMenuTarget::Playlist(playlist),
                    };
                    this.open_context_menu(target, event.position, cx);
                }),
            )
            .on_click(
                cx.listener(move |this, _, window, cx| match action.clone() {
                    CardAction::Album(id) => this.open_album(id, Some(window), cx),
                    CardAction::Artist(artist) => this.open_artist(artist, Some(window), cx),
                    CardAction::Playlist(playlist) => {
                        this.open_playlist(playlist, Some(window), cx)
                    }
                }),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn track_row(
        &self,
        track: Track,
        index: usize,
        tracks: TrackRowQueue,
        wave: bool,
        editable_playlist: Option<Playlist>,
        queue_reorder: bool,
        show_album: bool,
        keyboard_selected: bool,
        row_salt: &str,
        cx: &mut Context<Self>,
    ) -> ListItem {
        let current = self
            .current_track
            .as_ref()
            .is_some_and(|t| t.id == track.id);
        let editable_row = editable_playlist.is_some();
        let detail_filter_empty = self.detail_filter_input.read(cx).value().trim().is_empty();
        let multi_selected = (queue_reorder && self.queue_selected.contains(&index))
            || (editable_row && self.detail_selected.contains(&index));
        let liked = self.liked_ids.contains(&track.id);
        let duration = track.duration_ms as f64 / 1000.0;
        let unavailable = !track.available || track.duration_ms == 0;
        let progress_position = if track.remember_position && !track.stream_finished {
            if current {
                Some(self.position)
            } else {
                track
                    .stream_position_sec
                    .or_else(|| self.playback_positions.get(&track.id).copied())
            }
        } else {
            None
        }
        .filter(|position| *position >= 1.0 && *position + 1.0 < duration);
        let row_width = self.content_width_estimate();
        let narrow_row = row_width < 620.0;
        let very_narrow_row = row_width < 400.0;
        let compact_row = self.compact_tracklist || very_narrow_row;
        let album_position_row = self.page == Page::AlbumDetail;
        let item = ListItem::new(format!("track-{row_salt}-{}-{}", track.id, index))
            .w_full()
            .px_2()
            .rounded_lg();
        let item = if compact_row {
            item.py_1()
        } else {
            item.py_2()
        };
        item.bg(if multi_selected {
            color_fg().opacity(0.12)
        } else if keyboard_selected {
            color_fg().opacity(0.08)
        } else {
            color_black().opacity(0.0)
        })
        .accessibility_label(format!("{} — {}", track.artist_line(), track.title))
        .opacity(if unavailable { 0.56 } else { 1.0 })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener({
                let track = track.clone();
                let tracks = tracks.clone();
                move |this, event: &MouseDownEvent, _, cx| {
                    this.open_context_menu(
                        ContextMenuTarget::Track {
                            track: track.clone(),
                            tracks: tracks.clone(),
                            index,
                            wave,
                        },
                        event.position,
                        cx,
                    );
                }
            }),
        )
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if queue_reorder && event.dragging() {
                if let Some(from) = this.queue_dragging {
                    if from != index {
                        this.move_queue_track(from, index, cx);
                        this.queue_dragging = Some(index);
                    }
                }
            }
            if editable_row && event.dragging() {
                if let Some(from) = this.detail_dragging {
                    if from != index {
                        if let Some(DetailData::Playlist { tracks, .. }) = &mut this.detail {
                            if from < tracks.len() && index < tracks.len() {
                                let track = tracks.remove(from);
                                tracks.insert(index, track);
                                this.detail_dragging = Some(index);
                                this.detail_selected.clear();
                                this.detail_selection_anchor = None;
                                cx.notify();
                            }
                        }
                    }
                }
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.queue_dragging.take().is_some() {
                    cx.notify();
                }
                this.finish_detail_drag(cx);
            }),
        )
        .child(
            div()
                .relative()
                .group("track-row")
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(if narrow_row { 8.0 } else { 12.0 }))
                .when(keyboard_selected && self.playback_hints_visible(), |this| {
                    this.child(overlay_shortcut_badge("Enter"))
                        .child(overlay_shortcut_badge_lower("⌃Enter"))
                })
                .child(
                    div()
                        .id(format!("play-track-{}-{}", track.id, index))
                        .h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(if narrow_row || self.page == Page::AlbumDetail {
                            8.0
                        } else {
                            12.0
                        }))
                        .cursor_pointer()
                        .when(!compact_row, |this| {
                            if album_position_row {
                                this.child(
                                    div()
                                        .relative()
                                        .size(px(28.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            div()
                                                .text_size(px(14.))
                                                .line_height(px(20.))
                                                .font_medium()
                                                .text_color(if unavailable {
                                                    color_dim()
                                                } else {
                                                    color_muted()
                                                })
                                                .when(current, |this| this.invisible())
                                                .group_hover("track-row", |style| style.invisible())
                                                .child((index + 1).to_string()),
                                        )
                                        .child(
                                            div()
                                                .id(format!(
                                                    "track-position-play-{}-{}",
                                                    track.id, index
                                                ))
                                                .absolute()
                                                .inset_0()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .on_click(cx.listener({
                                                    let track = track.clone();
                                                    let tracks = tracks.clone();
                                                    move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.toggle_or_play_track_row(
                                                            &track, &tracks, index, wave, cx,
                                                        );
                                                    }
                                                }))
                                                .when(!current, |this| {
                                                    this.invisible()
                                                        .group_hover("track-row", |style| {
                                                            style.visible()
                                                        })
                                                })
                                                .child(
                                                    div()
                                                        .size(px(24.))
                                                        .rounded_full()
                                                        .bg(color_fg())
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            Icon::new(if current && !self.paused {
                                                                IconName::Pause
                                                            } else {
                                                                IconName::Play
                                                            })
                                                            .size_3()
                                                            .text_color(color_black()),
                                                        ),
                                                ),
                                        ),
                                )
                            } else {
                                this.child(
                                    div()
                                        .relative()
                                        .size(px(40.))
                                        .child(
                                            cover(track.cover_url("100x100"), 40.0, false)
                                                .rounded(px(4.)),
                                        )
                                        .child(
                                            div()
                                                .id(format!(
                                                    "track-cover-play-{}-{}",
                                                    track.id, index
                                                ))
                                                .absolute()
                                                .inset_0()
                                                .rounded(px(4.))
                                                .bg(color_black().opacity(0.48))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .on_click(cx.listener({
                                                    let track = track.clone();
                                                    let tracks = tracks.clone();
                                                    move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.toggle_or_play_track_row(
                                                            &track, &tracks, index, wave, cx,
                                                        );
                                                    }
                                                }))
                                                .when(!current, |this| {
                                                    this.invisible()
                                                        .group_hover("track-row", |style| {
                                                            style.visible()
                                                        })
                                                })
                                                .child(
                                                    div()
                                                        .size(px(24.))
                                                        .rounded_full()
                                                        .bg(color_fg())
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            Icon::new(if current && !self.paused {
                                                                IconName::Pause
                                                            } else {
                                                                IconName::Play
                                                            })
                                                            .size_3()
                                                            .text_color(color_black()),
                                                        ),
                                                ),
                                        ),
                                )
                            }
                        })
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .h_flex()
                                        .w_full()
                                        .min_w_0()
                                        .gap_2()
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_size(px(14.))
                                                .line_height(px(20.))
                                                .font_medium()
                                                .text_color(if unavailable {
                                                    color_dim()
                                                } else {
                                                    color_fg()
                                                })
                                                .child(if compact_row {
                                                    format!(
                                                        "{} — {}",
                                                        track.title,
                                                        track.artist_line()
                                                    )
                                                } else {
                                                    track.title.clone()
                                                }),
                                        )
                                        .when(track.explicit, |this| {
                                            this.child(
                                                div()
                                                    .text_xs()
                                                    .px_1()
                                                    .rounded(px(3.))
                                                    .bg(color_panel2())
                                                    .text_color(color_muted())
                                                    .child("E"),
                                            )
                                        })
                                        .when_some(
                                            track_content_label(&track.content_type),
                                            |this, label| {
                                                this.child(
                                                    div()
                                                        .text_xs()
                                                        .px_1()
                                                        .rounded(px(3.))
                                                        .bg(color_fg().opacity(0.08))
                                                        .text_color(color_muted())
                                                        .child(label),
                                                )
                                            },
                                        )
                                        .when(track.stream_finished, |this| {
                                            this.child(
                                                Icon::new(IconName::CircleCheck)
                                                    .small()
                                                    .text_color(color_fg()),
                                            )
                                        }),
                                )
                                .when(!compact_row, |this| {
                                    this.child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(14.))
                                            .line_height(px(20.))
                                            .font_medium()
                                            .text_color(color_muted())
                                            .child(if unavailable {
                                                format!("{} · недоступен", track.artist_line())
                                            } else {
                                                track.artist_line()
                                            }),
                                    )
                                })
                                .when_some(progress_position, |this, position| {
                                    let fraction =
                                        (position / duration.max(1.0)).clamp(0.015, 1.0) as f32;
                                    this.child(
                                        div().pt_1().child(
                                            div()
                                                .h(px(3.))
                                                .w_full()
                                                .max_w(px(220.))
                                                .rounded_full()
                                                .bg(color_panel2())
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(fraction))
                                                        .rounded_full()
                                                        .bg(color_yellow().opacity(0.86)),
                                                ),
                                        ),
                                    )
                                }),
                        )
                        .on_click(cx.listener({
                            let track = track.clone();
                            let tracks = tracks.clone();
                            move |this, event: &ClickEvent, _, cx| {
                                let modifiers = event.modifiers();
                                if (queue_reorder || editable_row)
                                    && (modifiers.control || modifiers.platform)
                                {
                                    if editable_row {
                                        if !this.detail_selected.insert(index) {
                                            this.detail_selected.remove(&index);
                                        }
                                        this.detail_selection_anchor = Some(index);
                                    } else {
                                        if !this.queue_selected.insert(index) {
                                            this.queue_selected.remove(&index);
                                        }
                                        this.queue_selection_anchor = Some(index);
                                    }
                                    cx.notify();
                                    return;
                                }
                                if (queue_reorder || editable_row) && modifiers.shift {
                                    let (anchor, selected) = if editable_row {
                                        (
                                            this.detail_selection_anchor.unwrap_or(index),
                                            &mut this.detail_selected,
                                        )
                                    } else {
                                        (
                                            this.queue_selection_anchor.unwrap_or(index),
                                            &mut this.queue_selected,
                                        )
                                    };
                                    let (start, end) = if anchor <= index {
                                        (anchor, index)
                                    } else {
                                        (index, anchor)
                                    };
                                    selected.extend(start..=end);
                                    cx.notify();
                                    return;
                                }
                                if unavailable {
                                    this.show_notice("Трек недоступен в Яндекс Музыке".into());
                                    cx.notify();
                                    return;
                                }
                                if event.click_count() >= 2 {
                                    let queue = match &tracks {
                                        TrackRowQueue::Snapshot(tracks) => tracks.as_ref().clone(),
                                        TrackRowQueue::LikedLibrary => this
                                            .library
                                            .as_ref()
                                            .map(|library| library.liked_tracks.clone())
                                            .unwrap_or_default(),
                                    };
                                    this.play_tracks_with_mode(queue, index, wave, cx);
                                } else {
                                    this.open_track_modal(
                                        track.clone(),
                                        tracks.clone(),
                                        index,
                                        wave,
                                        cx,
                                    );
                                }
                            }
                        })),
                )
                .when(show_album, |this| {
                    this.child(
                        div()
                            .id(format!("track-album-{}-{}", track.id, index))
                            .w(px(220.))
                            .truncate()
                            .text_sm()
                            .text_color(color_dim())
                            .cursor_pointer()
                            .hover(|this| this.text_color(color_fg()))
                            .child(track.album_title.clone())
                            .on_click(cx.listener({
                                let album_id = track.album_id.clone();
                                move |this, _, window, cx| {
                                    this.open_album(album_id.clone(), Some(window), cx)
                                }
                            })),
                    )
                })
                .when(queue_reorder, |this| {
                    this.child(
                        div()
                            .id(format!("queue-drag-{}-{}", track.id, index))
                            .w_6()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(color_dim())
                            .child("⋮⋮")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.queue_dragging = Some(index);
                                    cx.notify();
                                }),
                            ),
                    )
                    .when(!narrow_row, |this| {
                        this.child(
                            Button::new(format!("queue-move-up-{}-{}", track.id, index))
                                .ghost()
                                .xsmall()
                                .icon(IconName::ChevronUp)
                                .accessibility_label(
                                    self.tr("Переместить в очереди выше", "Move up in queue"),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if index > 0 {
                                        this.move_queue_track(index, index - 1, cx);
                                    }
                                })),
                        )
                        .child(
                            Button::new(format!("queue-move-down-{}-{}", track.id, index))
                                .ghost()
                                .xsmall()
                                .icon(IconName::ChevronDown)
                                .accessibility_label(
                                    self.tr("Переместить в очереди ниже", "Move down in queue"),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.move_queue_track(index, index + 1, cx);
                                })),
                        )
                    })
                })
                .when_some(editable_playlist.clone(), |this, playlist| {
                    this.when(detail_filter_empty, |this| {
                        this.child(
                            div()
                                .id(format!("playlist-drag-{}-{}", track.id, index))
                                .w_6()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(color_dim())
                                .child("⋮⋮")
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener({
                                        let playlist = playlist.clone();
                                        move |this, _, _, cx| {
                                            if let Some(DetailData::Playlist { tracks, .. }) =
                                                &this.detail
                                            {
                                                this.detail_drag_original = Some(tracks.clone());
                                                this.detail_drag_playlist = Some(playlist.clone());
                                                this.detail_drag_from = Some(index);
                                                this.detail_dragging = Some(index);
                                                cx.notify();
                                            }
                                        }
                                    }),
                                ),
                        )
                    })
                    .child(
                        Button::new(format!("move-playlist-track-up-{}-{}", track.id, index))
                            .ghost()
                            .xsmall()
                            .icon(IconName::ChevronUp)
                            .accessibility_label(self.tr("Переместить выше", "Move up"))
                            .on_click(cx.listener({
                                let playlist = playlist.clone();
                                move |this, _, _, cx| {
                                    if index > 0 {
                                        this.move_playlist_track(
                                            playlist.clone(),
                                            index,
                                            index - 1,
                                            cx,
                                        );
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new(format!("move-playlist-track-down-{}-{}", track.id, index))
                            .ghost()
                            .xsmall()
                            .icon(IconName::ChevronDown)
                            .accessibility_label(self.tr("Переместить ниже", "Move down"))
                            .on_click(cx.listener({
                                let playlist = playlist.clone();
                                move |this, _, _, cx| {
                                    this.move_playlist_track(
                                        playlist.clone(),
                                        index,
                                        index + 1,
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new(format!("remove-playlist-track-{}-{}", track.id, index))
                            .ghost()
                            .icon(IconName::Close)
                            .accessibility_label(
                                self.tr("Убрать из плейлиста", "Remove from playlist"),
                            )
                            .on_click(cx.listener({
                                let track = track.clone();
                                move |this, _, _, cx| {
                                    this.remove_playlist_track(
                                        playlist.clone(),
                                        index,
                                        track.clone(),
                                        cx,
                                    )
                                }
                            })),
                    )
                })
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .id(format!("track-like-{}-{}", track.id, index))
                                .size(px(40.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .when(!liked, |this| {
                                    this.invisible()
                                        .group_hover("track-row", |style| style.visible())
                                })
                                .child(
                                    Icon::new(IconName::Heart)
                                        .size_5()
                                        .text_color(color_muted()),
                                )
                                .on_click(cx.listener({
                                    let track = track.clone();
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_track_like(track.clone(), cx)
                                    }
                                })),
                        )
                        .child(
                            div()
                                .relative()
                                .size(px(40.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .line_height(px(20.))
                                        .font_medium()
                                        .text_color(color_muted())
                                        .group_hover("track-row", |style| style.invisible())
                                        .child(if track.duration_ms == 0 {
                                            "—".into()
                                        } else {
                                            fmt_duration(track.duration_ms)
                                        }),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .invisible()
                                        .group_hover("track-row", |style| style.visible())
                                        .child(
                                            div()
                                                .id(format!("track-menu-{}-{}", track.id, index))
                                                .size(px(40.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .child(
                                                    Icon::new(IconName::Ellipsis)
                                                        .size_6()
                                                        .text_color(color_muted()),
                                                )
                                                .on_click(cx.listener({
                                                    let track = track.clone();
                                                    let tracks = tracks.clone();
                                                    move |this, event: &ClickEvent, _, cx| {
                                                        cx.stop_propagation();
                                                        let position = event.position();
                                                        this.open_context_menu(
                                                            ContextMenuTarget::Track {
                                                                track: track.clone(),
                                                                tracks: tracks.clone(),
                                                                index,
                                                                wave,
                                                            },
                                                            point(
                                                                position.x - px(255.),
                                                                position.y,
                                                            ),
                                                            cx,
                                                        );
                                                    }
                                                })),
                                        ),
                                ),
                        ),
                ),
        )
    }

    // Виртуализируем только большую ленту «Мне нравится»: строки там однородные,
    // а коллекция может содержать тысячи элементов. Остальные списки обычно короткие,
    // поэтому для них обычный layout предсказуемее и не даёт вложенной прокрутки.
    fn virtual_liked_track_list(
        &mut self,
        library: Arc<LibraryData>,
        total_liked: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let shared_library = library;
        let track_count = shared_library.liked_tracks.len();
        // Cursor — это граница уже запрошенных id, а не количество успешно разобранных
        // треков: недоступные/удалённые элементы не должны оставлять бесконечный footer.
        let metadata_cursor = shared_library.liked_tracks_cursor.min(total_liked);
        let can_load_more = metadata_cursor < total_liked;
        let column_count = if viewport_supports_two_track_columns(self.viewport_width) {
            2
        } else {
            1
        };
        let virtual_row_count = track_count.div_ceil(column_count);
        let item_count = virtual_row_count + usize::from(can_load_more);
        let show_album = false;
        let list = uniform_list(
            "liked-tracks-virtual",
            item_count,
            cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                let retry_ready = this
                    .liked_tracks_retry_after
                    .is_none_or(|retry_after| Instant::now() >= retry_after);
                if can_load_more
                    && retry_ready
                    && range.end + 4 >= virtual_row_count
                    && !this.liked_tracks_loading
                {
                    cx.on_next_frame(window, |this, _, cx| {
                        if this.page == Page::Library && this.library_tab == LibraryTab::Tracks {
                            this.load_more_liked_tracks(cx);
                        }
                    });
                }
                range
                    .map(|row_index| {
                        if row_index < virtual_row_count {
                            let first_index = row_index * column_count;
                            let mut row = div()
                                .h(px(if this.compact_tracklist { 52.0 } else { 56.0 }))
                                .h_flex()
                                .w_full()
                                .gap_4()
                                .px_1()
                                .py_1()
                                .overflow_hidden();
                            for column in 0..column_count {
                                let index = first_index + column;
                                if index < track_count {
                                    let track = shared_library.liked_tracks[index].clone();
                                    row =
                                        row.child(div().flex_1().min_w_0().child(this.track_row(
                                            track,
                                            index,
                                            TrackRowQueue::LikedLibrary,
                                            false,
                                            None,
                                            false,
                                            show_album,
                                            this.focused_track_index == Some(index),
                                            "library",
                                            cx,
                                        )));
                                } else {
                                    row = row.child(div().flex_1().min_w_0());
                                }
                            }
                            row
                        } else {
                            div()
                                .h(px(76.))
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(div().text_sm().text_color(color_muted()).child(
                                    if this.liked_tracks_loading {
                                        format!(
                                            "Загружаю ещё {}…",
                                            fmt_track_count(
                                                (total_liked - metadata_cursor)
                                                    .min(LIKED_TRACKS_PAGE_SIZE)
                                            )
                                        )
                                    } else if this.liked_tracks_retry_after.is_some() {
                                        "Ошибка загрузки — повторю через несколько секунд".into()
                                    } else {
                                        "Прокрутите ниже — загрузятся ещё треки".into()
                                    },
                                ))
                        }
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.liked_tracks_scroll)
        .size_full();

        div().v_flex().flex_1().min_h_0().w_full().child(list)
    }

    fn track_list(&self, tracks: &[Track], cx: &mut Context<Self>) -> Div {
        self.track_list_with_wave(tracks, false, cx)
    }

    fn track_list_with_wave(&self, tracks: &[Track], wave: bool, cx: &mut Context<Self>) -> Div {
        self.track_list_with_wave_salt(tracks, wave, "rows", cx)
    }

    fn track_list_with_wave_salt(
        &self,
        tracks: &[Track],
        wave: bool,
        row_salt: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let shared_tracks = Arc::new(tracks.to_vec());
        let rows: Vec<AnyElement> = tracks
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, track)| {
                self.track_row(
                    track,
                    i,
                    TrackRowQueue::Snapshot(shared_tracks.clone()),
                    wave,
                    None,
                    false,
                    false,
                    self.focused_track_index == Some(i),
                    row_salt,
                    cx,
                )
                .into_any_element()
            })
            .collect();
        canonical_track_rows(rows, self.viewport_width >= 1120.0)
    }

    fn queue_track_row(
        &self,
        track: Track,
        index: usize,
        shared_tracks: &Arc<Vec<Track>>,
        wave: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.track_row(
            track,
            index,
            TrackRowQueue::Snapshot(shared_tracks.clone()),
            wave,
            None,
            true,
            self.viewport_width >= 1120.0,
            self.focused_track_index == Some(index),
            "queue",
            cx,
        )
        .into_any_element()
    }

    fn detail_track_list(&self, tracks: &[Track], cx: &mut Context<Self>) -> Div {
        let shared_tracks = Arc::new(tracks.to_vec());
        let rows: Vec<AnyElement> = tracks
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, track)| {
                self.track_row(
                    track,
                    i,
                    TrackRowQueue::Snapshot(shared_tracks.clone()),
                    false,
                    None,
                    false,
                    false,
                    self.focused_track_index == Some(i),
                    "detail",
                    cx,
                )
                .into_any_element()
            })
            .collect();
        canonical_track_rows(rows, false)
    }

    fn editable_track_list(
        &self,
        tracks: &[Track],
        playlist: Playlist,
        cx: &mut Context<Self>,
    ) -> Div {
        let shared_tracks = Arc::new(tracks.to_vec());
        let rows: Vec<AnyElement> = tracks
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, track)| {
                self.track_row(
                    track,
                    i,
                    TrackRowQueue::Snapshot(shared_tracks.clone()),
                    false,
                    Some(playlist.clone()),
                    false,
                    self.viewport_width >= 1120.0,
                    self.focused_track_index == Some(i),
                    "editable",
                    cx,
                )
                .into_any_element()
            })
            .collect();
        canonical_track_rows(rows, false)
    }

    fn play_all_button(
        &self,
        id: &'static str,
        tracks: Vec<Track>,
        cx: &mut Context<Self>,
    ) -> Button {
        let disabled = tracks.is_empty();
        Button::new(id)
            .primary()
            .h(px(40.))
            .rounded_full()
            .icon(IconName::Play)
            .label(self.tr("Слушать", "Play"))
            .disabled(disabled)
            .on_click(cx.listener(move |this, _, _, cx| {
                let playable: Vec<Track> = tracks
                    .iter()
                    .filter(|track| track.available && track.duration_ms > 0)
                    .cloned()
                    .collect();
                if playable.is_empty() {
                    this.show_error(
                        this.tr(
                            "В этом списке нет доступных треков",
                            "No available tracks in this list",
                        )
                        .into(),
                    );
                } else {
                    this.play_tracks(playable, 0, cx);
                }
            }))
    }

    fn collapsed_sidebar(&self) -> bool {
        self.sidebar_collapsed || self.viewport_width < 768.0
    }

    fn sidebar_width_for_viewport(&self, viewport_width: f32) -> f32 {
        if self.collapsed_sidebar() {
            72.0
        } else {
            let _ = viewport_width;
            204.0
        }
    }

    fn content_width_estimate(&self) -> f32 {
        let sidebar_width = self.sidebar_width_for_viewport(self.viewport_width);
        (self.viewport_width - sidebar_width - 96.0).max(220.0)
    }

    fn sidebar_playlist_item(&self, playlist: Playlist, cx: &mut Context<Self>) -> ListItem {
        let context_playlist = playlist.clone();
        let compact = self.compact_sidebar;
        let item = ListItem::new(format!(
            "sidebar-playlist-{}-{}",
            playlist.uid, playlist.kind
        ))
        .pl(px(10.))
        .pr(px(12.))
        .rounded_lg();
        let item = item.py_2();
        item.accessibility_label(format!("Плейлист {}", playlist.title))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .when(!compact, |this| {
                        this.child(cover(playlist.cover_url("100x100"), 40.0, false))
                    })
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_medium()
                                    .text_color(color_fg())
                                    .child(playlist.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(color_muted())
                                    .child(self.tr("Плейлист", "Playlist")),
                            ),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.open_context_menu(
                        ContextMenuTarget::Playlist(context_playlist.clone()),
                        event.position,
                        cx,
                    );
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_playlist(playlist.clone(), Some(window), cx)
            }))
    }

    fn sidebar_album_pin_item(&self, album: Album, cx: &mut Context<Self>) -> ListItem {
        let context_album = album.id.clone();
        let open_album_id = album.id.clone();
        ListItem::new(format!("sidebar-album-pin-{}", album.id))
            .pl(px(10.))
            .pr(px(12.))
            .py_2()
            .rounded_lg()
            .accessibility_label(format!("Альбом {}", album.title))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(cover(
                        crate::api::cover_url(&album.cover_uri, "100x100"),
                        40.0,
                        false,
                    ))
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_medium()
                                    .text_color(color_fg())
                                    .child(album.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(color_muted())
                                    .child(self.tr("Альбом", "Album")),
                            ),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.open_context_menu(
                        ContextMenuTarget::Album(context_album.clone()),
                        event.position,
                        cx,
                    );
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_album(open_album_id.clone(), Some(window), cx)
            }))
    }

    fn sidebar_artist_pin_item(&self, artist: Artist, cx: &mut Context<Self>) -> ListItem {
        let context_artist = artist.clone();
        let open_artist = artist.clone();
        ListItem::new(format!("sidebar-artist-pin-{}", artist.id))
            .pl(px(10.))
            .pr(px(12.))
            .py_2()
            .rounded_lg()
            .accessibility_label(format!("Артист {}", artist.name))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(cover(
                        crate::api::cover_url(&artist.cover_uri, "100x100"),
                        40.0,
                        true,
                    ))
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_medium()
                                    .text_color(color_fg())
                                    .child(artist.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(color_muted())
                                    .child(self.tr("Артист", "Artist")),
                            ),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.open_context_menu(
                        ContextMenuTarget::Artist(context_artist.clone()),
                        event.position,
                        cx,
                    );
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_artist(open_artist.clone(), Some(window), cx)
            }))
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let playlist_rows: Vec<AnyElement> = self
            .library
            .as_ref()
            .map(|library| {
                let mut playlists = library.playlists.clone();
                playlists.sort_by_key(|playlist| {
                    self.pinned_playlists
                        .iter()
                        .position(|key| key == &Self::playlist_key(playlist))
                        .unwrap_or(usize::MAX)
                });
                playlists
                    .into_iter()
                    .filter(|playlist| {
                        self.pinned_playlists
                            .iter()
                            .any(|key| key == &Self::playlist_key(playlist))
                    })
                    .map(|playlist| self.sidebar_playlist_item(playlist, cx).into_any_element())
                    .collect()
            })
            .unwrap_or_default();
        let album_pin_rows: Vec<AnyElement> = self
            .library
            .as_ref()
            .map(|library| {
                let mut albums = library.albums.clone();
                albums.sort_by_key(|album| {
                    self.pinned_albums
                        .iter()
                        .position(|id| id == &album.id)
                        .unwrap_or(usize::MAX)
                });
                albums
                    .into_iter()
                    .filter(|album| self.pinned_albums.contains(&album.id))
                    .map(|album| self.sidebar_album_pin_item(album, cx).into_any_element())
                    .collect()
            })
            .unwrap_or_default();
        let artist_pin_rows: Vec<AnyElement> = self
            .library
            .as_ref()
            .map(|library| {
                let mut artists = library.artists.clone();
                artists.sort_by_key(|artist| {
                    self.pinned_artists
                        .iter()
                        .position(|id| id == &artist.id)
                        .unwrap_or(usize::MAX)
                });
                artists
                    .into_iter()
                    .filter(|artist| self.pinned_artists.contains(&artist.id))
                    .map(|artist| self.sidebar_artist_pin_item(artist, cx).into_any_element())
                    .collect()
            })
            .unwrap_or_default();
        let pin_rows: Vec<AnyElement> = playlist_rows
            .into_iter()
            .chain(album_pin_rows)
            .chain(artist_pin_rows)
            .collect();

        let collapsed = self.collapsed_sidebar();
        let sidebar_width = self.sidebar_width_for_viewport(self.viewport_width);
        let show_playlists = !collapsed && !pin_rows.is_empty() && self.viewport_height >= 640.0;
        let sidebar = div().v_flex().w(px(sidebar_width)).h_full().flex_shrink_0();
        let dense_sidebar = self.viewport_height < 620.0;
        let liked_cover_url = self
            .library
            .as_ref()
            .and_then(|library| library.liked_tracks.first())
            .map(|track| track.cover_url("100x100"))
            .unwrap_or_default();
        let liked_pin = div()
            .id("sidebar-liked-pin")
            .h_flex()
            .items_center()
            .when(collapsed, |this| this.justify_center())
            .gap_2()
            .when(collapsed, |this| this.p_1())
            .when(!collapsed, |this| this.pl(px(10.)).pr(px(12.)).py_2())
            .rounded_lg()
            .cursor_pointer()
            .hover(|this| this.bg(color_fg().opacity(0.055)))
            .child(cover(liked_cover_url, 40.0, false))
            .when(!collapsed, |this| {
                this.child(
                    div()
                        .v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_medium()
                                .text_color(color_fg())
                                .child(self.tr("Мне нравится", "My Favorites")),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(color_muted())
                                .child(self.tr("Плейлист", "Playlist")),
                        ),
                )
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.library_tab = LibraryTab::Tracks;
                this.open_main_page(Page::Library, cx);
            }));
        let sidebar = if collapsed {
            sidebar.p_3().gap_4()
        } else if dense_sidebar {
            sidebar.p_3().gap_3()
        } else {
            sidebar.px_3().pb_3().pt_3().gap_5()
        };
        sidebar
            .bg(
                if self.page == Page::Wave && self.queue_is_wave && self.current_track.is_some() {
                    color_black().opacity(if light_theme() { 0.52 } else { 0.32 })
                } else {
                    color_black()
                },
            )
            .id("sidebar-root")
            .relative()
            .on_hover(cx.listener(|this, hovered, _, cx| {
                if this.sidebar_hovered != *hovered {
                    this.sidebar_hovered = *hovered;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .h_flex()
                    .w_full()
                    .items_center()
                    .when(collapsed, |this| this.justify_center())
                    .when(!collapsed, |this| this.ml(-px(4.)))
                    .child(if collapsed {
                        svg()
                            .data(include_bytes!("../assets/brand/logo-mark.svg"))
                            .size(px(48.))
                            .text_color(color_brand())
                            .into_any_element()
                    } else if self.interface_language == InterfaceLanguage::English {
                        svg()
                            .data(include_bytes!("../assets/brand/logo-left-en.svg"))
                            .w(px(138.))
                            .h(px(48.))
                            .text_color(color_brand())
                            .into_any_element()
                    } else {
                        svg()
                            .data(include_bytes!("../assets/brand/logo-left-ru.svg"))
                            .w(px(171.))
                            .h(px(48.))
                            .text_color(color_brand())
                            .into_any_element()
                    })
                    .when(!collapsed, |this| this.child(div().flex_1()))
                    .when(!collapsed, |this| {
                        this.child(
                            div()
                                .id("sidebar-collapse-toggle")
                                .w(px(16.))
                                .h(px(28.))
                                .mr(-px(8.))
                                .rounded(px(8.))
                                .bg(color_fg().opacity(0.08))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .opacity(if self.sidebar_hovered { 1.0 } else { 0.0 })
                                .child(
                                    Icon::new(if collapsed {
                                        IconName::ChevronRight
                                    } else {
                                        IconName::ChevronLeft
                                    })
                                    .with_size(px(14.))
                                    .text_color(color_fg().opacity(0.72)),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sidebar_collapsed = !this.sidebar_collapsed;
                                    this.persist_settings();
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when(collapsed, |this| {
                this.child(
                    div()
                        .id("sidebar-expand-toggle")
                        .absolute()
                        .right(px(2.))
                        .top(px(22.))
                        .w(px(16.))
                        .h(px(28.))
                        .rounded(px(8.))
                        .bg(color_fg().opacity(0.08))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .opacity(if self.sidebar_hovered { 1.0 } else { 0.0 })
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .with_size(px(14.))
                                .text_color(color_fg().opacity(0.72)),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sidebar_collapsed = false;
                            this.persist_settings();
                            cx.notify();
                        })),
                )
            })
            .child({
                let nav_rows: Vec<AnyElement> = normalized_sidebar_order(&self.sidebar_order)
                    .into_iter()
                    .filter_map(|key| {
                        let (id, label, icon, page) = match key.as_str() {
                            "search" => (
                                "nav-search",
                                self.tr("Поиск", "Search"),
                                IconName::Search,
                                Page::Search,
                            ),
                            "wave" => (
                                "nav-wave",
                                self.tr("Моя волна", "My Vibe"),
                                IconName::AudioWaveform,
                                Page::Wave,
                            ),
                            "home" => (
                                "nav-home",
                                self.tr("Для вас и Тренды", "For you and Trends"),
                                IconName::Sparkles,
                                Page::Home,
                            ),
                            "nonmusic" => (
                                "nav-nonmusic",
                                self.tr("Книги и подкасты", "Books & Podcasts"),
                                IconName::MicVocal,
                                Page::NonMusic,
                            ),
                            "library" => (
                                "nav-library",
                                self.tr("Коллекция", "My Collection"),
                                IconName::Library,
                                Page::Library,
                            ),
                            _ => return None,
                        };
                        Some(self.nav_item(id, label, icon, page, cx).into_any_element())
                    })
                    .collect();
                div().v_flex().gap_1().children(nav_rows)
            })
            .child(liked_pin)
            .when(show_playlists, |this| {
                this.child(
                    div()
                        .v_flex()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .ml(-px(6.))
                        .mr(-px(6.))
                        .overflow_hidden()
                        .child(
                            div()
                                .id("sidebar-pins-scroll")
                                .v_flex()
                                .flex_1()
                                .min_h_0()
                                .pt_4()
                                .pb_8()
                                .overflow_y_scroll()
                                .children(pin_rows),
                        )
                        .child(div().absolute().top_0().left_0().right_0().h(px(16.)).bg(
                            linear_gradient(
                                180.,
                                linear_color_stop(color_black(), 0.),
                                linear_color_stop(color_black().opacity(0.0), 1.),
                            ),
                        ))
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(32.))
                                .bg(linear_gradient(
                                    180.,
                                    linear_color_stop(color_black().opacity(0.0), 0.),
                                    linear_color_stop(color_black(), 1.),
                                )),
                        ),
                )
            })
            .when(!show_playlists, |this| this.child(div().flex_1().min_h_0()))
            .when_some(self.account.clone(), |this, account| {
                let subscription_summary =
                    localized_account_subscription_summary(&account, self.interface_language);
                this.child(
                    div()
                        .id("sidebar-account")
                        .h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .when(collapsed, |this| this.justify_center())
                        .h(px(80.))
                        .gap_4()
                        .pl(px(7.))
                        .pr_3()
                        .cursor_pointer()
                        .hover(|this| this.bg(color_fg().opacity(0.055)))
                        .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                            this.open_context_menu(
                                ContextMenuTarget::Account,
                                event.position(),
                                cx,
                            );
                        }))
                        .child(
                            div()
                                .size(px(34.))
                                .rounded_full()
                                .bg(if account.plus {
                                    color_yellow()
                                } else {
                                    color_fg().opacity(0.08)
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(if account.plus {
                                    Icon::new(IconName::BadgeCheck)
                                        .with_size(px(18.))
                                        .text_color(ON_YELLOW)
                                } else {
                                    Icon::new(IconName::UserRound)
                                        .with_size(px(17.))
                                        .text_color(color_fg().opacity(0.86))
                                }),
                        )
                        .when(!collapsed, |this| {
                            this.child(
                                div()
                                    .v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(14.))
                                            .line_height(px(20.))
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(account.display_name),
                                    )
                                    .when(account.plus, |this| {
                                        this.child(
                                            div()
                                                .self_start()
                                                .px_2()
                                                .py_1()
                                                .rounded_full()
                                                .bg(color_yellow())
                                                .text_xs()
                                                .font_bold()
                                                .text_color(ON_YELLOW)
                                                .child(subscription_summary),
                                        )
                                    }),
                            )
                        }),
                )
            })
    }

    fn navigation_controls(&self, cx: &mut Context<Self>) -> Div {
        div()
            .h_flex()
            .gap_1()
            .child(
                Button::new("navigation-back")
                    .ghost()
                    .icon(IconName::ChevronLeft)
                    .accessibility_label(self.tr("Назад", "Back"))
                    .disabled(self.nav_history.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
            )
            .child(
                Button::new("navigation-forward")
                    .ghost()
                    .icon(IconName::ChevronRight)
                    .accessibility_label(self.tr("Вперёд", "Forward"))
                    .disabled(self.nav_forward.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx))),
            )
    }

    fn unstable_music_screen(&self) -> Div {
        div()
            .w_full()
            .h(px((self.viewport_height * 0.5).max(280.0)))
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                div()
                    .v_flex()
                    .items_center()
                    .child(
                        img(ImageSource::Image(Arc::new(Image {
                            format: ImageFormat::Webp,
                            bytes: include_bytes!("../assets/error/unstable-music.webp").to_vec(),
                            id: 87277,
                        })))
                        .size(px(164.)),
                    )
                    .child(
                        div()
                            .v_flex()
                            .items_center()
                            .gap_4()
                            .mt_5()
                            .child(
                                div()
                                    .text_size(px(26.))
                                    .line_height(px(28.))
                                    .font_bold()
                                    .text_center()
                                    .text_color(color_fg().opacity(0.9))
                                    .child(self.tr(
                                        "Музыка работает нестабильно",
                                        "Music is unstable",
                                    )),
                            )
                            .child(
                                div()
                                    .max_w(px(400.))
                                    .text_size(px(16.))
                                    .line_height(px(20.))
                                    .font_medium()
                                    .text_center()
                                    .text_color(color_muted())
                                    .child(self.tr(
                                        "Пока часть функций ограничена, но совсем скоро мы зазвучим в полную силу!",
                                        "Some features are limited for now, but very soon we will sound at full power!",
                                    )),
                            ),
                    ),
            )
    }

    fn render_home(&mut self, cx: &mut Context<Self>) -> Div {
        let dense_height = self.viewport_height < 620.0;
        let content_width = self.content_width_estimate();
        let continue_card_width = if content_width < 620.0 {
            content_width
        } else {
            ((content_width - 20.0) / 2.0).min(360.0)
        };
        let home_padding = if dense_height { 16.0 } else { 32.0 };
        let hero_height = (self.viewport_height * 0.56).max(500.0);
        let hero_width =
            (self.viewport_width - self.sidebar_width_for_viewport(self.viewport_width) - 24.0)
                .max(260.0);
        let hero_palette = Some(self.cover_palette.unwrap_or(gpui_kit::Hsla {
            h: 0.13,
            s: 0.95,
            l: 0.55,
            a: 1.0,
        }));
        let hero_wave_active = self.queue_is_wave && !self.paused;
        let for_you_cover = self
            .home
            .as_ref()
            .and_then(|home| home.personal_playlists.first())
            .map(|playlist| playlist.cover_url("100x100"))
            .or_else(|| {
                self.current_track
                    .as_ref()
                    .or_else(|| self.wave_tracks.first())
                    .map(|track| track.cover_url("100x100"))
            })
            .unwrap_or_default();
        let trend_cover = self
            .home
            .as_ref()
            .and_then(|home| home.chart.first())
            .map(|track| track.cover_url("100x100"))
            .unwrap_or_default();
        let for_you_subtitle = self
            .home
            .as_ref()
            .and_then(|home| home.personal_playlists.first())
            .map(|playlist| playlist.title.clone())
            .unwrap_or_default();
        let trend_subtitle = self
            .home
            .as_ref()
            .and_then(|home| home.chart.first())
            .map(|track| track.artist_line())
            .unwrap_or_default();
        let mut content = div()
            .v_flex()
            .w_full()
            .when(dense_height, |this| this.gap(px(16.)).p_4())
            .when(!dense_height, |this| this.gap(px(24.)).p_8())
            .child(
                div()
                    .relative()
                    .w(px(hero_width))
                    .h(px(hero_height))
                    .ml(-px(home_padding))
                    .mr(-px(home_padding))
                    .mt(-px(home_padding))
                    .mb(-px(if dense_height { 16.0 } else { 24.0 }))
                    .overflow_hidden()
                    .child(wave_particles(
                        true,
                        self.effective_animation_quality(),
                        hero_width,
                        hero_height,
                        self.animation_style,
                        hero_palette,
                        self.wave_visual_bands(),
                        self.wave_visual_pulse,
                        self.background_intensity,
                        false,
                        self.wave_seed.as_deref(),
                    ))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .id("home-wave-toggle")
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .cursor_pointer()
                                    .child(
                                        Icon::new(if hero_wave_active {
                                            IconName::Pause
                                        } else {
                                            IconName::Play
                                        })
                                        .with_size(px(if self.viewport_width >= 1920.0 {
                                            40.0
                                        } else {
                                            24.0
                                        }))
                                        .text_color(ON_VIVID),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(if self.viewport_width >= 1920.0 {
                                                34.0
                                            } else {
                                                32.0
                                            }))
                                            .line_height(px(48.))
                                            .font_black()
                                            .text_color(ON_VIVID)
                                            .child(self.tr("Моя волна", "My Vibe")),
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| this.start_wave(cx))),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(hero_height / 2.0 + 44.0))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .id("home-wave-settings")
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .px_4()
                                    .py_2()
                                    .rounded_full()
                                    .bg(color_fg().opacity(0.13))
                                    .cursor_pointer()
                                    .hover(|this| this.bg(color_fg().opacity(0.2)))
                                    .child(
                                        Icon::new(IconName::Settings)
                                            .small()
                                            .text_color(ON_VIVID.opacity(0.86)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .line_height(px(20.))
                                            .font_medium()
                                            .text_color(ON_VIVID)
                                            .child(self.tr("Настроить", "Customize")),
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.wave_settings_open = true;
                                        if this.wave_settings.is_none() {
                                            this.load_wave_settings(cx);
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            );

        let for_you_active = !self.home_trends_tab;
        let home_tab = |id: &'static str,
                        active: bool,
                        cover_url: String,
                        title: &'static str,
                        subtitle: String| {
            div()
                .id(id)
                .h_flex()
                .h(px(58.))
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .py(px(10.))
                .pl(px(if cover_url.is_empty() { 24.0 } else { 10.0 }))
                .pr(px(24.))
                .rounded_full()
                .bg(color_fg().opacity(if active { 0.08 } else { 0.0 }))
                .cursor_pointer()
                .hover(|this| this.bg(color_fg().opacity(0.08)))
                .when(!cover_url.is_empty(), |this| {
                    this.child(cover(cover_url.clone(), 36.0, true))
                })
                .child(
                    div()
                        .v_flex()
                        .max_w(px(180.))
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(20.))
                                .line_height(px(22.))
                                .font_bold()
                                .text_color(color_fg())
                                .child(title),
                        )
                        .when(!subtitle.is_empty(), |this| {
                            this.child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_medium()
                                    .text_color(color_muted())
                                    .child(subtitle),
                            )
                        }),
                )
        };
        content = content.child(
            div()
                .id("home-landing-tabs")
                .h_flex()
                .w_full()
                .gap_2()
                .overflow_x_scroll()
                .mb(-px(8.))
                .child(
                    home_tab(
                        "home-for-you-tab",
                        for_you_active,
                        for_you_cover,
                        self.tr("Для вас", "For you"),
                        for_you_subtitle,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_trends_tab = false;
                        cx.notify();
                    })),
                )
                .child(
                    home_tab(
                        "home-trends-tab",
                        self.home_trends_tab,
                        trend_cover,
                        self.tr("Тренды", "Trends"),
                        trend_subtitle,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_trends_tab = true;
                        cx.notify();
                    })),
                ),
        );

        let continue_entries: Vec<HistoryEntry> = self
            .history
            .iter()
            .filter(|entry| {
                !entry.completed
                    && entry.position >= 8.0
                    && entry.position + 10.0 < entry.track.duration_ms as f64 / 1000.0
            })
            .take(3)
            .cloned()
            .collect();
        if !continue_entries.is_empty() {
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(
                        self.tr("Продолжить прослушивание", "Continue listening"),
                    ))
                    .child(
                        div().h_flex().gap_3().flex_wrap().children(
                            continue_entries
                                .into_iter()
                                .enumerate()
                                .map(|(index, entry)| {
                                    div()
                                        .id(format!("home-continue-{index}"))
                                        .h_flex()
                                        .w(px(continue_card_width))
                                        .items_center()
                                        .gap_3()
                                        .p_3()
                                        .rounded_xl()
                                        .bg(color_fg().opacity(0.07))
                                        .cursor_pointer()
                                        .child(cover(entry.track.cover_url("120x120"), 54.0, false))
                                        .child(
                                            div()
                                                .v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(color_accent_text())
                                                        .child(if entry.track.remember_position {
                                                            self.tr("Книга/подкаст", "Book/podcast")
                                                        } else {
                                                            self.tr("Продолжить", "Continue")
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .font_semibold()
                                                        .text_color(color_fg())
                                                        .child(format!(
                                                            "{} — {}",
                                                            entry.track.artist_line(),
                                                            entry.track.title
                                                        )),
                                                )
                                                .child(muted(format!(
                                                    "с позиции {}",
                                                    fmt_secs(entry.position)
                                                ))),
                                        )
                                        .child(
                                            Icon::new(IconName::Play)
                                                .small()
                                                .text_color(color_accent_text()),
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.pending_resume_position = Some(entry.position);
                                            this.play_tracks(vec![entry.track.clone()], 0, cx);
                                        }))
                                }),
                        ),
                    ),
            );
        }

        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default();
        let forgotten: Vec<Track> = self
            .library
            .as_ref()
            .map(|library| {
                library
                    .liked_tracks
                    .iter()
                    .filter(|track| {
                        self.history
                            .iter()
                            .find(|entry| entry.track.id == track.id)
                            .is_none_or(|entry| {
                                now_unix.saturating_sub(entry.played_at) > 7 * 24 * 3600
                            })
                    })
                    .take(4)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if !forgotten.is_empty() {
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(
                        self.tr("Давно не слушали", "Haven't played lately"),
                    ))
                    .child(div().h_flex().gap_3().flex_wrap().children(
                        forgotten.into_iter().enumerate().map(|(index, track)| {
                            let playable = vec![track.clone()];
                            div()
                                .id(format!("forgotten-track-{index}"))
                                .h_flex()
                                .w(px(285.))
                                .items_center()
                                .gap_3()
                                .p_3()
                                .rounded_xl()
                                .bg(color_fg().opacity(0.07))
                                .cursor_pointer()
                                .child(cover(track.cover_url("160x160"), 54.0, false))
                                .child(
                                    div()
                                        .v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .truncate()
                                                .font_medium()
                                                .text_color(color_fg())
                                                .child(track.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .text_color(color_muted())
                                                .child(track.artist_line()),
                                        ),
                                )
                                .child(
                                    Icon::new(IconName::Play)
                                        .small()
                                        .text_color(color_accent_text()),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.play_tracks(playable.clone(), 0, cx)
                                }))
                        }),
                    )),
            );
        }

        if self.home_loading {
            return content.child(skeleton_page(
                self.tr(
                    "Загружаю персональные рекомендации…",
                    "Loading personal recommendations…",
                ),
                false,
            ));
        }
        let Some(home) = self.home.clone() else {
            return content.child(self.unstable_music_screen());
        };
        if self.home_trends_tab && !home.chart.is_empty() {
            content = content.child(
                self.track_list(&home.chart.iter().take(10).cloned().collect::<Vec<_>>(), cx),
            );
        }
        if !self.home_trends_tab && !home.personal_playlists.is_empty() {
            let cards: Vec<AnyElement> = home
                .personal_playlists
                .iter()
                .map(|p| {
                    self.card(
                        CardAction::Playlist(p.clone()),
                        p.title.clone(),
                        p.description.clone(),
                        p.cover_url("400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Собираем для вас", "Made for you"),
                cards,
                self.viewport_width >= 768.0,
            ));
        }
        let smart_cards: Vec<AnyElement> = self
            .smart_home_collections()
            .into_iter()
            .map(|(key, title, subtitle, tracks)| {
                self.smart_collection_card(key, title, subtitle, tracks, cx)
                    .into_any_element()
            })
            .collect();
        if !self.home_trends_tab && !smart_cards.is_empty() {
            content = content.child(canonical_carousel_section(
                self.tr("Умные коллекции", "Smart collections"),
                smart_cards,
                self.viewport_width >= 768.0,
            ));
        }
        if !self.home_trends_tab && !self.loved_releases.is_empty() {
            let cards: Vec<AnyElement> = self
                .loved_releases
                .iter()
                .map(|album| {
                    self.card(
                        CardAction::Album(album.id.clone()),
                        album.title.clone(),
                        format!("{} · {}", album.artists.join(", "), album.year),
                        crate::api::cover_url(&album.cover_uri, "400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Новое у любимых артистов", "New from loved artists"),
                cards,
                self.viewport_width >= 768.0,
            ));
        } else if !self.home_trends_tab && self.loved_releases_loading {
            content = content.child(muted("Проверяю новые релизы любимых артистов…"));
        }
        if self.home_trends_tab && !home.new_albums.is_empty() {
            let cards: Vec<AnyElement> = home
                .new_albums
                .iter()
                .take(14)
                .map(|a| {
                    self.card(
                        CardAction::Album(a.id.clone()),
                        a.title.clone(),
                        a.artists.join(", "),
                        crate::api::cover_url(&a.cover_uri, "400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Новые релизы", "New releases"),
                cards,
                self.viewport_width >= 768.0,
            ));
        }
        if self.home_trends_tab && !home.new_playlists.is_empty() {
            let cards: Vec<AnyElement> = home
                .new_playlists
                .iter()
                .take(10)
                .map(|p| {
                    self.card(
                        CardAction::Playlist(p.clone()),
                        p.title.clone(),
                        p.owner.clone(),
                        p.cover_url("400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Популярные плейлисты", "Popular playlists"),
                cards,
                self.viewport_width >= 768.0,
            ));
        }
        content
    }

    fn render_search_filter_tabs(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let filter_button = |filter: SearchFilter, label: &'static str, cx: &mut Context<Self>| {
            let active = self.search_filter == filter;
            let outline = gpui_kit::Hsla {
                h: 0.0,
                s: 0.0,
                l: if light_theme() { 0.9 } else { 0.2 },
                a: 1.0,
            };
            let outline_hover = gpui_kit::Hsla {
                h: 0.0,
                s: 0.0,
                l: if light_theme() { 0.8 } else { 0.302 },
                a: 1.0,
            };
            let selected_outline = if light_theme() {
                gpui_kit::Hsla {
                    h: 0.6056,
                    s: 0.94,
                    l: 0.4,
                    a: 1.0,
                }
            } else {
                gpui_kit::Hsla {
                    h: 1.0 / 6.0,
                    s: 1.0,
                    l: 0.5,
                    a: 1.0,
                }
            };
            div()
                .id(match filter {
                    SearchFilter::All => "search-filter-all",
                    SearchFilter::Tracks => "search-filter-tracks",
                    SearchFilter::Albums => "search-filter-albums",
                    SearchFilter::Artists => "search-filter-artists",
                    SearchFilter::Playlists => "search-filter-playlists",
                    SearchFilter::Books => "search-filter-books",
                })
                .h(px(36.))
                .max_w(px(200.))
                .px_4()
                .rounded_full()
                .border_2()
                .border_color(if active { selected_outline } else { outline })
                .bg(outline)
                .flex()
                .items_center()
                .flex_shrink_0()
                .cursor_pointer()
                .text_size(px(14.))
                .line_height(px(20.))
                .font_bold()
                .text_color(color_fg())
                .hover(move |this| {
                    if active {
                        this
                    } else {
                        this.bg(outline_hover).border_color(outline_hover)
                    }
                })
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.search_filter = filter;
                    cx.notify();
                }))
        };
        div()
            .id("search-filter-tabs")
            .h_flex()
            .h(px(36.))
            .w_full()
            .gap_2()
            .overflow_x_scroll()
            .child(filter_button(SearchFilter::All, self.tr("Все", "All"), cx))
            .child(filter_button(
                SearchFilter::Tracks,
                self.tr("Треки", "Tracks"),
                cx,
            ))
            .child(filter_button(
                SearchFilter::Albums,
                self.tr("Альбомы", "Albums"),
                cx,
            ))
            .child(filter_button(
                SearchFilter::Artists,
                self.tr("Артисты", "Artists"),
                cx,
            ))
            .child(filter_button(
                SearchFilter::Playlists,
                self.tr("Плейлисты", "Playlists"),
                cx,
            ))
            .child(filter_button(
                SearchFilter::Books,
                self.tr("Книги/подкасты", "Books/podcasts"),
                cx,
            ))
    }

    fn render_search(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let dense_height = self.viewport_height < 620.0;
        let search_focused = self
            .search_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let outline = gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: if light_theme() { 0.0 } else { 0.302 },
            a: if light_theme() { 0.3 } else { 1.0 },
        };
        let outline_hover = gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: if light_theme() { 0.451 } else { 0.502 },
            a: 1.0,
        };
        let outline_selected = gpui_kit::Hsla {
            h: 0.0,
            s: 0.0,
            l: if light_theme() { 0.0 } else { 0.9 },
            a: 1.0,
        };
        let inactive_outline = if self.search_input_hovered {
            outline_hover
        } else {
            outline
        };
        let input = Input::new(&self.search_input)
            .h(px(40.))
            .rounded_full()
            .px_3()
            .gap_2()
            .bg(if search_focused {
                color_fg().opacity(if light_theme() { 0.07 } else { 0.08 })
            } else {
                color_panel2()
            })
            .border_color(if search_focused {
                outline_selected
            } else {
                inactive_outline
            })
            .when(search_focused || self.search_input_hovered, |this| {
                this.border_2()
            })
            .when(!search_focused && !self.search_input_hovered, |this| {
                this.border_1()
            })
            .text_size(px(14.))
            .line_height(px(20.))
            .font_medium()
            .focus_ring(false)
            .prefix(
                Icon::new(IconName::Search)
                    .size_6()
                    .text_color(if search_focused {
                        outline_selected
                    } else {
                        outline
                    }),
            )
            .cleanable(true);
        let filter_tabs = self.render_search_filter_tabs(cx);
        let has_query = !self.query.trim().is_empty();
        let body = self.render_search_body(cx);
        div()
            .v_flex()
            .size_full()
            .child(
                div()
                    .w_full()
                    .v_flex()
                    .gap_5()
                    .when(dense_height, |this| this.px_4().pt_4())
                    .when(!dense_height, |this| this.px_6().pt_6())
                    .child(
                        div()
                            .id("search-input-hover")
                            .w_full()
                            .on_hover(cx.listener(|this, hovered, _, cx| {
                                this.search_input_hovered = *hovered;
                                cx.notify();
                            }))
                            .child(input),
                    )
                    .when(has_query, |this| this.child(filter_tabs)),
            )
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .id("search-results-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .child(body),
                ),
            )
    }

    fn render_search_body(&mut self, cx: &mut Context<Self>) -> Div {
        let dense_height = self.viewport_height < 620.0;
        let mut content = div()
            .v_flex()
            .w_full()
            .when(dense_height, |this| this.gap_4().px_4().pb_4().pt_4())
            .when(!dense_height, |this| this.gap_7().px_8().pb_8().pt_5());
        if self.query.trim().is_empty() {
            let recent = self.recent_searches.clone();
            return content
                .child(muted("Введите запрос или вставьте ссылку music.yandex.ru — поиск начнётся автоматически"))
                .when(!recent.is_empty(), |this| {
                    this.child(section_title(self.tr("Недавние запросы", "Recent searches"))).child(
                        div().h_flex().gap_2().flex_wrap().children(recent.into_iter().map(|query| {
                            div()
                                .id(format!("recent-search-{}", query))
                                .px_3()
                                .py_2()
                                .rounded_full()
                                .bg(color_fg().opacity(0.07))
                                .cursor_pointer()
                                .text_color(color_fg())
                                .child(query.clone())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.search_input.update(cx, |input, cx| input.set_value(query.clone(), window, cx));
                                    this.perform_search(cx);
                                }))
                        })),
                    )
                });
        }
        if !self.search_suggestions.is_empty() {
            content =
                content.child(
                    div()
                        .v_flex()
                        .gap_2()
                        .child(muted("Быстрые подсказки"))
                        .child(
                            div().h_flex().gap_2().flex_wrap().children(
                                self.search_suggestions.clone().into_iter().take(8).map(
                                    |suggestion| {
                                        div()
                                            .id(format!("search-suggestion-{suggestion}"))
                                            .px_3()
                                            .py_2()
                                            .rounded_full()
                                            .bg(color_fg().opacity(0.07))
                                            .cursor_pointer()
                                            .text_sm()
                                            .text_color(color_fg())
                                            .hover(|this| this.bg(color_fg().opacity(0.11)))
                                            .child(suggestion.clone())
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.search_input.update(cx, |input, cx| {
                                                    input.set_value(suggestion.clone(), window, cx)
                                                });
                                                this.perform_search(cx);
                                            }))
                                    },
                                ),
                            ),
                        ),
                );
        }
        if self.search_loading {
            return content.child(skeleton_page(
                self.tr(
                    "Ищу по трекам, альбомам, книгам и плейлистам…",
                    "Searching tracks, albums, books and playlists…",
                ),
                true,
            ));
        }
        let Some(results) = self.search_results.clone() else {
            return content.child(empty_state(
                self.tr("Ничего не найдено", "Nothing found"),
                "Попробуйте изменить запрос или проверить написание.",
            ));
        };
        let show_tracks = matches!(self.search_filter, SearchFilter::All | SearchFilter::Tracks);
        let show_albums = matches!(self.search_filter, SearchFilter::All | SearchFilter::Albums);
        let show_artists = matches!(
            self.search_filter,
            SearchFilter::All | SearchFilter::Artists
        );
        let show_playlists = matches!(
            self.search_filter,
            SearchFilter::All | SearchFilter::Playlists
        );
        let show_books = matches!(self.search_filter, SearchFilter::All | SearchFilter::Books);
        if results.artists.is_empty()
            && results.tracks.is_empty()
            && results.podcast_episodes.is_empty()
            && results.albums.is_empty()
            && results.podcasts.is_empty()
            && results.playlists.is_empty()
        {
            return content.child(empty_state(
                self.tr("Ничего не найдено", "Nothing found"),
                "По этому запросу Яндекс не вернул треки, альбомы, книги или плейлисты.",
            ));
        }
        if show_artists && !results.artists.is_empty() {
            let cards: Vec<AnyElement> = results
                .artists
                .iter()
                .take(8)
                .map(|a| {
                    self.card(
                        CardAction::Artist(a.clone()),
                        a.name.clone(),
                        format_genres(&a.genres),
                        crate::api::cover_url(&a.cover_uri, "400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Артисты", "Artists"),
                cards,
                self.viewport_width >= 768.0,
            ));
        }
        if show_tracks && !results.tracks.is_empty() {
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(section_title(self.tr("Треки", "Tracks")))
                            .child(self.play_all_button("play-search", results.tracks.clone(), cx)),
                    )
                    .child(self.track_list(&results.tracks, cx)),
            );
        }
        if show_books && !results.podcast_episodes.is_empty() {
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(section_title(
                                self.tr("Главы и выпуски", "Chapters and episodes"),
                            ))
                            .child(self.play_all_button(
                                "play-search-episodes",
                                results.podcast_episodes.clone(),
                                cx,
                            )),
                    )
                    .child(self.track_list(&results.podcast_episodes, cx)),
            );
        }
        if show_albums && !results.albums.is_empty() {
            let cards: Vec<AnyElement> = results
                .albums
                .iter()
                .take(10)
                .map(|a| {
                    let kind = album_content_label(&a.content_type);
                    let subtitle = if a.artists.is_empty() {
                        format!("{kind} · {}", a.year)
                    } else {
                        format!("{kind} · {} · {}", a.artists.join(", "), a.year)
                    };
                    self.card(
                        CardAction::Album(a.id.clone()),
                        a.title.clone(),
                        subtitle,
                        crate::api::cover_url(&a.cover_uri, "400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Альбомы", "Albums"),
                cards,
                self.viewport_width >= 768.0,
            ));
        }
        if show_books && !results.podcasts.is_empty() {
            let cards: Vec<AnyElement> = results
                .podcasts
                .iter()
                .take(10)
                .map(|a| {
                    self.card(
                        CardAction::Album(a.id.clone()),
                        a.title.clone(),
                        format!(
                            "{} · {}",
                            album_content_label(&a.content_type),
                            fmt_track_count(a.track_count as usize)
                        ),
                        crate::api::cover_url(&a.cover_uri, "400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Книги и подкасты", "Books and podcasts"),
                cards,
                self.viewport_width >= 768.0,
            ));
        }
        if show_playlists && !results.playlists.is_empty() {
            let cards: Vec<AnyElement> = results
                .playlists
                .iter()
                .take(10)
                .map(|p| {
                    self.card(
                        CardAction::Playlist(p.clone()),
                        p.title.clone(),
                        p.owner.clone(),
                        p.cover_url("400x400"),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            content = content.child(canonical_carousel_section(
                self.tr("Плейлисты", "Playlists"),
                cards,
                self.viewport_width >= 768.0,
            ));
        }
        content
    }

    fn render_library(&mut self, cx: &mut Context<Self>) -> Div {
        let virtual_tracks = self.library_tab == LibraryTab::Tracks;
        let dense_height = self.viewport_height < 620.0;
        let mut content = div()
            .v_flex()
            .w_full()
            .when(dense_height, |this| this.gap_3().p_4())
            .when(!dense_height, |this| this.gap_5().p_8());
        if virtual_tracks {
            content = content.h_full().min_h_0().overflow_hidden();
        }
        if self.library_loading {
            return content.child(skeleton_page(
                if self.page == Page::NonMusic {
                    self.tr("Загружаю книги и подкасты…", "Loading books and podcasts…")
                } else {
                    self.tr("Загружаю библиотеку…", "Loading library…")
                },
                self.library_tab == LibraryTab::Tracks,
            ));
        }
        let Some(library) = self.library.clone() else {
            let message = if self.library_failed {
                self.tr(
                    "Не удалось загрузить библиотеку",
                    "Could not load the library",
                )
            } else {
                self.tr("Библиотека пока пуста", "The library is empty for now")
            };
            return content
                .child(
                    div()
                        .v_flex()
                        .gap_1()
                        .child(page_title(if self.page == Page::NonMusic {
                            self.tr("Книги и подкасты", "Books & Podcasts")
                        } else {
                            self.tr("Коллекция", "Collection")
                        }))
                        .child(div().text_sm().text_color(color_muted()).child(
                            if self.page == Page::NonMusic {
                                self.tr("Продолжить слушать", "Keep listening")
                            } else {
                                self.tr("У вашей музыки есть цвет", "Your music has a color")
                            },
                        )),
                )
                .child(empty_state(
                    message,
                    self.tr(
                        "Пока нет данных. Проверьте подключение.",
                        "No data yet. Check your connection.",
                    ),
                ));
        };

        let tab_button = |id: &'static str,
                          tab: LibraryTab,
                          label: &'static str,
                          cx: &mut Context<Self>| {
            let active = self.library_tab == tab;
            Button::new(id)
                .label(label)
                .rounded_full()
                .ghost()
                .xsmall()
                .selected(active)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.library_tab = tab;
                    if matches!(
                        tab,
                        LibraryTab::Albums | LibraryTab::Artists | LibraryTab::Podcasts
                    ) {
                        let urls: Vec<String> = this
                            .library
                            .as_ref()
                            .map(|library| match tab {
                                LibraryTab::Albums => library
                                    .albums
                                    .iter()
                                    .take(32)
                                    .map(|album| crate::api::cover_url(&album.cover_uri, "400x400"))
                                    .collect(),
                                LibraryTab::Artists => library
                                    .artists
                                    .iter()
                                    .take(32)
                                    .map(|artist| {
                                        crate::api::cover_url(&artist.cover_uri, "400x400")
                                    })
                                    .collect(),
                                LibraryTab::Podcasts => {
                                    let mut urls: Vec<String> = library
                                        .albums
                                        .iter()
                                        .filter(|album| {
                                            matches!(
                                                album.content_type.as_str(),
                                                "podcast" | "audiobook"
                                            )
                                        })
                                        .take(32)
                                        .map(|album| {
                                            crate::api::cover_url(&album.cover_uri, "400x400")
                                        })
                                        .collect();
                                    urls.extend(library.podcasts.iter().take(32).map(|album| {
                                        crate::api::cover_url(&album.cover_uri, "400x400")
                                    }));
                                    urls
                                }
                                _ => Vec::new(),
                            })
                            .unwrap_or_default();
                        this.prefetch_covers(urls, cx);
                    }
                    cx.notify();
                }))
        };
        let compact_library_tabs = self.viewport_width < 1080.0;
        let library_tabs = div()
            .h_flex()
            .flex_wrap()
            .gap_1()
            .p_1()
            .when(compact_library_tabs, |this| this.rounded_2xl())
            .when(!compact_library_tabs, |this| this.rounded_full())
            .child(tab_button(
                "library-overview",
                LibraryTab::Overview,
                self.tr("Обзор", "Overview"),
                cx,
            ))
            .child(tab_button(
                "library-tracks",
                LibraryTab::Tracks,
                self.tr("Треки", "Tracks"),
                cx,
            ))
            .child(tab_button(
                "library-playlists",
                LibraryTab::Playlists,
                self.tr("Плейлисты", "Playlists"),
                cx,
            ))
            .child(tab_button(
                "library-albums",
                LibraryTab::Albums,
                self.tr("Альбомы", "Albums"),
                cx,
            ))
            .child(tab_button(
                "library-artists",
                LibraryTab::Artists,
                self.tr("Артисты", "Artists"),
                cx,
            ))
            .child(tab_button(
                "library-podcasts",
                LibraryTab::Podcasts,
                self.tr("Подкасты", "Podcasts"),
                cx,
            ))
            .child(tab_button(
                "library-history",
                LibraryTab::History,
                self.tr("История", "History"),
                cx,
            ))
            .child(tab_button(
                "library-stats",
                LibraryTab::Stats,
                self.tr("Статистика", "Statistics"),
                cx,
            ));
        let library_header = if self.viewport_width < 1080.0 {
            div()
                .v_flex()
                .gap_3()
                .child(
                    div()
                        .v_flex()
                        .gap_1()
                        .child(page_title(if self.page == Page::NonMusic {
                            self.tr("Книги и подкасты", "Books & Podcasts")
                        } else {
                            self.tr("Коллекция", "Collection")
                        }))
                        .child(div().text_sm().text_color(color_muted()).child(
                            if self.page == Page::NonMusic {
                                self.tr("Продолжить слушать", "Keep listening")
                            } else {
                                self.tr("У вашей музыки есть цвет", "Your music has a color")
                            },
                        )),
                )
                .when(self.page != Page::NonMusic, |this| this.child(library_tabs))
        } else {
            div()
                .h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .v_flex()
                        .gap_1()
                        .child(page_title(if self.page == Page::NonMusic {
                            self.tr("Книги и подкасты", "Books & Podcasts")
                        } else {
                            self.tr("Коллекция", "Collection")
                        }))
                        .child(div().text_sm().text_color(color_muted()).child(
                            if self.page == Page::NonMusic {
                                self.tr("Продолжить слушать", "Keep listening")
                            } else {
                                self.tr("У вашей музыки есть цвет", "Your music has a color")
                            },
                        )),
                )
                .when(self.page != Page::NonMusic, |this| this.child(library_tabs))
        };
        content = content.child(library_header);
        let library_filter = self
            .library_filter_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let library_objects_tab = matches!(
            self.library_tab,
            LibraryTab::Playlists | LibraryTab::Albums | LibraryTab::Artists | LibraryTab::Podcasts
        );
        if library_objects_tab {
            content = content.child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Input::new(&self.library_filter_input)
                            .w(px(230.))
                            .rounded_xl(),
                    )
                    .children(
                        [
                            (LibrarySort::Added, "library-sort-added", "по добавлению"),
                            (LibrarySort::Title, "library-sort-title", "А–Я"),
                            (
                                LibrarySort::ReverseAdded,
                                "library-sort-reverse",
                                "сначала старые",
                            ),
                        ]
                        .into_iter()
                        .map(|(sort, id, label)| {
                            let button = Button::new(id).ghost().xsmall().label(label).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.library_sort = sort;
                                    this.persist_settings();
                                    cx.notify();
                                }),
                            );
                            if self.library_sort == sort {
                                button.primary()
                            } else {
                                button
                            }
                        }),
                    ),
            );
        }

        match self.library_tab {
            LibraryTab::Overview => {
                let total_liked = library.liked_track_ids.len();
                let liked_hero_cover = library
                    .liked_tracks
                    .first()
                    .map(|track| track.cover_url("400x400"))
                    .filter(|url| !url.is_empty())
                    .or_else(|| {
                        library
                            .playlists
                            .first()
                            .map(|playlist| playlist.cover_url("400x400"))
                    })
                    .unwrap_or_default();
                content = content.child(
                    div()
                        .id("collection-overview-liked-hero")
                        .h_flex()
                        .w_full()
                        .items_center()
                        .gap_4()
                        .p_2()
                        .rounded_xl()
                        .cursor_pointer()
                        .hover(|this| this.bg(color_fg().opacity(0.06)))
                        .child(cover(liked_hero_cover, 72.0, false))
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_semibold()
                                        .text_color(color_fg())
                                        .child(self.tr("Мне нравится", "My Favorites")),
                                )
                                .child(muted(fmt_track_count(total_liked))),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .size_5()
                                .text_color(color_dim()),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.library_tab = LibraryTab::Tracks;
                            cx.notify();
                        })),
                );

                let column_count = if viewport_supports_two_track_columns(self.viewport_width) {
                    2
                } else {
                    1
                };
                let preview_count = if column_count == 2 { 10 } else { 6 };
                let preview_tracks: Vec<Track> = library
                    .liked_tracks
                    .iter()
                    .take(preview_count)
                    .cloned()
                    .collect();
                if preview_tracks.is_empty() {
                    content = content.child(empty_state(
                        self.tr("Библиотека пока пуста", "The library is empty for now"),
                        self.tr(
                            "Лайкнутые треки и плейлисты появятся здесь.",
                            "Liked tracks and playlists will appear here.",
                        ),
                    ));
                } else {
                    let mut rows = div().v_flex().w_full().gap_1();
                    for (chunk_index, chunk) in preview_tracks.chunks(column_count).enumerate() {
                        let mut row = div().h_flex().w_full().gap_4().px_1().py_1();
                        for (column, track) in chunk.iter().enumerate() {
                            let index = chunk_index * column_count + column;
                            row = row.child(div().flex_1().min_w_0().child(self.track_row(
                                track.clone(),
                                index,
                                TrackRowQueue::LikedLibrary,
                                false,
                                None,
                                false,
                                false,
                                false,
                                "collection-overview",
                                cx,
                            )));
                        }
                        if chunk.len() < column_count {
                            row = row.child(div().flex_1().min_w_0());
                        }
                        rows = rows.child(row);
                    }
                    content = content.child(rows).child(
                        Button::new("collection-show-all-tracks")
                            .ghost()
                            .small()
                            .rounded_full()
                            .label(self.tr("Показать все", "Show all"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.library_tab = LibraryTab::Tracks;
                                cx.notify();
                            })),
                    );
                }

                let artist_cards: Vec<AnyElement> = library
                    .artists
                    .iter()
                    .take(5)
                    .map(|artist| {
                        self.card(
                            CardAction::Artist(artist.clone()),
                            artist.name.clone(),
                            format_genres(&artist.genres),
                            crate::api::cover_url(&artist.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                if !artist_cards.is_empty() {
                    content = content.child(
                        canonical_carousel_section(
                            self.tr("Любимые исполнители", "Favorite Artists"),
                            artist_cards,
                            self.viewport_width >= 768.0,
                        )
                        .pt_4(),
                    );
                }

                let playlist_cards: Vec<AnyElement> = library
                    .playlists
                    .iter()
                    .take(8)
                    .map(|playlist| {
                        self.card(
                            CardAction::Playlist(playlist.clone()),
                            playlist.title.clone(),
                            fmt_track_count(playlist.track_count as usize),
                            playlist.cover_url("400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                if !playlist_cards.is_empty() {
                    content = content.child(
                        canonical_carousel_section(
                            self.tr("Мои плейлисты", "My Playlists"),
                            playlist_cards,
                            self.viewport_width >= 768.0,
                        )
                        .pt_4(),
                    );
                }

                let album_cards: Vec<AnyElement> = library
                    .albums
                    .iter()
                    .filter(|album| !matches!(album.content_type.as_str(), "podcast" | "audiobook"))
                    .take(8)
                    .map(|album| {
                        self.card(
                            CardAction::Album(album.id.clone()),
                            album.title.clone(),
                            album_type_artist_subtitle(album),
                            crate::api::cover_url(&album.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                if !album_cards.is_empty() {
                    content = content.child(
                        canonical_carousel_section(
                            self.tr("Любимые альбомы", "Favorite Albums"),
                            album_cards,
                            self.viewport_width >= 768.0,
                        )
                        .pt_4(),
                    );
                }

                let mut podcast_albums: Vec<crate::api::Album> = library
                    .albums
                    .iter()
                    .filter(|album| matches!(album.content_type.as_str(), "podcast" | "audiobook"))
                    .cloned()
                    .collect();
                for album in &library.podcasts {
                    if !podcast_albums.iter().any(|saved| saved.id == album.id) {
                        podcast_albums.push(album.clone());
                    }
                }
                let podcast_cards: Vec<AnyElement> = podcast_albums
                    .iter()
                    .take(8)
                    .map(|album| {
                        self.card(
                            CardAction::Album(album.id.clone()),
                            album.title.clone(),
                            album_type_artist_subtitle(album),
                            crate::api::cover_url(&album.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                if !podcast_cards.is_empty() {
                    content = content.child(
                        canonical_carousel_section(
                            self.tr("Подкасты и книги", "Podcasts and Books"),
                            podcast_cards,
                            self.viewport_width >= 768.0,
                        )
                        .pt_4(),
                    );
                }
            }
            LibraryTab::Tracks => {
                let total_liked = library.liked_track_ids.len();
                let liked_hero_cover = library
                    .liked_tracks
                    .first()
                    .map(|track| track.cover_url("400x400"))
                    .filter(|url| !url.is_empty())
                    .or_else(|| {
                        library
                            .playlists
                            .first()
                            .map(|playlist| playlist.cover_url("400x400"))
                    })
                    .unwrap_or_default();
                content = content.child(
                    div()
                        .id("collection-liked-hero")
                        .h_flex()
                        .w_full()
                        .items_center()
                        .gap_4()
                        .p_2()
                        .rounded_xl()
                        .cursor_pointer()
                        .hover(|this| this.bg(color_fg().opacity(0.06)))
                        .child(cover(liked_hero_cover, 72.0, false))
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_semibold()
                                        .text_color(color_fg())
                                        .child(self.tr("Мне нравится", "My Favorites")),
                                )
                                .child(muted(fmt_track_count(total_liked))),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .size_5()
                                .text_color(color_dim()),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.play_liked_collection(cx))),
                );
                if self.liked_tracks_loading {
                    content = content.child(div().px_1().child(muted(self.tr(
                        "Подгружаю остальные треки…",
                        "Loading the remaining tracks…",
                    ))));
                }
                content =
                    content.child(self.virtual_liked_track_list(library.clone(), total_liked, cx));
            }
            LibraryTab::Playlists => {
                content = content
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .flex_wrap()
                            .child(Input::new(&self.playlist_input).w(px(280.)).rounded_xl())
                            .child({
                                let button = Button::new("create-playlist-visibility")
                                    .ghost()
                                    .label(if self.create_playlist_public {
                                        self.tr("Публичный", "Public")
                                    } else {
                                        self.tr("Приватный", "Private")
                                    })
                                    .selected(self.create_playlist_public)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.create_playlist_public = !this.create_playlist_public;
                                        cx.notify();
                                    }));
                                button
                            })
                            .child(
                                Button::new("create-playlist")
                                    .primary()
                                    .icon(IconName::Plus)
                                    .label(self.tr("Создать плейлист", "Create playlist"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.create_playlist(window, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .flex_wrap()
                            .child(Input::new(&self.import_input).w(px(280.)).rounded_xl())
                            .child(
                                Button::new("import-playlist")
                                    .ghost()
                                    .icon(IconName::Plus)
                                    .label(
                                        self.tr(
                                            "Импортировать JSON/CSV/TXT",
                                            "Import JSON/CSV/TXT",
                                        ),
                                    )
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.import_playlist(window, cx)
                                    })),
                            )
                            .child(muted("только список треков, без аудиофайлов")),
                    );
                let mut playlists = library.playlists.clone();
                if !library_filter.is_empty() {
                    playlists.retain(|p| {
                        p.title.to_lowercase().contains(&library_filter)
                            || p.owner.to_lowercase().contains(&library_filter)
                    });
                }
                match self.library_sort {
                    LibrarySort::Added => {}
                    LibrarySort::Title => playlists.sort_by_key(|a| a.title.to_lowercase()),
                    LibrarySort::ReverseAdded => playlists.reverse(),
                }
                playlists.sort_by_key(|p| !self.pinned_playlists.contains(&Self::playlist_key(p)));
                let cards: Vec<AnyElement> = playlists
                    .iter()
                    .map(|p| {
                        self.card(
                            CardAction::Playlist(p.clone()),
                            p.title.clone(),
                            fmt_track_count(p.track_count as usize),
                            p.cover_url("400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                content = content
                    .when(cards.is_empty(), |this| {
                        this.child(muted("Плейлистов пока нет"))
                    })
                    .when(!cards.is_empty(), |this| {
                        this.child(horizontal_card_carousel(cards))
                    });
            }
            LibraryTab::Albums => {
                let mut albums: Vec<crate::api::Album> = library
                    .albums
                    .iter()
                    .filter(|album| !matches!(album.content_type.as_str(), "podcast" | "audiobook"))
                    .cloned()
                    .collect();
                if !library_filter.is_empty() {
                    albums.retain(|a| {
                        a.title.to_lowercase().contains(&library_filter)
                            || a.artists.join(" ").to_lowercase().contains(&library_filter)
                    });
                }
                match self.library_sort {
                    LibrarySort::Added => {}
                    LibrarySort::Title => albums.sort_by_key(|a| a.title.to_lowercase()),
                    LibrarySort::ReverseAdded => albums.reverse(),
                }
                albums.sort_by_key(|a| !self.pinned_albums.contains(&a.id));
                let cards: Vec<AnyElement> = albums
                    .iter()
                    .map(|a| {
                        let kind = album_content_label(&a.content_type);
                        let subtitle = if a.artists.is_empty() {
                            kind.to_string()
                        } else {
                            format!("{kind} · {}", a.artists.join(", "))
                        };
                        self.card(
                            CardAction::Album(a.id.clone()),
                            a.title.clone(),
                            subtitle,
                            crate::api::cover_url(&a.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                content = content
                    .when(cards.is_empty(), |this| {
                        this.child(muted("Любимых альбомов пока нет"))
                    })
                    .when(!cards.is_empty(), |this| {
                        this.child(horizontal_card_carousel(cards))
                    });
            }
            LibraryTab::Artists => {
                let mut artists = library.artists.clone();
                if !library_filter.is_empty() {
                    artists.retain(|a| {
                        a.name.to_lowercase().contains(&library_filter)
                            || a.genres.join(" ").to_lowercase().contains(&library_filter)
                    });
                }
                match self.library_sort {
                    LibrarySort::Added => {}
                    LibrarySort::Title => artists.sort_by_key(|a| a.name.to_lowercase()),
                    LibrarySort::ReverseAdded => artists.reverse(),
                }
                artists.sort_by_key(|a| !self.pinned_artists.contains(&a.id));
                let cards: Vec<AnyElement> = artists
                    .iter()
                    .map(|a| {
                        self.card(
                            CardAction::Artist(a.clone()),
                            a.name.clone(),
                            format_genres(&a.genres),
                            crate::api::cover_url(&a.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                content = content
                    .when(cards.is_empty(), |this| {
                        this.child(muted("Любимых артистов пока нет"))
                    })
                    .when(!cards.is_empty(), |this| {
                        this.child(horizontal_card_carousel(cards))
                    });
            }
            LibraryTab::Podcasts => {
                let mut all_shelf_albums: Vec<crate::api::Album> = library
                    .albums
                    .iter()
                    .filter(|album| matches!(album.content_type.as_str(), "podcast" | "audiobook"))
                    .cloned()
                    .collect();
                if !library_filter.is_empty() {
                    all_shelf_albums.retain(|album| {
                        album.title.to_lowercase().contains(&library_filter)
                            || album
                                .artists
                                .join(" ")
                                .to_lowercase()
                                .contains(&library_filter)
                    });
                }
                match self.library_sort {
                    LibrarySort::Added => {}
                    LibrarySort::Title => all_shelf_albums.sort_by_key(|a| a.title.to_lowercase()),
                    LibrarySort::ReverseAdded => all_shelf_albums.reverse(),
                }
                let shelf_albums: Vec<crate::api::Album> = all_shelf_albums
                    .iter()
                    .filter(|album| self.podcast_filter.matches(&album.content_type))
                    .cloned()
                    .collect();
                let shelf_cards: Vec<AnyElement> = shelf_albums
                    .iter()
                    .map(|album| {
                        self.card(
                            CardAction::Album(album.id.clone()),
                            album.title.clone(),
                            album_type_artist_subtitle(album),
                            crate::api::cover_url(&album.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                let first_discovery_id = library
                    .podcasts
                    .iter()
                    .filter(|album| self.podcast_filter.matches(&album.content_type))
                    .filter(|album| !all_shelf_albums.iter().any(|saved| saved.id == album.id))
                    .map(|album| album.id.clone())
                    .next();
                let cards: Vec<AnyElement> = library
                    .podcasts
                    .iter()
                    .filter(|album| self.podcast_filter.matches(&album.content_type))
                    .filter(|album| !all_shelf_albums.iter().any(|saved| saved.id == album.id))
                    .map(|album| {
                        self.card(
                            CardAction::Album(album.id.clone()),
                            album.title.clone(),
                            album_type_artist_subtitle(album),
                            crate::api::cover_url(&album.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                let continue_track =
                    self.history
                        .iter()
                        .map(|entry| entry.track.clone())
                        .find(|track| {
                            track.remember_position
                                || matches!(track.content_type.as_str(), "podcast" | "audiobook")
                        });
                let compact_feature_cards = self.viewport_width < 1050.0;
                let feature_card = |id: &'static str,
                                    title: String,
                                    detail: String,
                                    icon: IconName,
                                    color_a: gpui_kit::Hsla,
                                    color_b: gpui_kit::Hsla| {
                    div()
                        .id(id)
                        .relative()
                        .h_flex()
                        .w(px(if compact_feature_cards { 268. } else { 320. }))
                        .h(px(if compact_feature_cards { 96. } else { 122. }))
                        .overflow_hidden()
                        .rounded_2xl()
                        .cursor_pointer()
                        .p_4()
                        .gap_3()
                        .bg(linear_gradient(
                            128.,
                            linear_color_stop(color_a.opacity(0.86), 0.),
                            linear_color_stop(color_b.opacity(0.72), 1.),
                        ))
                        .border_1()
                        .border_color(ON_VIVID.opacity(0.14))
                        .shadow_lg()
                        .hover(|this| this.border_color(ON_VIVID.opacity(0.34)))
                        .child(
                            div()
                                .absolute()
                                .right(px(12.))
                                .top(px(-12.))
                                .w(px(76.))
                                .h(px(76.))
                                .rounded_full()
                                .bg(ON_VIVID.opacity(0.16)),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px(58.))
                                .bottom(px(-24.))
                                .w(px(88.))
                                .h(px(88.))
                                .rounded_full()
                                .bg(ON_VIVID.opacity(0.11)),
                        )
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .truncate()
                                        .text_lg()
                                        .font_bold()
                                        .text_color(ON_VIVID)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .line_height(px(15.))
                                        .whitespace_normal()
                                        .line_clamp(2)
                                        .text_color(ON_VIVID.opacity(0.82))
                                        .child(detail),
                                ),
                        )
                        .child(
                            div()
                                .w(px(46.))
                                .h(px(46.))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(ON_VIVID.opacity(0.18))
                                .border_1()
                                .border_color(ON_VIVID.opacity(0.24))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Icon::new(icon).text_color(ON_VIVID)),
                        )
                };
                let mut continue_card = feature_card(
                    "podcast-continue-card",
                    self.tr("Продолжить", "Continue").into(),
                    continue_track
                        .as_ref()
                        .map(|track| format!("{} · {}", track.artist_line(), track.title))
                        .unwrap_or_else(|| {
                            "Начните выпуск или главу — сюда попадёт точка возврата".into()
                        }),
                    IconName::Play,
                    gpui_kit::Hsla {
                        h: 0.78,
                        s: 0.82,
                        l: 0.48,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.06,
                        s: 0.96,
                        l: 0.54,
                        a: 1.0,
                    },
                );
                if let Some(track) = continue_track.clone() {
                    continue_card = continue_card.on_click(cx.listener(move |this, _, _, cx| {
                        this.play_tracks(vec![track.clone()], 0, cx)
                    }));
                }
                let mut shelf_card = feature_card(
                    "podcast-shelf-card",
                    self.tr("Моя полка", "My shelf").into(),
                    format!(
                        "{} в коллекции · открыть первую книгу или подкаст",
                        library
                            .albums
                            .iter()
                            .filter(|album| matches!(
                                album.content_type.as_str(),
                                "podcast" | "audiobook"
                            ))
                            .count()
                    ),
                    IconName::Library,
                    gpui_kit::Hsla {
                        h: 0.58,
                        s: 0.86,
                        l: 0.45,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.72,
                        s: 0.76,
                        l: 0.52,
                        a: 1.0,
                    },
                );
                if let Some(album) = all_shelf_albums.first() {
                    let album_id = album.id.clone();
                    shelf_card = shelf_card.on_click(cx.listener(move |this, _, window, cx| {
                        this.open_album(album_id.clone(), Some(window), cx)
                    }));
                } else {
                    shelf_card = shelf_card.on_click(cx.listener(|this, _, _, cx| {
                        this.library_tab = LibraryTab::Albums;
                        cx.notify();
                    }));
                }
                let mut discover_card = feature_card(
                    "podcast-discover-card",
                    "Новое для вас".into(),
                    "Свежие рекомендации Яндекса собраны ниже большими карточками".into(),
                    IconName::Sparkles,
                    gpui_kit::Hsla {
                        h: 0.36,
                        s: 0.72,
                        l: 0.42,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.13,
                        s: 0.92,
                        l: 0.52,
                        a: 1.0,
                    },
                );
                if let Some(album_id) = first_discovery_id {
                    discover_card =
                        discover_card.on_click(cx.listener(move |this, _, window, cx| {
                            this.open_album(album_id.clone(), Some(window), cx)
                        }));
                }
                content = content.child(div().h_flex().gap_4().flex_wrap().children([
                    continue_card.into_any_element(),
                    shelf_card.into_any_element(),
                    discover_card.into_any_element(),
                ]));
                content = content.child(
                    div()
                        .h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child({
                            let button = Button::new("podcast-filter-all")
                                .label(self.tr("Все", "All"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.podcast_filter = PodcastShelfFilter::All;
                                    cx.notify();
                                }));
                            if self.podcast_filter == PodcastShelfFilter::All {
                                button.primary()
                            } else {
                                button.ghost()
                            }
                        })
                        .child({
                            let button = Button::new("podcast-filter-podcasts")
                                .label(self.tr("Подкасты", "Podcasts"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.podcast_filter = PodcastShelfFilter::Podcasts;
                                    cx.notify();
                                }));
                            if self.podcast_filter == PodcastShelfFilter::Podcasts {
                                button.primary()
                            } else {
                                button.ghost()
                            }
                        })
                        .child({
                            let button = Button::new("podcast-filter-audiobooks")
                                .label(self.tr("Аудиокниги", "Audiobooks"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.podcast_filter = PodcastShelfFilter::Audiobooks;
                                    cx.notify();
                                }));
                            if self.podcast_filter == PodcastShelfFilter::Audiobooks {
                                button.primary()
                            } else {
                                button.ghost()
                            }
                        }),
                );
                if !shelf_cards.is_empty() {
                    content = content.child(
                        div()
                            .v_flex()
                            .gap_3()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(section_title(self.tr("Моя полка", "My shelf")))
                                    .child(muted("Любимые книги и подкасты из вашей коллекции")),
                            )
                            .child(div().h_flex().gap_4().flex_wrap().children(shelf_cards)),
                    );
                } else if !all_shelf_albums.is_empty() {
                    content = content.child(muted(match self.podcast_filter {
                        PodcastShelfFilter::All => "На полке пока пусто",
                        PodcastShelfFilter::Podcasts => "В избранном пока нет подкастов",
                        PodcastShelfFilter::Audiobooks => "В избранном пока нет аудиокниг",
                    }));
                }
                content = content
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(section_title(match self.podcast_filter {
                                PodcastShelfFilter::All => "Подкасты и книги недели",
                                PodcastShelfFilter::Podcasts => "Подкасты недели",
                                PodcastShelfFilter::Audiobooks => "Аудиокниги недели",
                            }))
                            .child(muted(
                                "Рекомендации Яндекса · выпуски и главы открываются как коллекции",
                            )),
                    )
                    .when(cards.is_empty(), |this| {
                        this.child(muted("Подкасты пока не загрузились"))
                    })
                    .when(!cards.is_empty(), |this| {
                        this.child(horizontal_card_carousel(cards))
                    });
            }
            LibraryTab::History => {
                let entries: Vec<HistoryEntry> = self.history.iter().take(120).cloned().collect();
                let today = chrono::Local::now().date_naive();
                let mut groups: Vec<(String, Vec<Track>)> = Vec::new();
                for entry in entries {
                    let label = chrono::DateTime::from_timestamp(entry.played_at as i64, 0)
                        .map(|dt| dt.with_timezone(&chrono::Local).date_naive())
                        .map(|date| match (today - date).num_days() {
                            0 => self.tr("Сегодня", "Today").to_string(),
                            1 => self.tr("Вчера", "Yesterday").to_string(),
                            days if days <= 7 => self.tr("На этой неделе", "This week").to_string(),
                            _ => self.tr("Раньше", "Earlier").to_string(),
                        })
                        .unwrap_or_else(|| self.tr("Раньше", "Earlier").to_string());
                    if groups.last().is_some_and(|(last, _)| last == &label) {
                        if let Some((_, tracks)) = groups.last_mut() {
                            tracks.push(entry.track.clone());
                        }
                    } else {
                        groups.push((label, vec![entry.track.clone()]));
                    }
                }
                let has_history = !groups.is_empty();
                let sections: Vec<AnyElement> = groups
                    .into_iter()
                    .enumerate()
                    .map(|(group_index, (label, tracks))| {
                        div()
                            .v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(color_accent_text())
                                            .child(label),
                                    )
                                    .child(muted(format!("{} записей", tracks.len()))),
                            )
                            .child(self.track_list_with_wave_salt(
                                &tracks,
                                false,
                                &format!("history-{group_index}"),
                                cx,
                            ))
                            .into_any_element()
                    })
                    .collect();
                content = content
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(section_title(
                                self.tr("История прослушивания", "Listening history"),
                            ))
                            .child(muted(
                                "Локальная временная лента этого клиента · до 300 записей",
                            )),
                    )
                    .when(!has_history, |this| {
                        this.child(empty_state(
                            "История пока пуста",
                            "Запустите трек, главу книги или выпуск подкаста — они появятся здесь.",
                        ))
                    })
                    .when(has_history, |this| {
                        this.child(div().v_flex().gap_5().children(sections))
                    });
            }
            LibraryTab::Stats => {
                let mut artists: Vec<(String, u64)> = self
                    .stats
                    .seconds_by_artist
                    .iter()
                    .map(|(artist, seconds)| (artist.clone(), *seconds))
                    .collect();
                artists.sort_by_key(|(_, seconds)| u64::MAX - *seconds);
                let max_artist_seconds = artists
                    .iter()
                    .map(|(_, seconds)| *seconds)
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let hours = self.stats.total_seconds as f64 / 3600.0;
                let today = chrono::Local::now().date_naive();
                let month_prefix = today.format("%Y-%m").to_string();
                let month_seconds: u64 = self
                    .stats
                    .seconds_by_day
                    .iter()
                    .filter(|(day, _)| day.starts_with(&month_prefix))
                    .map(|(_, seconds)| *seconds)
                    .sum();
                let mut streak_days = 0_u64;
                for offset in 0..365 {
                    let day = today - chrono::Duration::days(offset);
                    let key = day.format("%Y-%m-%d").to_string();
                    let seconds = self.stats.seconds_by_day.get(&key).copied().unwrap_or(0);
                    if seconds > 0 {
                        streak_days += 1;
                    } else if offset == 0 {
                        continue;
                    } else {
                        break;
                    }
                }
                content = content
                    .child(section_title(self.tr("Локальная статистика", "Local statistics")))
                    .child(muted("Яндекс не отдаёт персональную статистику прослушивания, поэтому здесь только данные, собранные этим клиентом на устройстве."))
                    .child(
                        div().h_flex().gap_3().flex_wrap()
                            .child(div().v_flex().min_w(px(180.)).p_4().rounded_xl().bg(color_panel()).child(div().text_2xl().font_bold().text_color(color_accent_text()).child(format!("{hours:.1} ч"))).child(muted("время прослушивания")))
                            .child(div().v_flex().min_w(px(180.)).p_4().rounded_xl().bg(color_panel()).child(div().text_2xl().font_bold().text_color(color_accent_text()).child(self.stats.completed_plays.to_string())).child(muted("дослушано треков")))
                            .child(div().v_flex().min_w(px(180.)).p_4().rounded_xl().bg(color_panel()).child(div().text_2xl().font_bold().text_color(color_accent_text()).child(fmt_listening_minutes(month_seconds))).child(muted("в этом месяце")))
                            .child(div().v_flex().min_w(px(180.)).p_4().rounded_xl().bg(color_panel()).child(div().text_2xl().font_bold().text_color(color_accent_text()).child(format!("{streak_days}"))).child(muted("дней подряд")))
                            .child(div().v_flex().min_w(px(180.)).p_4().rounded_xl().bg(color_panel()).child(div().text_2xl().font_bold().text_color(color_accent_text()).child(self.stats.skips.to_string())).child(muted("пропусков")))
                    )
                    .child(section_title(self.tr("Динамика по дням", "Daily listening")))
                    .child({
                        let today = chrono::Local::now().date_naive();
                        let day_rows: Vec<(String, u64)> = (0..14)
                            .rev()
                            .map(|offset| {
                                let day = today - chrono::Duration::days(offset);
                                let key = day.format("%Y-%m-%d").to_string();
                                let seconds = self.stats.seconds_by_day.get(&key).copied().unwrap_or(0);
                                (day.format("%d.%m").to_string(), seconds)
                            })
                            .collect();
                        let max_seconds = day_rows.iter().map(|(_, seconds)| *seconds).max().unwrap_or(1).max(1);
                        let current_week: u64 = day_rows.iter().skip(7).map(|(_, seconds)| *seconds).sum();
                        let previous_week: u64 = day_rows.iter().take(7).map(|(_, seconds)| *seconds).sum();
                        let trend = if previous_week == 0 {
                            if current_week > 0 { "новая активность за 7 дней".to_string() } else { "пока нет данных за 14 дней".to_string() }
                        } else {
                            let diff = (current_week as f64 / previous_week as f64 - 1.0) * 100.0;
                            format!("{}% к прошлым 7 дням", if diff >= 0.0 { format!("+{diff:.0}") } else { format!("{diff:.0}") })
                        };
                        div().v_flex().gap_2().p_4().rounded_xl().bg(color_panel())
                            .child(
                                div().h_flex().items_end().gap_2().h(px(112.))
                                    .children(day_rows.into_iter().map(|(day, seconds)| {
                                        div().v_flex().items_center().justify_end().gap_1().h_full().w(px(28.))
                                            .child(
                                                div().w(px(18.))
                                                    .h(px((seconds as f32 / max_seconds as f32 * 72.0).max(if seconds > 0 { 5.0 } else { 2.0 })))
                                                    .rounded_md()
                                                    .bg(if seconds > 0 { color_yellow().opacity(0.82) } else { color_panel2() }),
                                            )
                                            .child(div().text_size(px(9.)).text_color(color_muted()).child(day))
                                    })),
                            )
                            .child(muted(format!(
                                "{} мин за последние 7 дней · {}",
                                current_week / 60,
                                trend
                            )))
                    })
                    .child(section_title(self.tr("Топ артистов", "Top artists")))
                    .when(artists.is_empty(), |this| this.child(muted(self.tr("Пока недостаточно данных", "Not enough data yet"))))
                    .children(artists.into_iter().take(12).enumerate().map(|(index, (artist, seconds))| {
                        div().h_flex().items_center().gap_3().px_3().py_2().rounded_xl().bg(if index % 2 == 0 { color_fg().opacity(0.035) } else { color_fg().opacity(0.018) })
                            .child(div().w(px(28.)).text_color(color_accent_text()).font_semibold().child(format!("{}", index + 1)))
                            .child(div().v_flex().flex_1().gap_1()
                                .child(div().text_color(color_fg()).child(artist))
                                .child(
                                    div().h(px(4.)).w_full().rounded_full().bg(color_panel2())
                                        .child(
                                            div().h_full()
                                                .w(relative((seconds as f32 / max_artist_seconds as f32).clamp(0.02, 1.0)))
                                                .rounded_full()
                                                .bg(color_yellow().opacity(0.82)),
                                        ),
                                ))
                            .child(muted(fmt_listening_minutes(seconds)))
                    }))
                    .child(section_title(self.tr("Топ треков", "Top tracks")))
                    .child({
                        let mut tracks: Vec<(String, u64)> = self
                            .stats
                            .seconds_by_track
                            .iter()
                            .map(|(track_id, seconds)| (track_id.clone(), *seconds))
                            .collect();
                        tracks.sort_by_key(|(_, seconds)| u64::MAX - *seconds);
                        let rows: Vec<AnyElement> = tracks
                            .into_iter()
                            .take(8)
                            .enumerate()
                            .map(|(index, (track_id, seconds))| {
                                let label = self
                                    .history
                                    .iter()
                                    .find(|entry| entry.track.id == track_id)
                                    .map(|entry| format!("{} — {}", entry.track.artist_line(), entry.track.title))
                                    .unwrap_or(track_id);
                                div().h_flex().items_center().gap_3().px_3().py_2().rounded_xl().bg(if index % 2 == 0 { color_fg().opacity(0.03) } else { color_fg().opacity(0.015) })
                                    .child(div().w(px(24.)).text_color(color_accent_text()).font_semibold().child(format!("{}", index + 1)))
                                    .child(div().flex_1().truncate().text_color(color_fg()).child(label))
                                    .child(muted(fmt_listening_minutes(seconds)))
                                    .into_any_element()
                            })
                            .collect();
                        if rows.is_empty() {
                            div().child(muted(self.tr("Пока недостаточно данных", "Not enough data yet")))
                        } else {
                            div().v_flex().gap_1().children(rows)
                        }
                    });
            }
        }
        content
    }

    fn render_chart(&mut self, cx: &mut Context<Self>) -> Div {
        let chart = self
            .home
            .as_ref()
            .map(|h| h.chart.clone())
            .unwrap_or_default();
        let dense_height = self.viewport_height < 620.0;
        div()
            .v_flex()
            .w_full()
            .when(dense_height, |this| this.gap_3().p_4())
            .when(!dense_height, |this| this.gap_5().p_8())
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .child(page_title(
                        self.tr("Чарт Яндекс Музыки", "Yandex Music chart"),
                    ))
                    .child(self.play_all_button("play-chart", chart.clone(), cx)),
            )
            .when(chart.is_empty(), |this| {
                let message = if self.home_loading || (self.home.is_none() && !self.home_failed) {
                    self.tr("Чарт ещё загружается", "The chart is still loading")
                } else if self.home_failed {
                    self.tr("Не удалось загрузить чарт", "Could not load the chart")
                } else {
                    self.tr(
                        "В чарте пока нет доступных треков",
                        "No available tracks in the chart yet",
                    )
                };
                this.child(empty_state(
                    message,
                    self.tr(
                        "Пока нет данных. Проверьте подключение.",
                        "No data yet. Check your connection.",
                    ),
                ))
            })
            .when(!chart.is_empty(), |this| {
                this.child(self.track_list(&chart, cx))
            })
    }

    fn load_wave_settings(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.wave_settings_loading {
            return;
        }
        self.wave_settings_loading = true;
        self.wave_settings_failed = false;
        cx.notify();
        let token = self.token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).wave_settings(None) })
                .await;
            this.update(cx, |this, cx| {
                this.wave_settings_loading = false;
                match result {
                    Ok(settings) => {
                        let image_urls = settings
                            .context_items
                            .iter()
                            .map(|item| item.image_url.clone())
                            .chain(
                                settings
                                    .diversity
                                    .iter()
                                    .flat_map(|group| group.values.iter())
                                    .chain(
                                        settings
                                            .mood_energy
                                            .iter()
                                            .flat_map(|group| group.values.iter()),
                                    )
                                    .chain(
                                        settings
                                            .language
                                            .iter()
                                            .flat_map(|group| group.values.iter()),
                                    )
                                    .map(|value| value.image_url.clone()),
                            )
                            .filter(|url| !url.is_empty())
                            .collect();
                        this.wave_settings = Some(settings);
                        this.wave_settings_failed = false;
                        this.prefetch_covers(image_urls, cx);
                    }
                    Err(_) => {
                        this.wave_settings_failed = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn localized_wave_value(&self, seed: &str, title: &str) -> String {
        let (russian, english) = match seed {
            "settingDiversity:favorite" => ("Любимое", "Favorites"),
            "settingDiversity:discover" => ("Незнакомое", "Unfamiliar"),
            "settingDiversity:popular" => ("Популярное", "Popular"),
            "settingMoodEnergy:active" => ("Бодрое", "Energetic"),
            "settingMoodEnergy:fun" => ("Весёлое", "Joyful"),
            "settingMoodEnergy:calm" => ("Спокойное", "Calm"),
            "settingMoodEnergy:sad" => ("Грустное", "Sad"),
            "activity:wake-up" => ("Просыпаться", "Waking up"),
            "activity:road-trip" => ("В дороге", "On the road"),
            "activity:work-background" => ("Работа", "Working"),
            "activity:workout" => ("Тренировка", "Working out"),
            "activity:fall-asleep" => ("Засыпать", "Falling asleep"),
            _ => (title, title),
        };
        self.tr(russian, english).to_string()
    }

    fn wave_setting_pill(
        &self,
        seed: String,
        title: String,
        _image_url: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.wave_seed.as_deref() == Some(seed.as_str());
        let label = self.localized_wave_value(&seed, &title);
        div()
            .id(format!("wave-setting-pill-{seed}"))
            .h_flex()
            .items_center()
            .gap_2()
            .px(px(20.))
            .py(px(12.))
            .rounded_full()
            .cursor_pointer()
            .bg(if selected {
                color_fg().opacity(0.16)
            } else {
                color_fg().opacity(0.08)
            })
            .border_2()
            .border_color(if selected {
                color_yellow()
            } else {
                color_fg().opacity(0.0)
            })
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_medium()
                    .text_color(if selected { color_fg() } else { color_muted() })
                    .child(label),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.wave_settings_open = false;
                this.load_wave_with_seed(Some(seed.clone()), true, cx)
            }))
    }

    fn wave_setting_diversity_card(
        &self,
        value: WaveRestrictionValue,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.wave_seed.as_deref() == Some(value.seed.as_str());
        let label = self.localized_wave_value(&value.seed, &value.title);
        div()
            .id(format!("wave-diversity-{}", value.value))
            .v_flex()
            .flex_1()
            .min_w_0()
            .h(px(102.))
            .items_center()
            .pt_4()
            .pb_4()
            .gap(px(10.))
            .rounded_xl()
            .cursor_pointer()
            .bg(if selected {
                color_fg().opacity(0.15)
            } else {
                color_fg().opacity(0.07)
            })
            .border_2()
            .border_color(if selected {
                color_yellow()
            } else {
                color_fg().opacity(0.0)
            })
            .child(if value.image_url.is_empty() {
                div()
                    .size_10()
                    .rounded_full()
                    .bg(linear_gradient(
                        135.,
                        linear_color_stop(color_yellow(), 0.),
                        linear_color_stop(color_fg().opacity(0.45), 1.),
                    ))
                    .into_any_element()
            } else {
                cover(value.image_url.clone(), 40.0, true).into_any_element()
            })
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_medium()
                    .text_color(color_fg())
                    .child(label),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.wave_settings_open = false;
                this.load_wave_with_seed(Some(value.seed.clone()), true, cx)
            }))
    }

    fn wave_setting_mood_circle(
        &self,
        value: WaveRestrictionValue,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.wave_seed.as_deref() == Some(value.seed.as_str());
        let label = self.localized_wave_value(&value.seed, &value.title);
        let hue = match value.value.as_str() {
            "active" => 0.05,
            "fun" => 0.13,
            "calm" => 0.56,
            "sad" => 0.68,
            _ => 0.78,
        };
        div()
            .id(format!("wave-mood-energy-{}", value.value))
            .v_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .child(
                div()
                    .size_16()
                    .rounded_full()
                    .border_2()
                    .border_color(if selected {
                        color_yellow()
                    } else {
                        color_fg().opacity(0.0)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if value.image_url.is_empty() {
                        div()
                            .size(px(52.))
                            .rounded_full()
                            .bg(linear_gradient(
                                135.,
                                linear_color_stop(
                                    gpui_kit::Hsla {
                                        h: hue,
                                        s: 0.9,
                                        l: 0.58,
                                        a: 1.0,
                                    },
                                    0.,
                                ),
                                linear_color_stop(
                                    gpui_kit::Hsla {
                                        h: hue + 0.08,
                                        s: 0.85,
                                        l: 0.46,
                                        a: 1.0,
                                    },
                                    1.,
                                ),
                            ))
                            .into_any_element()
                    } else {
                        cover(value.image_url.clone(), 52.0, true).into_any_element()
                    }),
            )
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_medium()
                    .text_color(if selected { color_fg() } else { color_muted() })
                    .child(label),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.wave_settings_open = false;
                this.load_wave_with_seed(Some(value.seed.clone()), true, cx)
            }))
    }

    fn wave_settings_group(&self, title: String, controls: Vec<AnyElement>, grid: bool) -> Div {
        div()
            .v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_medium()
                    .text_color(color_fg())
                    .child(title),
            )
            .child(
                div()
                    .h_flex()
                    .w_full()
                    .gap(px(12.))
                    .when(!grid, |this| this.flex_wrap())
                    .when(grid, |this| this.justify_between())
                    .children(controls),
            )
    }

    fn fallback_wave_settings() -> WaveSettingsData {
        let restriction =
            |value: &str, title: &str, prefix: &str, image: &str| WaveRestrictionValue {
                value: value.into(),
                title: title.into(),
                seed: format!("{prefix}:{value}"),
                image_url: image.into(),
            };
        WaveSettingsData {
            context_items: [
                ("activity:wake-up", "Просыпаться", "https://avatars.mds.yandex.net/get-music-misc/28592/rotor-activity-wake-up-agent-cover-RSUMc/200x200"),
                ("activity:road-trip", "В дороге", "https://avatars.mds.yandex.net/get-music-misc/70683/rotor-activity-road-trip-agent-cover-S1vPp/200x200"),
                ("activity:work-background", "Работа", "https://avatars.mds.yandex.net/get-music-misc/2413828/rotor-activity-work-background-agent-cover-5t6qb/200x200"),
                ("activity:workout", "Тренировка", "https://avatars.mds.yandex.net/get-music-misc/2413828/rotor-activity-workout-agent-cover-Wcrjo/200x200"),
                ("activity:fall-asleep", "Засыпать", "https://avatars.mds.yandex.net/get-music-misc/28592/rotor-activity-fall-asleep-agent-cover-XaOnj/200x200"),
            ]
            .into_iter()
            .map(|(seed, title, image_url)| WaveContextItem {
                seed: seed.into(),
                title: title.into(),
                image_url: image_url.into(),
            })
            .collect(),
            diversity: Some(WaveRestrictionGroup {
                title: "По характеру".into(),
                values: vec![
                    restriction("favorite", "Любимое", "settingDiversity", "https://avatars.mds.yandex.net/get-music-misc/49997/img.69d4d4c039235242ca959c24/orig"),
                    restriction("discover", "Незнакомое", "settingDiversity", "https://avatars.mds.yandex.net/get-music-misc/34161/img.69d4d4be39235242ca959c22/orig"),
                    restriction("popular", "Популярное", "settingDiversity", "https://avatars.mds.yandex.net/get-music-misc/49997/img.69d4d4bf39235242ca959c23/orig"),
                ],
            }),
            mood_energy: Some(WaveRestrictionGroup {
                title: "Под настроение".into(),
                values: vec![
                    restriction("active", "Бодрое", "settingMoodEnergy", "https://avatars.mds.yandex.net/get-music-misc/49997/img.6144b25fc0719634c7e6a46e/orig"),
                    restriction("fun", "Весёлое", "settingMoodEnergy", "https://avatars.mds.yandex.net/get-music-misc/49997/img.6144b263c0719634c7e6a471/orig"),
                    restriction("calm", "Спокойное", "settingMoodEnergy", "https://avatars.mds.yandex.net/get-music-misc/70850/img.6144b261c0719634c7e6a470/orig"),
                    restriction("sad", "Грустное", "settingMoodEnergy", "https://avatars.mds.yandex.net/get-music-misc/2406661/img.6144b260c0719634c7e6a46f/orig"),
                ],
            }),
            language: None,
        }
    }

    fn render_wave_settings_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let settings = self
            .wave_settings
            .clone()
            .filter(|settings| {
                settings.diversity.is_some()
                    || settings.mood_energy.is_some()
                    || settings.language.is_some()
                    || !settings.context_items.is_empty()
            })
            .unwrap_or_else(Self::fallback_wave_settings);
        let mut sections = div().v_flex().w_full().gap_5();
        if !settings.context_items.is_empty() {
            let controls = settings
                .context_items
                .iter()
                .map(|item| {
                    self.wave_setting_pill(
                        item.seed.clone(),
                        item.title.clone(),
                        item.image_url.clone(),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            sections = sections.child(self.wave_settings_group(
                self.tr("По активности", "By activity").to_string(),
                controls,
                false,
            ));
        }
        if let Some(diversity) = settings.diversity {
            let controls = diversity
                .values
                .iter()
                .map(|value| {
                    self.wave_setting_diversity_card(value.clone(), cx)
                        .into_any_element()
                })
                .collect();
            let title = if diversity.title == "По характеру" {
                self.tr("По характеру", "By character").to_string()
            } else {
                diversity.title
            };
            sections = sections.child(self.wave_settings_group(title, controls, false));
        }
        if let Some(mood_energy) = settings.mood_energy {
            let controls = mood_energy
                .values
                .iter()
                .map(|value| {
                    self.wave_setting_mood_circle(value.clone(), cx)
                        .into_any_element()
                })
                .collect();
            let title = if mood_energy.title == "Под настроение" {
                self.tr("Под настроение", "By mood").to_string()
            } else {
                mood_energy.title
            };
            sections = sections.child(self.wave_settings_group(title, controls, true));
        }
        if let Some(language) = settings.language {
            let controls = language
                .values
                .iter()
                .map(|value| {
                    self.wave_setting_pill(
                        value.seed.clone(),
                        value.title.clone(),
                        String::new(),
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            let title = if language.title == "По языку" {
                self.tr("По языку", "By language").to_string()
            } else {
                language.title
            };
            sections = sections.child(self.wave_settings_group(title, controls, false));
        }

        let mobile_panel = self.viewport_width < 768.0;
        let panel = div().id("wave-settings-panel").absolute().v_flex();
        let panel = if mobile_panel {
            panel.inset_0().size_full().rounded(px(0.))
        } else {
            panel
                .top(px(7.))
                .right(px(7.))
                .bottom(px(9.))
                .w(px(410.))
                .max_w_full()
                .rounded(px(16.))
        };
        let panel = panel
            .bg(gpui_kit::Hsla {
                h: 0.0,
                s: 0.0,
                l: if light_theme() {
                    245.0 / 255.0
                } else {
                    26.0 / 255.0
                },
                a: 0.9,
            })
            .p_3()
            .border_1()
            .border_color(color_border())
            .shadow_lg()
            .child(
                div()
                    .h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .mb_5()
                    .child(
                        div()
                            .text_size(px(22.))
                            .line_height(px(32.))
                            .font_bold()
                            .text_color(color_fg())
                            .child(self.tr("Настроить Мою волну", "Customize My Vibe")),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                wave_circle_control(IconName::RotateCcw, 30.0, false)
                                    .id("wave-settings-reset")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.wave_settings_open = false;
                                        this.load_wave_with_seed(None, true, cx)
                                    })),
                            )
                            .child(
                                wave_circle_control(IconName::X, 30.0, false)
                                    .id("wave-settings-close")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.wave_settings_open = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(sections),
            );
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("wave-settings-outside")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.wave_settings_open = false;
                        cx.notify();
                    })),
            )
            .child(panel)
            .into_any_element()
    }

    fn render_stations(&mut self, cx: &mut Context<Self>) -> Div {
        let dense_height = self.viewport_height < 620.0;
        let content_width = self.content_width_estimate();
        let title_size = if content_width < 520.0 { 28.0 } else { 32.0 };
        let mut content = div()
            .v_flex()
            .w_full()
            .max_w(px(1760.))
            .when(dense_height, |this| this.gap_4().p_4())
            .when(!dense_height, |this| this.gap_6().p_8())
            .child(
                div()
                    .text_size(px(title_size))
                    .line_height(px(title_size))
                    .font_bold()
                    .text_color(color_fg())
                    .child(self.tr("Настроения и жанры", "Moods and genres")),
            )
            .child(muted(self.tr(
                "Серверные Rotor-станции Яндекса с живыми обложками. Выбор карточки сразу запускает её волну.",
                "Server-side Yandex Rotor stations with live artwork. Choosing a card starts its wave immediately.",
            )));
        if self.stations_loading {
            return content.child(skeleton_page(
                self.tr("Загружаю серверные станции…", "Loading server stations…"),
                false,
            ));
        }
        if self.stations.is_empty() {
            return content.child(empty_state(
                self.tr("Станции пока не загружены", "Stations are not loaded yet"),
                self.tr(
                    "Проверьте сеть или откройте раздел ещё раз — список приходит из Rotor API.",
                    "Check the network or open the section again — the list comes from the Rotor API.",
                ),
            ));
        }
        for (kind, title, subtitle) in [
            (
                "mood",
                "По настроению",
                "серверные волны настроения из Rotor API",
            ),
            (
                "genre",
                "По жанру",
                "серверные жанровые станции из Rotor API",
            ),
            (
                "activity",
                "По активности",
                "серверные станции активности из Rotor API",
            ),
        ] {
            let available_width = (self.viewport_width
                - self.sidebar_width_for_viewport(self.viewport_width)
                - 104.0)
                .max(320.0);
            let station_columns = (available_width / 302.0).floor().max(1.0);
            let station_width = ((available_width - (station_columns - 1.0) * 12.0)
                / station_columns)
                .clamp(286.0, 430.0);
            let stations: Vec<StationInfo> = self
                .stations
                .iter()
                .filter(|station| station.kind == kind)
                .take(24)
                .cloned()
                .collect();
            if stations.is_empty() {
                continue;
            }
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child({
                        let heading = div()
                            .gap_3()
                            .child(section_title(self.tr(
                                match title {
                                    "По настроению" => "По настроению",
                                    "По жанру" => "По жанру",
                                    _ => "По активности",
                                },
                                match title {
                                    "По настроению" => "By mood",
                                    "По жанру" => "By genre",
                                    _ => "By activity",
                                },
                            )))
                            .child(muted(subtitle));
                        if self.viewport_width < 1100.0 {
                            heading.v_flex().gap_1()
                        } else {
                            heading.h_flex().items_end()
                        }
                    })
                    .child(
                        div()
                            .h_flex()
                            .w(px(available_width))
                            .gap(px(12.))
                            .flex_wrap()
                            .children(stations.into_iter().map(|station| {
                                let seed = station.seed.clone();
                                let accent = gpui_kit::Hsla {
                                    h: seed_hue(&station.seed),
                                    s: 0.76,
                                    l: 0.55,
                                    a: 1.0,
                                };
                                let deep = gpui_kit::Hsla {
                                    h: accent.h,
                                    s: 0.68,
                                    l: if light_theme() { 0.24 } else { 0.12 },
                                    a: 1.0,
                                };
                                let kind_label = self.tr(
                                    match station.kind.as_str() {
                                        "mood" => "Настроение",
                                        "genre" => "Жанр",
                                        "activity" => "Активность",
                                        _ => "Станция",
                                    },
                                    match station.kind.as_str() {
                                        "mood" => "Mood",
                                        "genre" => "Genre",
                                        "activity" => "Activity",
                                        _ => "Station",
                                    },
                                );
                                let fallback_description = match station.kind.as_str() {
                                    "mood" => "Волна по настроению",
                                    "genre" => "Жанровая волна",
                                    "activity" => "Волна для активности",
                                    _ => "Персональная станция",
                                };
                                let description = if station.description.is_empty()
                                    || station.description == "Моя волна"
                                {
                                    fallback_description.to_string()
                                } else {
                                    station.description.clone()
                                };
                                div()
                                    .id(format!("station-{}", station.seed.replace(':', "-")))
                                    .relative()
                                    .w(px(station_width))
                                    .h(px(154.))
                                    .rounded_2xl()
                                    .overflow_hidden()
                                    .bg(linear_gradient(
                                        125.,
                                        linear_color_stop(deep.opacity(0.96), 0.),
                                        linear_color_stop(SCRIM_BLACK.opacity(0.94), 1.),
                                    ))
                                    .border_1()
                                    .border_color(accent.opacity(0.24))
                                    .cursor_pointer()
                                    .hover(|this| this.border_color(accent.opacity(0.58)))
                                    .when(!station.image_url.is_empty(), |this| {
                                        let image = if let Some(path) =
                                            cached_cover_variant(&station.image_url)
                                        {
                                            img(path)
                                        } else {
                                            img(station.image_url.clone())
                                        };
                                        this.child(
                                            image
                                                .absolute()
                                                .inset_0()
                                                .size_full()
                                                .object_fit(ObjectFit::Cover)
                                                .opacity(0.54),
                                        )
                                    })
                                    .child(div().absolute().inset_0().bg(linear_gradient(
                                        108.,
                                        linear_color_stop(SCRIM_BLACK.opacity(0.08), 0.),
                                        linear_color_stop(SCRIM_BLACK.opacity(0.78), 0.72),
                                    )))
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .bottom_0()
                                            .w(px(4.))
                                            .bg(accent.opacity(0.88)),
                                    )
                                    .child(
                                        div()
                                            .v_flex()
                                            .size_full()
                                            .justify_between()
                                            .p_4()
                                            .child(
                                                div()
                                                    .h_flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .px_2()
                                                            .py_1()
                                                            .rounded_full()
                                                            .bg(ON_VIVID.opacity(0.14))
                                                            .text_size(px(10.))
                                                            .font_bold()
                                                            .text_color(ON_VIVID.opacity(0.9))
                                                            .child(kind_label),
                                                    )
                                                    .child(
                                                        Icon::new(match station.kind.as_str() {
                                                            "mood" => IconName::Sparkles,
                                                            "genre" => IconName::Music,
                                                            "activity" => IconName::Activity,
                                                            _ => IconName::Radio,
                                                        })
                                                        .small()
                                                        .text_color(ON_VIVID.opacity(0.72)),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .h_flex()
                                                    .items_end()
                                                    .justify_between()
                                                    .gap_3()
                                                    .child(
                                                        div()
                                                            .v_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .text_lg()
                                                                    .line_height(px(22.))
                                                                    .whitespace_normal()
                                                                    .line_clamp(2)
                                                                    .font_bold()
                                                                    .text_color(ON_VIVID)
                                                                    .child(station.name.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .truncate()
                                                                    .text_xs()
                                                                    .text_color(
                                                                        ON_VIVID.opacity(0.72),
                                                                    )
                                                                    .child(description),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .size_10()
                                                            .rounded_full()
                                                            .bg(ON_VIVID.opacity(0.16))
                                                            .border_1()
                                                            .border_color(ON_VIVID.opacity(0.18))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                Icon::new(IconName::Play)
                                                                    .small()
                                                                    .text_color(ON_VIVID),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.page = Page::Wave;
                                        this.page_transition_epoch =
                                            this.page_transition_epoch.wrapping_add(1);
                                        this.load_wave_with_seed(Some(seed.clone()), true, cx);
                                    }))
                            })),
                    ),
            );
        }
        content
    }

    fn render_wave(&mut self, cx: &mut Context<Self>, viewport: Size<Pixels>) -> Div {
        let current = if self.queue_is_wave {
            self.current_track.clone()
        } else {
            None
        };
        let viewport_width: f32 = viewport.width.into();
        let viewport_height: f32 = viewport.height.into();
        let sidebar_width = if self.wave_focus_mode {
            0.0
        } else {
            self.sidebar_width_for_viewport(viewport_width)
        };
        let content_width = (viewport_width - sidebar_width).max(360.0);
        let compact_width = content_width < 900.0;
        let short_layout = viewport_height < 740.0;
        let very_short_layout = viewport_height < 590.0;
        let split_layout = !compact_width;
        let animation_quality = self.effective_animation_quality();
        let wave_heading = match self.wave_seed.as_deref() {
            Some("mood:energetic") => self.tr("Волна энергии", "Energy Vibe"),
            Some("mood:calm") => self.tr("Волна спокойствия", "Calm Vibe"),
            Some("mood:happy") => self.tr("Волна счастья", "Happy Vibe"),
            Some("genre:electronic") => self.tr("Электронная волна", "Electronic Vibe"),
            _ => self.tr("Моя волна", "My Vibe"),
        };
        let mood_selector = div()
            .id("wave-open-settings")
            .h_flex()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .rounded_full()
            .cursor_pointer()
            .bg(ON_VIVID.opacity(0.08))
            .border_1()
            .border_color(ON_VIVID.opacity(0.08))
            .child(
                Icon::new(IconName::Settings)
                    .small()
                    .text_color(ON_VIVID.opacity(0.72)),
            )
            .child(
                div()
                    .text_sm()
                    .font_medium()
                    .text_color(ON_VIVID.opacity(0.78))
                    .child(self.tr("Настроить Мою волну", "Customize My Vibe")),
            )
            .hover(|this| this.bg(ON_VIVID.opacity(0.12)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.wave_settings_open = true;
                if this.wave_settings.is_none() {
                    this.load_wave_settings(cx);
                }
                cx.notify();
            }))
            .into_any_element();
        let utility_controls = div()
            .absolute()
            .top(px(if short_layout { 12.0 } else { 18.0 }))
            .right(px(if compact_width { 14.0 } else { 22.0 }))
            .h_flex()
            .gap_2()
            .child(
                wave_circle_control(IconName::Settings, 34.0, false)
                    .id("wave-utility-settings")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.wave_settings_open = !this.wave_settings_open;
                        if this.wave_settings_open && this.wave_settings.is_none() {
                            this.load_wave_settings(cx);
                        }
                        cx.notify();
                    })),
            )
            .child(
                wave_circle_control(IconName::ListMusic, 34.0, false)
                    .id("wave-utility-queue")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_main_page(Page::Queue, cx);
                    })),
            )
            .child(
                wave_circle_control(IconName::AudioWaveform, 34.0, false)
                    .id("wave-utility-refresh")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let seed = this.wave_seed.clone();
                        this.load_wave_with_seed(seed, true, cx)
                    })),
            )
            .child(
                wave_circle_control(
                    if self.wave_focus_mode {
                        IconName::Minimize
                    } else {
                        IconName::Maximize
                    },
                    34.0,
                    self.wave_focus_mode,
                )
                .id("wave-utility-focus")
                .on_click(cx.listener(|this, _, _, cx| this.toggle_wave_focus_mode(cx))),
            )
            .into_any_element();

        if current.is_none() {
            let title_control = div()
                .id("wave-title-control")
                .h_flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .child(
                    Icon::new(if self.wave_loading {
                        IconName::LoaderCircle
                    } else {
                        IconName::Play
                    })
                    .with_size(px(if viewport_width >= 1920.0 { 40.0 } else { 24.0 }))
                    .text_color(ON_VIVID),
                )
                .child(
                    div()
                        .text_size(px(if viewport_width >= 1920.0 { 34.0 } else { 32.0 }))
                        .line_height(px(48.))
                        .font_black()
                        .text_color(ON_VIVID)
                        .child(wave_heading),
                )
                .on_click(cx.listener(|this, _, _, cx| this.start_wave(cx)));
            let settings_control = div()
                .id("wave-customize-control")
                .absolute()
                .left_0()
                .right_0()
                .top(px(viewport_height / 2.0 + 44.0))
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("wave-customize-button")
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .px_4()
                        .py_2()
                        .rounded_full()
                        .bg(color_fg().opacity(0.13))
                        .cursor_pointer()
                        .hover(|this| this.bg(color_fg().opacity(0.2)))
                        .child(
                            Icon::new(IconName::Settings)
                                .small()
                                .text_color(ON_VIVID.opacity(0.86)),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_medium()
                                .text_color(ON_VIVID)
                                .child(self.tr("Настроить", "Customize")),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.wave_settings_open = true;
                            if this.wave_settings.is_none() {
                                this.load_wave_settings(cx);
                            }
                            cx.notify();
                        })),
                );
            return div()
                .v_flex()
                .relative()
                .w_full()
                .h_full()
                .overflow_hidden()
                .bg(SCRIM_BLACK)
                .child(wave_particles(
                    false,
                    animation_quality,
                    content_width,
                    viewport_height,
                    self.animation_style,
                    self.cover_palette,
                    (0.0, 0.0, 0.0),
                    0.0,
                    self.background_intensity,
                    false,
                    self.wave_seed.as_deref(),
                ))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(title_control),
                )
                .child(settings_control)
                .when(self.wave_settings_open, |this| {
                    this.child(self.render_wave_settings_panel(cx))
                });
        }

        let Some(track) = current else {
            return div().w_full().h_full().bg(SCRIM_BLACK);
        };
        let current_liked = self.liked_ids.contains(&track.id);
        let track_progress = if self.duration > 0.0 {
            (self.position / self.duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let buffer_progress = self.audio_buffer_fraction().clamp(0.0, 1.0);
        let lyric_window = if self.lyrics_track_id.as_ref() == Some(&track.id) {
            self.lyrics
                .as_deref()
                .and_then(|lines| wave_lyric_window(lines, self.lyrics_position()))
        } else {
            None
        };
        let karaoke_visible = lyric_window.is_some();
        let next_wave_track = if !self.wave_focus_mode {
            self.queue_index
                .and_then(|index| self.queue.get(index + 1))
                .cloned()
        } else {
            None
        };
        let context_track = track.clone();

        let content_width_limit = if split_layout {
            (content_width * 0.46).clamp(360.0, 590.0)
        } else {
            (content_width - 56.0).clamp(280.0, 620.0)
        };
        let title_size = if very_short_layout || short_layout {
            22.0
        } else if compact_width {
            32.0
        } else {
            40.0
        };
        let meta_cover_size = if very_short_layout {
            52.0
        } else if compact_width {
            56.0
        } else {
            76.0
        };
        let wave_quality_label = playback_quality_badge(&self.stream_quality_label);
        let metadata_text = div()
            .v_flex()
            .min_w_0()
            .flex_1()
            .gap_1()
            .when(split_layout, |this| this.items_start())
            .when(!split_layout, |this| this.items_center())
            .child(
                div()
                    .text_size(px(10.5))
                    .font_semibold()
                    .text_color(color_yellow().opacity(0.84))
                    .child(wave_heading.to_uppercase()),
            )
            .child(
                div()
                    .w_full()
                    .when(!split_layout, |this| this.text_center())
                    .whitespace_normal()
                    .line_clamp(2)
                    .font_bold()
                    .text_size(px(title_size))
                    .line_height(px(title_size + 4.0))
                    .text_color(ON_VIVID)
                    .child(track.title.clone()),
            )
            .child(
                div()
                    .h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .when(!split_layout, |this| this.justify_center())
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px((content_width_limit - 62.0).max(160.0)))
                            .when(!split_layout, |this| this.text_center())
                            .truncate()
                            .text_size(px(if compact_width { 14.5 } else { 16.5 }))
                            .text_color(ON_VIVID.opacity(0.62))
                            .child(track.artist_line()),
                    )
                    .when_some(wave_quality_label, |this, (label, lossless)| {
                        this.child(
                            div()
                                .flex_shrink_0()
                                .px_1()
                                .h(px(15.))
                                .rounded(px(4.))
                                .bg(if lossless {
                                    color_yellow()
                                } else {
                                    ON_VIVID.opacity(0.11)
                                })
                                .border_1()
                                .border_color(if lossless {
                                    color_yellow()
                                } else {
                                    ON_VIVID.opacity(0.16)
                                })
                                .text_size(px(8.))
                                .line_height(px(13.))
                                .font_bold()
                                .text_color(if lossless {
                                    ON_YELLOW
                                } else {
                                    ON_VIVID.opacity(0.7)
                                })
                                .child(label),
                        )
                    }),
            );
        let metadata = div()
            .h_flex()
            .w(px(content_width_limit))
            .max_w_full()
            .items_center()
            .gap_3()
            .when(split_layout, |this| {
                this.child(div().rounded(px(16.)).shadow_lg().child(cover(
                    track.cover_url("200x200"),
                    meta_cover_size,
                    false,
                )))
            })
            .child(metadata_text)
            .into_any_element();

        let karaoke = lyric_window.filter(|_| karaoke_visible).map(|window| {
            div()
                .id("wave-karaoke-open")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.open_lyrics(cx)))
                .child(wave_karaoke_block(
                    window,
                    compact_width,
                    short_layout,
                    content_width_limit.min(560.0),
                ))
                .into_any_element()
        });

        let progress_width = if split_layout {
            content_width_limit.min(540.0)
        } else {
            (content_width - 64.0).clamp(250.0, 540.0)
        };
        let progress_block = div()
            .v_flex()
            .w(px(progress_width))
            .max_w_full()
            .gap_1()
            .child(
                div()
                    .id("wave-progress-capsule")
                    .relative()
                    .w_full()
                    .h(px(28.))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            let bounds = this.seek_slider.read(cx).bounds();
                            let width = f32::from(bounds.size.width);
                            if width <= 1.0 || this.duration <= 0.0 {
                                return;
                            }
                            let x = f32::from(event.position.x);
                            let left = f32::from(bounds.left());
                            let fraction = ((x - left) / width).clamp(0.0, 1.0);
                            let target = fraction as f64 * this.duration;
                            this.seek_slider.update(cx, |state, cx| {
                                state.set_value(fraction * 1000.0, window, cx);
                            });
                            this.position = target;
                            this.player.seek(target);
                            this.seek_dragging = false;
                            cx.notify();
                        }),
                    )
                    .on_drag(WaveSeekDrag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                    .on_drag_move(cx.listener(
                        |this, event: &DragMoveEvent<WaveSeekDrag>, window, cx| {
                            let bounds = this.seek_slider.read(cx).bounds();
                            let width = f32::from(bounds.size.width);
                            if width <= 1.0 || this.duration <= 0.0 {
                                return;
                            }
                            let x = f32::from(event.event.position.x);
                            let left = f32::from(bounds.left());
                            let fraction = ((x - left) / width).clamp(0.0, 1.0);
                            this.seek_dragging = true;
                            this.position = fraction as f64 * this.duration;
                            this.seek_slider.update(cx, |state, cx| {
                                state.set_value(fraction * 1000.0, window, cx);
                            });
                            cx.notify();
                        },
                    ))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseUpEvent, _, cx| {
                            if !this.seek_dragging {
                                return;
                            }
                            let bounds = this.seek_slider.read(cx).bounds();
                            let width = f32::from(bounds.size.width);
                            if width > 1.0 && this.duration > 0.0 {
                                let x = f32::from(event.position.x);
                                let left = f32::from(bounds.left());
                                let fraction = ((x - left) / width).clamp(0.0, 1.0);
                                this.position = fraction as f64 * this.duration;
                                this.player.seek(this.position);
                            }
                            this.seek_dragging = false;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if this.seek_dragging {
                                this.player.seek(this.position);
                                this.seek_dragging = false;
                                cx.notify();
                            }
                        }),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(12.))
                            .h(px(4.))
                            .rounded_full()
                            .bg(ON_VIVID.opacity(0.13)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(12.))
                            .h(px(4.))
                            .w(relative(buffer_progress))
                            .rounded_full()
                            .bg(ON_VIVID.opacity(0.08)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(12.))
                            .h(px(4.))
                            .w(relative(track_progress as f32))
                            .rounded_full()
                            .bg(color_yellow()),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative((track_progress as f32).clamp(0.006, 0.994)))
                            .top(px(8.5))
                            .ml(-px(5.5))
                            .w(px(11.))
                            .h(px(11.))
                            .rounded_full()
                            .bg(ON_VIVID)
                            .border_2()
                            .border_color(color_yellow())
                            .shadow_lg(),
                    )
                    .child(
                        div().absolute().inset_0().opacity(0.01).child(
                            Slider::new(&self.seek_slider)
                                .tab_stop(false)
                                .accessibility_label(self.tr("Перемотка трека", "Track seek")),
                        ),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .w_full()
                    .justify_between()
                    .text_size(px(11.))
                    .text_color(ON_VIVID.opacity(0.62))
                    .child(fmt_secs(self.position))
                    .child(fmt_secs(self.duration)),
            )
            .into_any_element();

        let transport_controls = div()
            .h_flex()
            .w(px(progress_width))
            .items_center()
            .when(split_layout, |this| this.justify_start())
            .when(!split_layout, |this| this.justify_center())
            .gap_3()
            .child(
                wave_circle_control(IconName::ThumbsDown, 42.0, false)
                    .id("wave-dislike-current")
                    .on_click(cx.listener(|this, _, _, cx| this.dislike_current(cx))),
            )
            .child(
                wave_circle_control(IconName::SkipBack, 40.0, false)
                    .id("wave-prev-main")
                    .on_click(cx.listener(|this, _, _, cx| this.previous_track(cx))),
            )
            .child(
                div()
                    .id("wave-play-main")
                    .w(px(if short_layout { 56.0 } else { 64.0 }))
                    .h(px(if short_layout { 56.0 } else { 64.0 }))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(color_yellow())
                    .shadow_lg()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(if self.paused || self.player_empty {
                            IconName::Play
                        } else {
                            IconName::Pause
                        })
                        .size_7()
                        .text_color(ON_YELLOW),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx))),
            )
            .child(
                wave_circle_control(IconName::SkipForward, 40.0, false)
                    .id("wave-next-main")
                    .on_click(cx.listener(|this, _, _, cx| this.next_track(true, cx))),
            )
            .child(
                wave_circle_control(IconName::Heart, 42.0, current_liked)
                    .id("wave-like-current")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_like_current(cx))),
            )
            .into_any_element();

        let next_preview = next_wave_track
            .filter(|_| !short_layout && split_layout)
            .map(|next| {
                div()
                    .id("wave-next-preview")
                    .h_flex()
                    .max_w(px(content_width_limit.min(470.0)))
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(ON_VIVID.opacity(0.07))
                    .border_1()
                    .border_color(ON_VIVID.opacity(0.07))
                    .child(cover(next.cover_url("100x100"), 24.0, false))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(ON_VIVID.opacity(0.68))
                            .child(format!("{} — {}", next.artist_line(), next.title)),
                    )
                    .hover(|this| this.bg(ON_VIVID.opacity(0.08)))
                    .on_click(cx.listener(|this, _, _, cx| this.open_main_page(Page::Queue, cx)))
                    .into_any_element()
            });

        let content_column = div()
            .v_flex()
            .when(split_layout, |this| this.items_start())
            .when(!split_layout, |this| this.items_center())
            .justify_center()
            .gap(px(if very_short_layout {
                6.0
            } else if short_layout {
                9.0
            } else {
                15.0
            }))
            .child(metadata)
            .when_some(karaoke, |this, karaoke| this.child(karaoke))
            .child(progress_block)
            .child(transport_controls)
            .when_some(next_preview, |this, preview| this.child(preview))
            .when(!(very_short_layout && !split_layout), |this| {
                this.child(mood_selector)
            })
            .into_any_element();

        let root = div()
            .v_flex()
            .relative()
            .w_full()
            .h_full()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener({
                    let track = context_track.clone();
                    move |this, event: &MouseDownEvent, _, cx| {
                        this.open_current_track_context_menu(track.clone(), event.position, cx);
                    }
                }),
            )
            .child(utility_controls)
            .when(self.wave_settings_open, |this| {
                this.child(self.render_wave_settings_panel(cx))
            });

        if split_layout {
            root.child(
                div()
                    .h_flex()
                    .size_full()
                    .child(div().h_full().w(relative(0.34)).min_w(px(260.)))
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .items_start()
                            .justify_center()
                            .p_6()
                            .child(content_column),
                    ),
            )
        } else {
            root.child(
                div()
                    .v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap(px(if very_short_layout {
                        5.0
                    } else if short_layout {
                        8.0
                    } else {
                        15.0
                    }))
                    .p(px(if short_layout { 10.0 } else { 18.0 }))
                    .child(content_column),
            )
        }
    }
    fn filtered_detail_tracks(&self, tracks: &[Track], cx: &mut Context<Self>) -> Vec<Track> {
        let query = self
            .detail_filter_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        if query.is_empty() {
            return tracks.to_vec();
        }
        tracks
            .iter()
            .filter(|track| {
                track.title.to_lowercase().contains(&query)
                    || track.artist_line().to_lowercase().contains(&query)
                    || track.album_title.to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }

    fn render_detail_filter(&self) -> Div {
        div()
            .h_flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .w(px(430.))
                    .max_w_full()
                    .rounded_full()
                    .bg(color_fg().opacity(0.08))
                    .child(
                        Input::new(&self.detail_filter_input)
                            .prefix(Icon::new(IconName::Search).small())
                            .cleanable(true),
                    ),
            )
            .child(
                div()
                    .px_4()
                    .py_2()
                    .rounded_full()
                    .bg(color_fg().opacity(0.08))
                    .text_sm()
                    .font_semibold()
                    .text_color(color_fg())
                    .child(self.tr("Все", "All")),
            )
    }

    fn render_detail(&mut self, cx: &mut Context<Self>) -> Div {
        let body = self.render_detail_body(cx);
        let mut content = div().v_flex().w_full();
        if !self.nav_history.is_empty() || !self.nav_forward.is_empty() {
            content = content.child(div().px_6().pt_4().child(self.navigation_controls(cx)));
        }
        content.child(body)
    }

    fn render_detail_body(&mut self, cx: &mut Context<Self>) -> Div {
        if self.detail_loading {
            return div().v_flex().p_6().child(skeleton_page(
                self.tr("Загружаю содержимое…", "Loading content…"),
                true,
            ));
        }
        let Some(detail) = self.detail.clone() else {
            return div().v_flex().p_6().child(self.tr("Нет данных", "No data"));
        };
        let compact_detail = self.viewport_width < 768.0;
        let detail_cover_size = if compact_detail { 168.0 } else { 204.0 };
        let detail_tint = match &detail {
            DetailData::Album { album, .. } => hex_to_hsla(&album.average_color),
            DetailData::Artist { artist, .. } => hex_to_hsla(&artist.average_color),
            DetailData::Playlist { playlist, .. } => hex_to_hsla(&playlist.average_color),
        };
        match detail {
            DetailData::Album { album, tracks } => {
                let (detail_title_size, detail_title_line_height) =
                    canonical_detail_title_metrics(&album.title, compact_detail);
                let visible_tracks = self.filtered_detail_tracks(&tracks, cx);
                let progress_total = tracks
                    .iter()
                    .filter(|track| track.remember_position)
                    .count();
                let progress_finished = tracks
                    .iter()
                    .filter(|track| track.remember_position && track.stream_finished)
                    .count();
                let continue_index = tracks.iter().position(|track| {
                    track.remember_position
                        && !track.stream_finished
                        && track
                            .stream_position_sec
                            .or_else(|| self.playback_positions.get(&track.id).copied())
                            .is_some_and(|position| position >= 8.0)
                });
                let collection_progress = if progress_total > 0 {
                    progress_finished as f32 / progress_total as f32
                } else {
                    0.0
                };
                div()
                    .v_flex()
                    .w_full()
                    .relative()
                    .gap_8()
                    .px_4()
                    .py_6()
                    .when_some(detail_tint, |this, tint| {
                        this.child(detail_average_background(tint))
                    })
                    .child(
                        div()
                            .h_flex()
                            .gap_6()
                            .items_center()
                            .px_4()
                            .child(cover(
                                crate::api::cover_url(&album.cover_uri, "400x400"),
                                detail_cover_size,
                                false,
                            ))
                            .child(
                                div()
                                    .v_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .gap_0()
                                    .child(
                                        div()
                                            .mb(px(10.))
                                            .text_sm()
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(
                                                album_content_label(&album.content_type)
                                                    .to_uppercase(),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .mb(px(8.))
                                            .text_size(px(detail_title_size))
                                            .line_height(px(detail_title_line_height))
                                            .whitespace_normal()
                                            .font_bold()
                                            .text_color(color_fg())
                                            .child(album.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .mb(px(32.))
                                            .text_sm()
                                            .line_height(px(20.))
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(format!(
                                                "{} · {} · {}",
                                                album.artists.join(", "),
                                                album.year,
                                                fmt_collection_item_count(
                                                    &album.content_type,
                                                    tracks.len()
                                                )
                                            )),
                                    )
                                    .when(progress_total > 0, |this| {
                                        this.child(
                                            div()
                                                .v_flex()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .h(px(4.))
                                                        .w(px(280.))
                                                        .rounded_full()
                                                        .bg(color_panel2())
                                                        .child(
                                                            div()
                                                                .h_full()
                                                                .w(relative(collection_progress.clamp(0.01, 1.0)))
                                                                .rounded_full()
                                                                .bg(color_yellow()),
                                                        ),
                                                )
                                                .child(muted(format!(
                                                    "прогресс: {} из {} · {}%",
                                                    progress_finished,
                                                    progress_total,
                                                    (collection_progress * 100.0).round() as u32
                                                ))),
                                        )
                                    })
                                    .child(
                                        div()
                                            .h_flex()
                                            .flex_wrap()
                                            .gap_3()
                                            .items_center()
                                            .child(self.play_all_button(
                                                "play-album",
                                                tracks.clone(),
                                                cx,
                                            ))
                                            .when_some(continue_index, |this, index| {
                                                let queue = tracks.clone();
                                                this.child(
                                                    Button::new("continue-collection")
                                                        .primary()
                                                        .icon(IconName::Play)
                                                        .label(format!("Продолжить с {}", index + 1))
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if let Some(track) = queue.get(index) {
                                                                this.pending_resume_position = track
                                                                    .stream_position_sec
                                                                    .or_else(|| this.playback_positions.get(&track.id).copied());
                                                            }
                                                            this.play_tracks(queue.clone(), index, cx);
                                                        })),
                                                )
                                            })
                                            .child({
                                                let liked =
                                                    self.library.as_ref().is_some_and(|library| {
                                                        library
                                                            .albums
                                                            .iter()
                                                            .any(|item| item.id == album.id)
                                                    });
                                                Button::new("like-album")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(Icon::new(IconName::Heart).text_color(
                                                        if liked { color_accent_text() } else { color_muted() },
                                                    ))
                                                    .on_click(cx.listener({
                                                        let id = album.id.clone();
                                                        move |this, _, _, cx| {
                                                            this.like_object(
                                                                "album",
                                                                id.clone(),
                                                                0,
                                                                0,
                                                                !liked,
                                                                cx,
                                                            )
                                                        }
                                                    }))
                                            })
                                            .child({
                                                let pinned = self.pinned_albums.contains(&album.id);
                                                let pin_album_id = album.id.clone();
                                                Button::new("pin-album-header")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(if pinned {
                                                        IconName::BookmarkCheck
                                                    } else {
                                                        IconName::Bookmark
                                                    })
                                                    .selected(pinned)
                                                    .accessibility_label(if pinned {
                                                        self.tr("Открепить", "Unpin")
                                                    } else {
                                                        self.tr("Закрепить", "Pin")
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.toggle_album_pin(pin_album_id.clone(), cx)
                                                    }))
                                            })
                                            .child({
                                                let menu_album_id = album.id.clone();
                                                Button::new("album-header-menu")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(IconName::Ellipsis)
                                                    .accessibility_label(
                                                        self.tr("Контекстное меню", "Context menu"),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, event: &ClickEvent, _, cx| {
                                                            this.open_context_menu(
                                                                ContextMenuTarget::Album(
                                                                    menu_album_id.clone(),
                                                                ),
                                                                event.position(),
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                            }),
                                    ),
                            ),
                    )
                    .child(self.render_detail_filter())
                    .child(if visible_tracks.is_empty() {
                        empty_state(
                            if tracks.is_empty() {
                                self.tr("Здесь пока нет треков", "No tracks here yet")
                            } else {
                                self.tr("Ничего не найдено в этом списке", "Nothing found in this list")
                            },
                            self.tr("Измените или очистите фильтр над списком.", "Change or clear the filter above the list."),
                        )
                    } else {
                        self.detail_track_list(&visible_tracks, cx)
                    })
            }
            DetailData::Artist {
                artist,
                tracks,
                albums,
                similar_artists,
            } => {
                let (detail_title_size, detail_title_line_height) =
                    canonical_detail_title_metrics(&artist.name, compact_detail);
                let cards: Vec<AnyElement> = albums
                    .iter()
                    .take(10)
                    .map(|a| {
                        self.card(
                            CardAction::Album(a.id.clone()),
                            a.title.clone(),
                            a.year.clone(),
                            crate::api::cover_url(&a.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                let visible_tracks = self.filtered_detail_tracks(&tracks, cx);
                let similar_cards: Vec<AnyElement> = similar_artists
                    .iter()
                    .take(10)
                    .map(|artist| {
                        self.card(
                            CardAction::Artist(artist.clone()),
                            artist.name.clone(),
                            format_genres(&artist.genres),
                            crate::api::cover_url(&artist.cover_uri, "400x400"),
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                div()
                    .v_flex()
                    .w_full()
                    .relative()
                    .gap_8()
                    .px_4()
                    .py_6()
                    .when_some(detail_tint, |this, tint| {
                        this.child(detail_average_background(tint))
                    })
                    .child(
                        div()
                            .h_flex()
                            .gap_6()
                            .items_center()
                            .px_4()
                            .child(cover(
                                crate::api::cover_url(&artist.cover_uri, "400x400"),
                                detail_cover_size,
                                true,
                            ))
                            .child(
                                div()
                                    .v_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .gap_0()
                                    .child(
                                        div()
                                            .mb(px(10.))
                                            .text_sm()
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(self.tr("АРТИСТ", "ARTIST")),
                                    )
                                    .child(
                                        div()
                                            .mb(px(8.))
                                            .text_size(px(detail_title_size))
                                            .line_height(px(detail_title_line_height))
                                            .whitespace_normal()
                                            .font_bold()
                                            .text_color(color_fg())
                                            .child(artist.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .mb(px(32.))
                                            .text_sm()
                                            .line_height(px(20.))
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(format_genres(&artist.genres)),
                                    )
                                    .child(
                                        div()
                                            .h_flex()
                                            .flex_wrap()
                                            .gap_3()
                                            .items_center()
                                            .child(self.play_all_button(
                                                "play-artist",
                                                tracks.clone(),
                                                cx,
                                            ))
                                            .child(
                                                Button::new("shuffle-artist")
                                                    .ghost()
                                                    .icon(IconName::Shuffle)
                                                    .label(self.tr("Перемешать", "Shuffle"))
                                                    .on_click(cx.listener({
                                                        let tracks = tracks.clone();
                                                        move |this, _, _, cx| {
                                                            this.play_tracks_shuffled(
                                                                tracks.clone(),
                                                                cx,
                                                            )
                                                        }
                                                    })),
                                            )
                                            .child({
                                                let liked =
                                                    self.library.as_ref().is_some_and(|library| {
                                                        library
                                                            .artists
                                                            .iter()
                                                            .any(|item| item.id == artist.id)
                                                    });
                                                Button::new("like-artist")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(Icon::new(IconName::Heart).text_color(
                                                        if liked {
                                                            color_accent_text()
                                                        } else {
                                                            color_muted()
                                                        },
                                                    ))
                                                    .on_click(cx.listener({
                                                        let id = artist.id.clone();
                                                        move |this, _, _, cx| {
                                                            this.like_object(
                                                                "artist",
                                                                id.clone(),
                                                                0,
                                                                0,
                                                                !liked,
                                                                cx,
                                                            )
                                                        }
                                                    }))
                                            })
                                            .child({
                                                let pinned =
                                                    self.pinned_artists.contains(&artist.id);
                                                let pin_artist = artist.clone();
                                                Button::new("pin-artist-header")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(if pinned {
                                                        IconName::BookmarkCheck
                                                    } else {
                                                        IconName::Bookmark
                                                    })
                                                    .selected(pinned)
                                                    .accessibility_label(if pinned {
                                                        self.tr("Открепить", "Unpin")
                                                    } else {
                                                        self.tr("Закрепить", "Pin")
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.toggle_artist_pin(
                                                            pin_artist.clone(),
                                                            cx,
                                                        )
                                                    }))
                                            })
                                            .child({
                                                let menu_artist = artist.clone();
                                                Button::new("artist-header-menu")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(IconName::Ellipsis)
                                                    .accessibility_label(
                                                        self.tr("Контекстное меню", "Context menu"),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, event: &ClickEvent, _, cx| {
                                                            this.open_context_menu(
                                                                ContextMenuTarget::Artist(
                                                                    menu_artist.clone(),
                                                                ),
                                                                event.position(),
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_3()
                            .child(section_title(self.tr("Популярные треки", "Popular tracks")))
                            .child(self.render_detail_filter())
                            .child(if visible_tracks.is_empty() {
                                empty_state(
                                    if tracks.is_empty() {
                                        self.tr("Здесь пока нет треков", "No tracks here yet")
                                    } else {
                                        self.tr(
                                            "Ничего не найдено в этом списке",
                                            "Nothing found in this list",
                                        )
                                    },
                                    self.tr(
                                        "Измените или очистите фильтр над списком.",
                                        "Change or clear the filter above the list.",
                                    ),
                                )
                            } else {
                                self.track_list(&visible_tracks, cx)
                            }),
                    )
                    .when(!albums.is_empty(), |this| {
                        this.child(canonical_carousel_section(
                            self.tr("Альбомы", "Albums"),
                            cards,
                            self.viewport_width >= 768.0,
                        ))
                    })
                    .when(!similar_cards.is_empty(), |this| {
                        this.child(
                            div()
                                .v_flex()
                                .gap_3()
                                .child(section_title(self.tr("Похожие артисты", "Similar artists")))
                                .child(div().h_flex().gap_4().flex_wrap().children(similar_cards)),
                        )
                    })
            }
            DetailData::Playlist { playlist, tracks } => {
                let (detail_title_size, detail_title_line_height) =
                    canonical_detail_title_metrics(&playlist.title, compact_detail);
                let visible_tracks = self.filtered_detail_tracks(&tracks, cx);
                div()
                    .v_flex()
                    .w_full()
                    .relative()
                    .gap_8()
                    .px_4()
                    .py_6()
                    .when_some(detail_tint, |this, tint| {
                        this.child(detail_average_background(tint))
                    })
                    .child(
                        div()
                            .h_flex()
                            .gap_6()
                            .items_center()
                            .px_4()
                            .child(cover(
                                playlist.cover_url("400x400"),
                                detail_cover_size,
                                false,
                            ))
                            .child(
                                div()
                                    .v_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .gap_0()
                                    .child(
                                        div()
                                            .mb(px(10.))
                                            .text_sm()
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(self.tr("ПЛЕЙЛИСТ", "PLAYLIST")),
                                    )
                                    .child(
                                        div()
                                            .mb(px(8.))
                                            .text_size(px(detail_title_size))
                                            .line_height(px(detail_title_line_height))
                                            .whitespace_normal()
                                            .font_bold()
                                            .text_color(color_fg())
                                            .child(playlist.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .mb(px(32.))
                                            .text_sm()
                                            .line_height(px(20.))
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(format!(
                                                "{} · {}",
                                                playlist.owner,
                                                fmt_track_count(tracks.len())
                                            )),
                                    )
                                    .when(!playlist.description.is_empty(), |this| {
                                        this.child(muted(playlist.description.clone()))
                                    })
                                    .child(
                                        div()
                                            .h_flex()
                                            .flex_wrap()
                                            .gap_3()
                                            .items_center()
                                            .child(self.play_all_button(
                                                "play-playlist",
                                                tracks.clone(),
                                                cx,
                                            ))
                                            .child(
                                                div()
                                                    .h_flex()
                                                    .gap_1()
                                                    .items_center()
                                                    .child(
                                                        Input::new(&self.playlist_rename_input)
                                                            .w(px(190.))
                                                            .rounded_xl(),
                                                    )
                                                    .child(
                                                        Button::new("rename-playlist")
                                                            .ghost()
                                                            .label(
                                                                self.tr("Переименовать", "Rename"),
                                                            )
                                                            .on_click(cx.listener({
                                                                let playlist = playlist.clone();
                                                                move |this, _, _, cx| {
                                                                    this.rename_playlist(
                                                                        playlist.clone(),
                                                                        cx,
                                                                    )
                                                                }
                                                            })),
                                                    ),
                                            )
                                            .child(
                                                Button::new("export-playlist")
                                                    .ghost()
                                                    .icon(IconName::Share)
                                                    .label(self.tr(
                                                        "Экспорт JSON/CSV/TXT",
                                                        "Export JSON/CSV/TXT",
                                                    ))
                                                    .on_click(cx.listener({
                                                        let playlist = playlist.clone();
                                                        let tracks = tracks.clone();
                                                        move |this, _, _, cx| {
                                                            this.export_playlist(
                                                                playlist.clone(),
                                                                tracks.clone(),
                                                                cx,
                                                            )
                                                        }
                                                    })),
                                            )
                                            .child({
                                                let pinned = self
                                                    .pinned_playlists
                                                    .contains(&Self::playlist_key(&playlist));
                                                Button::new("pin-playlist")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(if pinned {
                                                        IconName::BookmarkCheck
                                                    } else {
                                                        IconName::Bookmark
                                                    })
                                                    .selected(pinned)
                                                    .on_click(cx.listener({
                                                        let playlist = playlist.clone();
                                                        move |this, _, _, cx| {
                                                            this.toggle_playlist_pin(
                                                                playlist.clone(),
                                                                cx,
                                                            )
                                                        }
                                                    }))
                                            })
                                            .child({
                                                let liked = self
                                                    .liked_playlist_keys
                                                    .contains(&(playlist.uid, playlist.kind))
                                                    || self.library.as_ref().is_some_and(
                                                        |library| {
                                                            library.playlists.iter().any(|item| {
                                                                item.kind == playlist.kind
                                                                    && item.uid == playlist.uid
                                                            })
                                                        },
                                                    );
                                                Button::new("like-playlist")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(Icon::new(IconName::Heart).text_color(
                                                        if liked {
                                                            color_accent_text()
                                                        } else {
                                                            color_muted()
                                                        },
                                                    ))
                                                    .on_click(cx.listener({
                                                        let uid = playlist.uid;
                                                        let kind = playlist.kind;
                                                        move |this, _, _, cx| {
                                                            this.like_object(
                                                                "playlist",
                                                                String::new(),
                                                                uid,
                                                                kind,
                                                                !liked,
                                                                cx,
                                                            )
                                                        }
                                                    }))
                                            })
                                            .child({
                                                let menu_playlist = playlist.clone();
                                                Button::new("playlist-header-menu")
                                                    .secondary()
                                                    .with_size(px(40.))
                                                    .rounded_full()
                                                    .icon(IconName::Ellipsis)
                                                    .accessibility_label(
                                                        self.tr("Контекстное меню", "Context menu"),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, event: &ClickEvent, _, cx| {
                                                            this.open_context_menu(
                                                                ContextMenuTarget::Playlist(
                                                                    menu_playlist.clone(),
                                                                ),
                                                                event.position(),
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                            })
                                            .when(
                                                self.current_track.is_some()
                                                    && self
                                                        .account
                                                        .as_ref()
                                                        .is_some_and(|a| a.uid == playlist.uid),
                                                |this| {
                                                    this.child(
                                                        Button::new("add-current-playlist")
                                                            .ghost()
                                                            .icon(IconName::Plus)
                                                            .label(self.tr(
                                                                "Добавить играющий",
                                                                "Add current track",
                                                            ))
                                                            .on_click(cx.listener({
                                                                let playlist = playlist.clone();
                                                                move |this, _, _, cx| {
                                                                    this.add_current_to_playlist(
                                                                        playlist.clone(),
                                                                        cx,
                                                                    )
                                                                }
                                                            })),
                                                    )
                                                },
                                            )
                                            .when(
                                                self.account
                                                    .as_ref()
                                                    .is_some_and(|a| a.uid == playlist.uid),
                                                |this| {
                                                    this.child(
                                                        Button::new("delete-playlist")
                                                            .danger()
                                                            .ghost()
                                                            .icon(IconName::Trash)
                                                            .label(self.tr("Удалить", "Delete"))
                                                            .on_click(cx.listener({
                                                                let kind = playlist.kind;
                                                                move |this, _, _, cx| {
                                                                    this.delete_playlist(kind, cx)
                                                                }
                                                            })),
                                                    )
                                                },
                                            ),
                                    )
                                    .when(
                                        self.account
                                            .as_ref()
                                            .is_some_and(|a| a.uid == playlist.uid),
                                        |this| {
                                            this.child(
                                                div()
                                                    .h_flex()
                                                    .flex_wrap()
                                                    .gap_2()
                                                    .items_center()
                                                    .child(
                                                        Input::new(&self.playlist_meta_input)
                                                            .w(px(210.))
                                                            .rounded_xl(),
                                                    )
                                                    .child(
                                                        Button::new("save-playlist-description")
                                                            .ghost()
                                                            .icon(IconName::Pencil)
                                                            .label(
                                                                self.tr("Описание", "Description"),
                                                            )
                                                            .on_click(cx.listener({
                                                                let playlist = playlist.clone();
                                                                move |this, _, window, cx| {
                                                                    this.set_playlist_description(
                                                                        playlist.clone(),
                                                                        window,
                                                                        cx,
                                                                    )
                                                                }
                                                            })),
                                                    )
                                                    .child({
                                                        let public =
                                                            playlist.visibility == "public";
                                                        Button::new("toggle-playlist-visibility")
                                                            .ghost()
                                                            .icon(if public {
                                                                IconName::Globe
                                                            } else {
                                                                IconName::Lock
                                                            })
                                                            .label(if public {
                                                                self.tr("Публичный", "Public")
                                                            } else {
                                                                self.tr("Приватный", "Private")
                                                            })
                                                            .selected(public)
                                                            .on_click(cx.listener({
                                                                let playlist = playlist.clone();
                                                                move |this, _, _, cx| {
                                                                    this.toggle_playlist_visibility(
                                                                        playlist.clone(),
                                                                        cx,
                                                                    )
                                                                }
                                                            }))
                                                    })
                                                    .child(
                                                        Input::new(&self.playlist_cover_input)
                                                            .w(px(210.))
                                                            .rounded_xl(),
                                                    )
                                                    .child(
                                                        Button::new("upload-playlist-cover")
                                                            .ghost()
                                                            .icon(IconName::Image)
                                                            .label(self.tr("Обложка", "Cover"))
                                                            .on_click(cx.listener({
                                                                let playlist = playlist.clone();
                                                                move |this, _, window, cx| {
                                                                    this.upload_playlist_cover(
                                                                        playlist.clone(),
                                                                        window,
                                                                        cx,
                                                                    )
                                                                }
                                                            })),
                                                    ),
                                            )
                                        },
                                    ),
                            ),
                    )
                    .child(self.render_detail_filter())
                    .child(
                        div()
                            .h(px(32.))
                            .when(!self.detail_selected.is_empty(), |this| {
                                this.child(
                                    div()
                                        .h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(muted(format!(
                                            "Выбрано в плейлисте: {}",
                                            self.detail_selected.len()
                                        )))
                                        .child(
                                            Button::new("playlist-remove-selected")
                                                .danger()
                                                .ghost()
                                                .icon(IconName::Trash)
                                                .label(
                                                    self.tr("Убрать выбранные", "Remove selected"),
                                                )
                                                .on_click(cx.listener({
                                                    let playlist = playlist.clone();
                                                    move |this, _, _, cx| {
                                                        this.remove_selected_playlist_tracks(
                                                            playlist.clone(),
                                                            cx,
                                                        )
                                                    }
                                                })),
                                        )
                                        .child(
                                            Button::new("playlist-clear-selected")
                                                .ghost()
                                                .label(self.tr("Снять выбор", "Clear selection"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.clear_detail_selection_deferred(cx)
                                                })),
                                        ),
                                )
                            }),
                    )
                    .child(if visible_tracks.is_empty() {
                        empty_state(
                            if tracks.is_empty() {
                                self.tr("Здесь пока нет треков", "No tracks here yet")
                            } else {
                                self.tr(
                                    "Ничего не найдено в этом списке",
                                    "Nothing found in this list",
                                )
                            },
                            self.tr(
                                "Измените или очистите фильтр над списком.",
                                "Change or clear the filter above the list.",
                            ),
                        )
                    } else if self.account.as_ref().is_some_and(|a| a.uid == playlist.uid) {
                        self.editable_track_list(&visible_tracks, playlist.clone(), cx)
                    } else {
                        self.track_list(&visible_tracks, cx)
                    })
            }
        }
    }

    fn render_now_playing(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(track) = self.current_track.clone() else {
            return div().v_flex().p_8().child(section_title(
                self.tr("Сейчас ничего не играет", "Nothing is playing"),
            ));
        };
        let lyrics = self.lyrics.clone().unwrap_or_default();
        let synced = lyrics.first().is_some_and(|line| line.time < 999_999.0);
        let active = if synced {
            lyrics
                .iter()
                .enumerate()
                .filter(|(_, line)| line.time <= self.lyrics_position() + 0.15)
                .map(|(index, _)| index)
                .next_back()
        } else {
            None
        };
        let lyric_rows: Vec<AnyElement> = lyrics
            .iter()
            .enumerate()
            .take(80)
            .map(|(index, line)| {
                let is_active = active == Some(index);
                let is_next = active.is_some_and(|active| index == active + 1);
                let lyric_size = (self.viewport_width * 0.025).max(32.0);
                let row = div()
                    .w(relative(0.8))
                    .text_size(px(if is_active {
                        lyric_size * 1.2
                    } else {
                        lyric_size
                    }))
                    .line_height(px(lyric_size * 1.25))
                    .text_center()
                    .font_weight(FontWeight::BOLD)
                    .text_color(if is_active {
                        color_fg()
                    } else if synced {
                        color_fg().opacity(if is_next { 0.3 } else { 0.1 })
                    } else {
                        color_muted()
                    });
                if is_active && !line.words.is_empty() {
                    row.h_flex()
                        .flex_wrap()
                        .children(line.words.iter().map(|word| {
                            div()
                                .text_color(if self.lyrics_position() + 0.06 >= word.time {
                                    color_yellow()
                                } else {
                                    color_accent_text().opacity(0.42)
                                })
                                .child(if word.text.is_empty() {
                                    " ".to_string()
                                } else {
                                    word.text.clone()
                                })
                        }))
                        .into_any_element()
                } else {
                    row.child(line.text.clone()).into_any_element()
                }
            })
            .collect();

        let compact_now_playing = self.viewport_width < 960.0;
        let short_now_playing = self.viewport_height < 560.0;
        let cover_size = if short_now_playing {
            240.0
        } else if self.viewport_width < 960.0 {
            336.0
        } else if self.viewport_width < 1060.0 {
            384.0
        } else {
            400.0
        };
        let additional_content_indent = if self.viewport_width < 1060.0 {
            20.0
        } else {
            44.0
        };
        let now_playing_additional = self.now_playing_sync_lyrics || self.now_playing_play_queue;
        let queue_panel = self
            .now_playing_play_queue
            .then(|| self.render_queue_embedded(cx));
        let root = if compact_now_playing {
            div().v_flex().w_full()
        } else {
            div().h_flex().size_full()
        };
        root.relative()
            .overflow_hidden()
            .bg(player_bar_background(self.cover_palette))
            .child(
                div()
                    .v_flex()
                    .when(!compact_now_playing && now_playing_additional, |this| {
                        this.w(relative(0.5))
                    })
                    .when(compact_now_playing || !now_playing_additional, |this| {
                        this.w_full()
                    })
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .when(short_now_playing, |this| this.gap_1())
                    .when(!short_now_playing, |this| this.gap_0())
                    .child(
                        div()
                            .relative()
                            .group("now-playing-poster")
                            .size(px(cover_size))
                            .child(cover(track.cover_url("600x600"), cover_size, false).shadow_lg())
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded(px(8.))
                                    .bg(color_black().opacity(0.42))
                                    .invisible()
                                    .group_hover("now-playing-poster", |style| style.visible())
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .h_flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .gap_3()
                                                    .child(
                                                        Button::new("now-playing-shuffle")
                                                            .ghost()
                                                            .icon(IconName::Shuffle)
                                                            .selected(self.shuffle)
                                                            .accessibility_label(
                                                                self.tr("Перемешать", "Shuffle"),
                                                            )
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.toggle_shuffle(cx)
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("now-playing-prev")
                                                            .ghost()
                                                            .icon(IconName::SkipBack)
                                                            .accessibility_label(self.tr(
                                                                "Предыдущий трек",
                                                                "Previous track",
                                                            ))
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.previous_track(cx)
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("now-playing-play")
                                                            .primary()
                                                            .large()
                                                            .accessibility_label(self.tr(
                                                                "Пауза или воспроизведение",
                                                                "Pause or play",
                                                            ))
                                                            .icon(
                                                                if self.paused || self.player_empty
                                                                {
                                                                    IconName::Play
                                                                } else {
                                                                    IconName::Pause
                                                                },
                                                            )
                                                            .loading(self.audio_loading)
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.toggle_play(cx)
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("now-playing-next")
                                                            .ghost()
                                                            .icon(IconName::SkipForward)
                                                            .accessibility_label(
                                                                self.tr(
                                                                    "Следующий трек",
                                                                    "Next track",
                                                                ),
                                                            )
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.next_track(true, cx)
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("now-playing-repeat")
                                                            .ghost()
                                                            .icon(IconName::Repeat)
                                                            .selected(
                                                                self.repeat != RepeatMode::Off,
                                                            )
                                                            .accessibility_label(
                                                                self.tr("Повтор", "Repeat"),
                                                            )
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.cycle_repeat(cx)
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div().absolute().left(px(16.)).bottom(px(16.)).child(
                                            Button::new("now-playing-more")
                                                .ghost()
                                                .icon(IconName::Ellipsis)
                                                .accessibility_label(
                                                    self.tr("Действия с треком", "Track actions"),
                                                )
                                                .on_click(cx.listener({
                                                    let track = track.clone();
                                                    move |this, event: &ClickEvent, _, cx| {
                                                        cx.stop_propagation();
                                                        this.open_current_track_context_menu(
                                                            track.clone(),
                                                            event.position(),
                                                            cx,
                                                        );
                                                    }
                                                })),
                                        ),
                                    )
                                    .child(
                                        div().absolute().right(px(16.)).top(px(16.)).child(
                                            Button::new("now-playing-queue")
                                                .ghost()
                                                .icon(IconName::ListMusic)
                                                .accessibility_label(self.tr("Очередь", "Queue"))
                                                .selected(self.now_playing_play_queue)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.now_playing_play_queue =
                                                        !this.now_playing_play_queue;
                                                    if this.now_playing_play_queue {
                                                        this.now_playing_sync_lyrics = false;
                                                    }
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .bottom(px(16.))
                                            .flex()
                                            .justify_center()
                                            .child(
                                                Button::new("now-playing-sync-lyrics")
                                                    .ghost()
                                                    .icon(IconName::MicVocal)
                                                    .selected(self.now_playing_sync_lyrics)
                                                    .accessibility_label(
                                                        self.tr(
                                                            "Синхронный текст",
                                                            "Synced lyrics",
                                                        ),
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.now_playing_sync_lyrics =
                                                            !this.now_playing_sync_lyrics;
                                                        if this.now_playing_sync_lyrics {
                                                            this.now_playing_play_queue = false;
                                                        }
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                    .child(
                                        div().absolute().right(px(16.)).bottom(px(16.)).child(
                                            Button::new("now-playing-like")
                                                .ghost()
                                                .icon(IconName::Heart)
                                                .selected(self.liked_ids.contains(&track.id))
                                                .accessibility_label(self.tr("Лайк", "Like"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.toggle_like_current(cx)
                                                })),
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .v_flex()
                            .w(px(cover_size))
                            .pt_6()
                            .pb_3()
                            .gap_0()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .line_height(px(24.))
                                    .font_medium()
                                    .text_center()
                                    .text_color(color_fg())
                                    .child(track.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .line_height(px(24.))
                                    .font_medium()
                                    .text_center()
                                    .text_color(color_muted())
                                    .child(track.artist_line()),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .w(px(cover_size))
                            .pt_1()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(color_dim())
                                    .child(fmt_secs(self.position)),
                            )
                            .child(div().flex_1().child(Slider::new(&self.seek_slider)))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(color_dim())
                                    .child(fmt_secs(self.duration)),
                            ),
                    )
                    .when(track.remember_position, |this| {
                        let marks = self.bookmarks.get(&track.id).cloned().unwrap_or_default();
                        this.child(
                            div()
                                .v_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .h_flex()
                                        .gap_2()
                                        .child(
                                            Button::new("seek-back-15-book")
                                                .ghost()
                                                .label(self.tr("−15 сек", "−15 sec"))
                                                .on_click(
                                                    cx.listener(|this, _, _, _| {
                                                        this.seek_by(-15.0)
                                                    }),
                                                ),
                                        )
                                        .child(
                                            Button::new("bookmark-add")
                                                .primary()
                                                .label(self.tr("+ закладка", "+ bookmark"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.add_bookmark_here(cx)
                                                })),
                                        )
                                        .child(
                                            Button::new("seek-forward-15-book")
                                                .ghost()
                                                .label(self.tr("+15 сек", "+15 sec"))
                                                .on_click(
                                                    cx.listener(|this, _, _, _| this.seek_by(15.0)),
                                                ),
                                        ),
                                )
                                .when(!marks.is_empty(), |this| {
                                    this.child(
                                        div()
                                            .h_flex()
                                            .gap_1()
                                            .flex_wrap()
                                            .justify_center()
                                            .children(marks.into_iter().take(6).map(|position| {
                                                div()
                                                    .id(format!("bookmark-{}", position as u64))
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_full()
                                                    .bg(color_panel2())
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(color_accent_text())
                                                    .child(fmt_secs(position))
                                                    .on_click(cx.listener(move |this, _, _, _| {
                                                        this.player.seek(position)
                                                    }))
                                            })),
                                    )
                                }),
                        )
                    }),
            )
            .child(
                div().absolute().top(px(36.)).right(px(36.)).child(
                    Button::new("now-playing-close")
                        .ghost()
                        .icon(IconName::ChevronDown)
                        .accessibility_label(self.tr("Закрыть", "Close"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page = this.return_page;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div()
                    .v_flex()
                    .when(!compact_now_playing && now_playing_additional, |this| {
                        this.w(relative(0.5))
                            .h_full()
                            .ml(-px(additional_content_indent))
                    })
                    .when(!now_playing_additional, |this| {
                        this.w(px(0.)).h(px(0.)).invisible()
                    })
                    .when(compact_now_playing, |this| this.w_full().max_h(px(560.)))
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .flex_shrink_0()
                    .when(self.now_playing_play_queue, |this| {
                        this.pt(px(self.viewport_height * 0.09))
                    })
                    .pb(px(self.viewport_height * 0.09))
                    .when_some(queue_panel, |this, panel| this.child(panel))
                    .when(
                        !self.now_playing_play_queue && self.lyrics_loading,
                        |this| this.child(muted("Загружаю синхронный текст…")),
                    )
                    .when(
                        !self.now_playing_play_queue
                            && !self.lyrics_loading
                            && lyric_rows.is_empty(),
                        |this| this.child(muted("Для этого трека текст не найден")),
                    )
                    .when(
                        !self.now_playing_play_queue && !lyric_rows.is_empty(),
                        |this| {
                            this.child(
                                div()
                                    .v_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(32.))
                                    .pt(px(self.viewport_height * 0.4))
                                    .pb(px(self.viewport_height * 0.41))
                                    .children(lyric_rows),
                            )
                        },
                    ),
            )
    }

    fn render_queue(&mut self, cx: &mut Context<Self>) -> Div {
        self.render_queue_impl(cx, false)
    }

    fn render_queue_embedded(&mut self, cx: &mut Context<Self>) -> Div {
        self.render_queue_impl(cx, true)
    }

    fn render_queue_impl(&mut self, cx: &mut Context<Self>, embedded: bool) -> Div {
        let queue = self.queue.clone();
        let dense_height = self.viewport_height < 620.0;
        let tint = self
            .cover_palette
            .unwrap_or_else(|| player_bar_background(None));
        let mut content = div().v_flex().w_full();
        if embedded {
            let scroll_inset = (self.viewport_height * 0.5 - self.viewport_height * 0.09 - 255.0)
                .max(self.viewport_height * 0.09);
            content = content.pt(px(scroll_inset)).pb(px(scroll_inset));
        } else {
            content = content
                .min_h(px((self.viewport_height - 164.0).max(420.0)))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(
                        tint.opacity(if self.current_track.is_some() {
                            0.28
                        } else {
                            0.0
                        }),
                        0.,
                    ),
                    linear_color_stop(color_black().opacity(0.0), 0.44),
                ))
                .px_2()
                .when(dense_height, |this| this.py_3())
                .when(!dense_height, |this| this.py_4());
        }

        if queue.is_empty() {
            return content.child(
                div()
                    .flex_1()
                    .min_h(px(if dense_height { 220.0 } else { 420.0 }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        empty_state(
                            self.tr("Очередь пуста", "Queue is empty"),
                            self.tr(
                                "Запустите трек, станцию или Волну — следующие композиции появятся здесь. Через правый клик можно добавлять треки следующими или в конец очереди.",
                                "Start a track, station, or Wave — upcoming songs will appear here. Use right-click to queue tracks next or last.",
                            ),
                        )
                        .items_center()
                        .text_center()
                        .max_w(px(640.)),
                    ),
            );
        }

        if !self.queue_selected.is_empty() {
            content = content.child(
                div()
                    .h_flex()
                    .h(px(32.))
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .items_center()
                    .child(muted(format!("Выбрано: {}", self.queue_selected.len())))
                    .child(
                        Button::new("queue-remove-selected")
                            .danger()
                            .ghost()
                            .icon(IconName::Trash)
                            .label(self.tr("Убрать выбранные", "Remove selected"))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.remove_selected_queue_tracks(cx)),
                            ),
                    )
                    .child(
                        Button::new("queue-clear-selected")
                            .ghost()
                            .label(self.tr("Снять выбор", "Clear selection"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_queue_selection_deferred(cx)
                            })),
                    ),
            );
        }

        let current_index = self
            .queue_index
            .unwrap_or(0)
            .min(queue.len().saturating_sub(1));
        let shared_tracks = Arc::new(queue.clone());
        let wave = self.queue_is_wave;
        let before_rows: Vec<AnyElement> = queue
            .iter()
            .take(current_index)
            .cloned()
            .enumerate()
            .map(|(index, track)| self.queue_track_row(track, index, &shared_tracks, wave, cx))
            .collect();
        let after_rows: Vec<AnyElement> = queue
            .iter()
            .enumerate()
            .skip(current_index + 1)
            .map(|(index, track)| {
                self.queue_track_row(track.clone(), index, &shared_tracks, wave, cx)
            })
            .collect();

        if !before_rows.is_empty() {
            content = content.child(div().v_flex().w_full().pb(px(20.)).children(before_rows));
        }

        if let Some(track) = queue.get(current_index).cloned() {
            let current_row = self.queue_track_row(track, current_index, &shared_tracks, wave, cx);
            content = content.child(
                div()
                    .v_flex()
                    .w_full()
                    .min_h(px(126.))
                    .child(
                        div()
                            .v_flex()
                            .w_full()
                            .px_2()
                            .pb_1()
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .line_height(px(26.))
                                    .font_bold()
                                    .text_color(color_fg())
                                    .child(self.tr("Сейчас играет", "Playing now")),
                            )
                            .when(self.shuffle, |this| {
                                this.child(
                                    div()
                                        .text_sm()
                                        .text_color(color_muted())
                                        .child(self.tr("В случайном порядке", "Shuffle")),
                                )
                            }),
                    )
                    .child(current_row),
            );
        }

        if !after_rows.is_empty() || wave {
            let vibe_cover = self
                .current_track
                .as_ref()
                .map(|track| track.cover_url("100x100"))
                .unwrap_or_default();
            let mut after = div()
                .v_flex()
                .w_full()
                .min_h(px((self.viewport_height * 0.59).max(280.0)))
                .child(
                    div()
                        .px_2()
                        .pt(px(32.))
                        .pb_1()
                        .text_sm()
                        .text_color(color_muted())
                        .child(self.tr("Далее в очереди", "Queuing")),
                )
                .children(after_rows);
            if wave {
                after = after.child(
                    div()
                        .id("queue-vibe-block")
                        .h_flex()
                        .w_full()
                        .items_center()
                        .gap_2()
                        .px(px(20.))
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|this| this.bg(color_fg().opacity(0.055)))
                        .child(if vibe_cover.is_empty() {
                            div()
                                .size_10()
                                .rounded_full()
                                .bg(color_yellow().opacity(0.18))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(IconName::AudioWaveform)
                                        .small()
                                        .text_color(color_yellow()),
                                )
                                .into_any_element()
                        } else {
                            cover(vibe_cover, 40.0, true).into_any_element()
                        })
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(color_fg())
                                .child(self.tr("Моя волна", "My Vibe")),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.next_track(true, cx))),
                );
            }
            content = content.child(after);
        }

        content
    }

    fn render_lyrics(&mut self, cx: &mut Context<Self>) -> Div {
        let track = self.current_track.clone();
        div()
            .v_flex()
            .w_full()
            .gap_4()
            .p_6()
            .child(section_title(self.tr("Текст песни", "Lyrics")))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .flex_wrap()
                    .items_center()
                    .child(muted(format!(
                        "Сдвиг синхронизации: {:+.1} с",
                        self.current_track
                            .as_ref()
                            .and_then(|track| self.lyrics_offsets.get(&track.id).copied())
                            .unwrap_or(0.0)
                    )))
                    .child(
                        Button::new("lyrics-offset-minus")
                            .ghost()
                            .xsmall()
                            .label(self.tr("−0.5 с", "−0.5 s"))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.adjust_lyrics_offset(-0.5, cx)),
                            ),
                    )
                    .child(
                        Button::new("lyrics-offset-plus")
                            .ghost()
                            .xsmall()
                            .label(self.tr("+0.5 с", "+0.5 s"))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.adjust_lyrics_offset(0.5, cx)),
                            ),
                    )
                    .child({
                        let button = Button::new("lyrics-word-sync-toggle")
                            .ghost()
                            .xsmall()
                            .label(if self.word_synced_lyrics {
                                "Точные слова: вкл"
                            } else {
                                "Точные слова"
                            })
                            .on_click(
                                cx.listener(|this, _, _, cx| this.toggle_word_synced_lyrics(cx)),
                            );
                        if self.word_synced_lyrics {
                            button.primary()
                        } else {
                            button
                        }
                    })
                    .child({
                        let button = Button::new("lyrics-large-toggle")
                            .ghost()
                            .xsmall()
                            .label(if self.lyrics_large_mode {
                                "Крупный текст: вкл"
                            } else {
                                "Крупный текст"
                            })
                            .on_click(
                                cx.listener(|this, _, _, cx| this.toggle_lyrics_large_mode(cx)),
                            );
                        if self.lyrics_large_mode {
                            button.primary()
                        } else {
                            button
                        }
                    }),
            )
            .when_some(track, |this, track| {
                this.child(muted(format!("{} — {}", track.artist_line(), track.title)))
            })
            .when(self.lyrics_loading, |this| {
                this.child(self.tr("Загружаю текст…", "Loading lyrics…"))
            })
            .when_some(
                self.lyrics.clone().filter(|lyrics| !lyrics.is_empty()),
                |this, lyrics| {
                    let synced = lyrics.first().is_some_and(|line| line.time < 999_999.0);
                    let active = if synced {
                        lyrics
                            .iter()
                            .enumerate()
                            .filter(|(_, line)| line.time <= self.lyrics_position() + 0.15)
                            .map(|(index, _)| index)
                            .next_back()
                    } else {
                        None
                    };
                    let karaoke = synced
                        .then(|| wave_lyric_window(&lyrics, self.lyrics_position()))
                        .flatten();
                    this.when_some(karaoke, |this, window| {
                        this.child(
                            div()
                                .v_flex()
                                .items_center()
                                .gap_2()
                                .w_full()
                                .py_4()
                                .px_5()
                                .rounded_3xl()
                                .bg(color_black().opacity(0.32))
                                .border_1()
                                .border_color(color_fg().opacity(0.06))
                                .children(window.before.last().cloned().map(|line| {
                                    div()
                                        .text_center()
                                        .text_color(color_fg().opacity(0.36))
                                        .child(line)
                                }))
                                .child(
                                    div()
                                        .text_center()
                                        .whitespace_normal()
                                        .text_size(px(if self.lyrics_large_mode {
                                            46.
                                        } else {
                                            34.
                                        }))
                                        .line_height(px(if self.lyrics_large_mode {
                                            54.
                                        } else {
                                            40.
                                        }))
                                        .font_bold()
                                        .text_color(color_accent_text())
                                        .child(karaoke_word_row(
                                            window.current.clone(),
                                            window.current_exact_words.clone(),
                                            window.line_progress,
                                            if self.lyrics_large_mode { 46. } else { 34. },
                                        )),
                                )
                                .children(window.after.first().cloned().map(|line| {
                                    div()
                                        .text_center()
                                        .text_color(color_fg().opacity(0.58))
                                        .child(line)
                                }))
                                .child(muted(
                                    "Концертный режим: активная строка следует за музыкой",
                                )),
                        )
                    })
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .children(lyrics.iter().enumerate().map(|(index, line)| {
                                let is_active = active == Some(index);
                                let row = div()
                                    .text_size(px(if self.lyrics_large_mode { 21. } else { 16. }))
                                    .line_height(px(if self.lyrics_large_mode { 31. } else { 24. }))
                                    .text_color(if is_active {
                                        color_accent_text()
                                    } else if synced && line.time > self.lyrics_position() {
                                        color_dim()
                                    } else {
                                        color_fg()
                                    })
                                    .font_weight(if is_active {
                                        gpui_kit::FontWeight::SEMIBOLD
                                    } else {
                                        gpui_kit::FontWeight::NORMAL
                                    });
                                if is_active && !line.words.is_empty() {
                                    row.h_flex().flex_wrap().children(line.words.iter().map(
                                        |word| {
                                            div()
                                                .text_color(
                                                    if self.lyrics_position() + 0.06 >= word.time {
                                                        color_yellow()
                                                    } else {
                                                        color_accent_text().opacity(0.42)
                                                    },
                                                )
                                                .child(if word.text.is_empty() {
                                                    " ".to_string()
                                                } else {
                                                    word.text.clone()
                                                })
                                        },
                                    ))
                                } else {
                                    row.child(if line.text.is_empty() {
                                        " ".to_string()
                                    } else {
                                        line.text.clone()
                                    })
                                }
                            })),
                    )
                },
            )
            .when(
                !self.lyrics_loading && self.lyrics.as_ref().is_none_or(|lyrics| lyrics.is_empty()),
                |this| this.child(muted("Текст не найден или ещё не запрошен")),
            )
    }

    fn render_settings(&mut self, cx: &mut Context<Self>) -> Div {
        let body = self.render_settings_body(cx);
        div()
            .v_flex()
            .size_full()
            .child(
                div()
                    .h(px(80.))
                    .w_full()
                    .when(self.viewport_width < 768.0, |this| this.px_4())
                    .when(self.viewport_width >= 768.0, |this| this.px_6())
                    .flex()
                    .items_center()
                    .child(page_title(self.tr("Настройки", "Settings"))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .id("settings-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .w_full()
                                .when(self.viewport_width < 768.0, |this| this.px_4())
                                .when(self.viewport_width >= 768.0, |this| this.px_6())
                                .pt_4()
                                .child(body),
                        ),
                ),
            )
    }

    fn render_settings_body(&mut self, cx: &mut Context<Self>) -> Div {
        let effective_animation = match self.effective_animation_quality() {
            AnimationQuality::Full => "полные",
            AnimationQuality::Balanced => "сбалансированные",
            AnimationQuality::Minimal => "минимальные",
            AnimationQuality::Eco => "экономные",
            AnimationQuality::Auto => "авто",
        };
        let cache_sizes_label = if self.cache_sizes_loading {
            "Обложки … · Волна … · аудио не сохраняется на диск".to_string()
        } else {
            format!(
                "Обложки {:.1} МиБ · Волна {:.1} МиБ · аудио не сохраняется на диск",
                self.cover_cache_mb, self.wave_cache_mb
            )
        };
        div()
            .v_flex()
            .w_full()
            .max_w(px(482.))
            .pb_8()
            .gap_8()
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Язык интерфейса", "Interface language")))
                    .child(settings_item_description(self.tr("Навигация, команды, onboarding, основные настройки, контекстные меню, tray и подсказки переведены; часть detail-страниц, серверные данные и технические сообщения остаются на русском.", "Navigation, commands, onboarding, core settings, context menus, tray and hints are translated; some detail pages, server data and technical messages remain in Russian.")))
                    .child(
                        div().h_flex().gap_2().children(
                            [
                                (InterfaceLanguage::Russian, "lang-ru", "Русский"),
                                (InterfaceLanguage::English, "lang-en", "English"),
                                (InterfaceLanguage::Kazakh, "lang-kk", "Қазақша"),
                                (InterfaceLanguage::Uzbek, "lang-uz", "O‘zbekcha"),
                            ]
                            .into_iter()
                            .map(|(language, id, label)| {
                                let active = self.interface_language == language;
                                let button = Button::new(id).label(label).on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.set_interface_language(language, window, cx);
                                    },
                                ));
                                button.ghost().selected(active)
                            }),
                        ),
                    )
            )
            .child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(settings_item_title(self.tr("Порядок боковой панели", "Sidebar order")))
                    .child(settings_item_description(self.tr("Стрелки меняют порядок основных разделов; настройка сохраняется локально.", "Arrows reorder the main sections; this setting is stored locally.")))
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .children(normalized_sidebar_order(&self.sidebar_order).into_iter().enumerate().map(|(index, key)| {
                                let label: String = match key.as_str() {
                                    "search" => self.tr("Поиск", "Search").into(),
                                    "wave" => self.tr("Моя волна", "My Vibe").into(),
                                    "stations" => self.tr("Станции", "Stations").into(),
                                    "home" => self.tr("Для вас и Тренды", "For you and Trends").into(),
                                    "library" => self.tr("Коллекция", "Collection").into(),
                                    "chart" => self.tr("Чарт", "Chart").into(),
                                    "settings" => self.tr("Настройки", "Settings").into(),
                                    _ => key.clone(),
                                };
                                let key: &'static str = match key.as_str() {
                                    "search" => "search",
                                    "wave" => "wave",
                                    "stations" => "stations",
                                    "home" => "home",
                                    "library" => "library",
                                    "chart" => "chart",
                                    _ => "settings",
                                };
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(150.)).text_sm().text_color(color_fg()).child(label))
                                    .child(
                                        Button::new(format!("sidebar-up-{key}"))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::ChevronUp)
                                            .accessibility_label(self.tr("Раздел выше", "Section up"))
                                            .disabled(index == 0)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.move_sidebar_item(key, -1, cx)
                                            })),
                                    )
                                    .child(
                                        Button::new(format!("sidebar-down-{key}"))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::ChevronDown)
                                            .accessibility_label(self.tr("Раздел ниже", "Section down"))
                                            .disabled(index + 1 == normalized_sidebar_order(&self.sidebar_order).len())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.move_sidebar_item(key, 1, cx)
                                            })),
                                    )
                                    .into_any_element()
                            })),
                    ),
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Интерфейс", "Interface")))
                    .child(settings_item_description(self.tr("Компактные режимы убирают лишние обложки и вторую строку, чтобы в окне помещалось больше музыки.", "Compact modes remove extra covers and secondary lines so more music fits on screen.")))
                    .child(
                        div()
                            .v_flex()
                            .gap_4()
                            .child(settings_toggle_row(
                                self.tr("Светлая тема", "Light theme"),
                                None,
                                canonical_switch("light-theme-toggle", self.light_theme).on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.light_theme = !this.light_theme;
                                        LIGHT_THEME.store(this.light_theme, Ordering::Relaxed);
                                        Self::apply_component_theme(window, cx, this.light_theme);
                                        this.persist_settings();
                                        cx.notify();
                                    },
                                )),
                            ))
                            .child(settings_toggle_row(
                                self.tr("Компактная панель", "Compact sidebar"),
                                None,
                                canonical_switch("compact-sidebar-toggle", self.compact_sidebar).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.compact_sidebar = !this.compact_sidebar;
                                        this.persist_settings();
                                        cx.notify();
                                    },
                                )),
                            ))
                            .child(settings_toggle_row(
                                self.tr("Компактные треки", "Compact tracks"),
                                None,
                                canonical_switch("compact-tracklist-toggle", self.compact_tracklist).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.compact_tracklist = !this.compact_tracklist;
                                        this.persist_settings();
                                        cx.notify();
                                    },
                                )),
                            ))
                            .child(settings_toggle_row(
                                self.tr("Подсказки клавиш", "Shortcut hints"),
                                None,
                                canonical_switch("shortcut-hints-toggle", self.shortcut_hints).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.shortcut_hints = !this.shortcut_hints;
                                        this.persist_settings();
                                        cx.notify();
                                    },
                                )),
                            ))
                            .child(settings_toggle_row(
                                self.tr("Волна в плеере", "Player waveform"),
                                None,
                                canonical_switch(
                                    "player-waveform-toggle",
                                    self.player_bar_visual == PlayerBarVisual::Waveform,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.player_bar_visual = match this.player_bar_visual {
                                        PlayerBarVisual::Waveform => PlayerBarVisual::Off,
                                        PlayerBarVisual::Off => PlayerBarVisual::Waveform,
                                    };
                                    this.persist_settings();
                                    cx.notify();
                                })),
                            )),

                    )
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Настройки звука", "Sound settings")))
                    .child(settings_item_description(self.tr("Оптимальное использует сбалансированный поток; Превосходное — FLAC/FLAC-MP4, когда Яндекс его отдаёт.", "Balanced uses the balanced stream; Superb uses FLAC/FLAC-MP4 when Yandex provides it.")))
                    .child(
                        div().h_flex().gap_2()
                            .child({
                                let button = Button::new("quality-lossless").label(self.tr("Превосходное", "Superb")).on_click(cx.listener(|this, _, _, cx| { this.lossless = true; this.efficient = false; this.persist_settings(); cx.notify(); }));
                                button.ghost().selected(self.lossless)
                            })
                            .child({
                                let button = Button::new("quality-hq").label(self.tr("Оптимальное", "Balanced")).on_click(cx.listener(|this, _, _, cx| { this.lossless = false; this.efficient = false; this.persist_settings(); cx.notify(); }));
                                button.ghost().selected(!self.lossless && !self.efficient)
                            })
                            .child({
                                let button = Button::new("quality-efficient").label(self.tr("Экономичное", "Efficient")).on_click(cx.listener(|this, _, _, cx| { this.lossless = false; this.efficient = true; this.persist_settings(); cx.notify(); }));
                                button.ghost().selected(self.efficient)
                            })
                    )
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Анимации", "Animations")))
                    .child(settings_item_description(format!("{} {effective_animation}.", self.tr("Авто использует плавную сцену на GPU и статичный фон при программном рендеринге. Баланс — до 30 fps, Минимум — приглушённое движение до 6 fps для работы, Полные — до 60 fps, Эконом — без движения. На паузе Волна всегда статична. Сейчас:", "Auto uses a smooth scene on GPU and a static background with software rendering. Balanced — up to 30 fps, Minimal — subdued motion up to 6 fps for work, Full — up to 60 fps, Eco — no motion. Wave is always static while paused. Current:"))))
                    .child(
                        div().h_flex().gap_2().flex_wrap().children(
                            [
                                (AnimationQuality::Auto, "anim-auto", self.tr("Авто", "Auto")),
                                (AnimationQuality::Full, "anim-full", self.tr("Полные", "Full")),
                                (AnimationQuality::Balanced, "anim-balanced", self.tr("Баланс", "Balanced")),
                                (AnimationQuality::Minimal, "anim-minimal", self.tr("Минимум", "Minimal")),
                                (AnimationQuality::Eco, "anim-eco", self.tr("Эконом", "Eco")),
                            ]
                            .into_iter()
                            .map(|(quality, id, label)| {
                                let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_animation_quality(quality, cx);
                                }));
                                button.ghost().selected(self.animation_quality == quality)
                            }),
                        )
                    )
                    .child(settings_item_description(self.tr("Режимы визуала меняют и vapor-ауру, и фон: Vapor — базовый мягкий пар, Neon — шире и спокойнее, Cinema — компактнее и контрастнее, Mist — широкий медленный туман, Halo — собранное яркое кольцо. Реакция зависит от баса, середины, верхов и onset-пульса.", "Visual modes change both the vapor aura and background: Vapor — baseline soft vapor, Neon — wider and calmer, Cinema — more compact and contrasty, Mist — wide slow fog, Halo — a concentrated bright ring. Reaction depends on bass, mids, highs and the onset pulse.")))
                    .child(
                        div().h_flex().gap_2().flex_wrap().children(
                            [
                                (AnimationStyle::Nebula, "style-nebula", "Vapor"),
                                (AnimationStyle::Aurora, "style-aurora", "Neon"),
                                (AnimationStyle::Comet, "style-comet", "Cinema"),
                                (AnimationStyle::Mist, "style-mist", "Mist"),
                                (AnimationStyle::Halo, "style-halo", "Halo"),
                            ]
                            .into_iter()
                            .map(|(style, id, label)| {
                                let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                    this.animation_style = style;
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                button.ghost().selected(self.animation_style == style)
                            }),
                        )
                    )
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Воспроизведение", "Playback")))
                    .child(settings_item_description(format!("{}: {:.2}x · {}", self.tr("Скорость", "Speed"), self.playback_speed, self.sleep_timer_label())))
                    .child(
                        div().h_flex().gap_2().flex_wrap().children(
                            [(0.75, "speed-075", "0.75x"), (1.0, "speed-100", "1x"), (1.25, "speed-125", "1.25x"), (1.5, "speed-150", "1.5x"), (2.0, "speed-200", "2x")]
                                .into_iter()
                                .map(|(speed, id, label)| {
                                    let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| this.set_playback_speed(speed, cx)));
                                    button.ghost().selected((self.playback_speed - speed).abs() < 0.01)
                                }),
                        )
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_2()
                            .child(div().text_sm().text_color(color_dim()).child(self.tr("Эквалайзер", "Equalizer")))
                            .child(
                                div().h_flex().gap_2().flex_wrap().children(
                                    EqPreset::CANONICAL
                                        .into_iter()
                                        .enumerate()
                                        .map(|(index, preset)| {
                                            let button = Button::new(format!("eq-preset-{index}"))
                                                .label(self.eq_preset_label(preset))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.set_eq_preset(preset, window, cx)
                                                }));
                                            button.ghost().selected(self.eq_preset == preset)
                                        }),
                                )
                            )
                    )
                    .child(
                        settings_toggle_row(
                            self.tr("Плавный переход", "Crossfade"),
                            Some(self.tr("короткое overlap-смешивание при смене треков", "short overlap when tracks change").into()),
                            canonical_switch("crossfade-toggle", self.crossfade_enabled).on_click(cx.listener(
                                |this, _, _, cx| {
                                    let enabled = !this.crossfade_enabled;
                                    this.set_crossfade_enabled(enabled, cx)
                                },
                            )),
                        ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .flex_wrap()
                            .items_center()
                            .child(div().text_sm().text_color(color_dim()).child(self.tr("Длительность crossfade", "Crossfade duration")))
                            .children([(0.7, "crossfade-07", "0.7с"), (1.5, "crossfade-15", "1.5с"), (3.0, "crossfade-30", "3с"), (6.0, "crossfade-60", "6с")]
                                .into_iter()
                                .map(|(seconds, id, label)| {
                                    let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_crossfade_seconds(seconds, cx)
                                    }));
                                    button.ghost().selected((self.crossfade_seconds - seconds).abs() < 0.05 && self.crossfade_enabled)
                                }),
                            )
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .flex_wrap()
                            .items_center()
                            .child(div().text_sm().text_color(color_dim()).child(self.tr("Prefetch аудио", "Audio prefetch")))
                            .children([
                                (PrefetchMode::Off, "prefetch-off", self.tr("Выкл", "Off")),
                                (PrefetchMode::Balanced, "prefetch-balanced", self.tr("Баланс", "Balanced")),
                                (PrefetchMode::Eager, "prefetch-eager", self.tr("Быстрый", "Eager")),
                            ]
                                .into_iter()
                                .map(|(mode, id, label)| {
                                    let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_prefetch_mode(mode, cx)
                                    }));
                                    button.ghost().selected(self.prefetch_mode == mode)
                                }),
                            )
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .flex_wrap()
                            .items_center()
                            .child(div().text_sm().text_color(color_dim()).child(self.tr("Интенсивность фона Волны", "Wave background intensity")))
                            .children([(0.6, "bg-intensity-60", "60%"), (1.0, "bg-intensity-100", "100%"), (1.3, "bg-intensity-130", "130%")]
                                .into_iter()
                                .map(|(intensity, id, label)| {
                                    let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_background_intensity(intensity, cx)
                                    }));
                                    button.ghost().selected((self.background_intensity - intensity).abs() < 0.04)
                                }),
                            )
                    )
                    .child(
                        settings_toggle_row(
                            self.tr("Уведомления смены трека", "Track change notifications"),
                            Some(self.tr("native notification при переходе на новый трек", "native notification when a new track starts").into()),
                            canonical_switch("track-notifications-toggle", self.track_notifications).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.track_notifications = !this.track_notifications;
                                    this.persist_settings();
                                    cx.notify();
                                },
                            )),
                        ),
                    )
                    .child(
                        settings_toggle_row(
                            self.tr("Точная подсветка слов", "Precise word lyrics"),
                            Some(self.tr(
                                "opt-in LRCLIB: отправляет название, исполнителя, альбом и длительность трека",
                                "opt-in LRCLIB: sends track title, artist, album and duration",
                            ).into()),
                            canonical_switch("word-sync-toggle", self.word_synced_lyrics).on_click(cx.listener(
                                |this, _, _, cx| this.toggle_word_synced_lyrics(cx),
                            )),
                        ),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_2()
                            .child(div().text_sm().text_color(color_dim()).child(self.tr("Аудиоустройство", "Audio output")))
                            .child(
                                div()
                                    .h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child({
                                        let button = Button::new("output-default")
                                            .label(self.tr("Системное", "System default"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_output_device(None, cx)
                                            }));
                                        button.ghost().selected(self.output_device.is_none())
                                    })
                                    .children(self.output_devices.clone().into_iter().take(4).map(|(name, is_default)| {
                                        let selected = self.output_device.as_deref() == Some(name.as_str());
                                        let button = Button::new(format!("output-{}", name.replace(' ', "-")))
                                            .label(if is_default {
                                                format!("{} (по умолчанию)", compact_device_label(&name))
                                            } else {
                                                compact_device_label(&name)
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_output_device(Some(name.clone()), cx)
                                            }));
                                        button.ghost().selected(selected)
                                    })),
                            )
                            .child(settings_item_description(self.tr("При выборе текущий трек перезапускается с той же позиции. Если устройство пропадает во время воспроизведения, плеер сначала сам пробует fallback на другое доступное устройство.", "When selected, the current track restarts from the same position. If the device disappears during playback, the player first tries to fall back to another available device."))),
                    )
                    .child(
                        div().h_flex().gap_2().flex_wrap()
                            .child(Button::new("sleep-off").label(self.tr("Без таймера", "No timer")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(None, cx))))
                            .child(Button::new("sleep-15").label(self.tr("15 мин", "15 min")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(Some(15), cx))))
                            .child(Button::new("sleep-30").label(self.tr("30 мин", "30 min")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(Some(30), cx))))
                            .child(Button::new("sleep-60").label(self.tr("60 мин", "60 min")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(Some(60), cx))))
                            .child({
                                let button = Button::new("sleep-track").label(self.tr("После трека", "After track")).on_click(cx.listener(|this, _, _, cx| {
                                    this.sleep_timer = Some(SleepTimer::EndOfTrack);
                                    this.sleep_fade_active = false;
                                    this.player.cancel_sleep_fade();
                                    cx.notify();
                                }));
                                button.ghost().selected(self.sleep_timer == Some(SleepTimer::EndOfTrack))
                            })
                    )
                    .child(settings_item_description(self.tr("За последние 15 секунд громкость плавно уходит в ноль; режим «После трека» специально отключает crossfade-переход на следующий трек.", "During the final 15 seconds the volume fades smoothly to zero; “After track” mode intentionally disables the crossfade transition to the next track.")))
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Хранение и приватность", "Storage and privacy")))
                    .child(settings_item_description(cache_sizes_label))
                    .child(
                        div().h_flex().gap_2().flex_wrap()
                            .child(Button::new("open-cache-folder").ghost().label(self.tr("Открыть папку кеша", "Open cache folder")).on_click(cx.listener(|_, _, _, _| {
                                let _ = open::that(cache_dir());
                            })))
                            .child(Button::new("clear-visual-cache").ghost().label(self.tr("Очистить обложки", "Clear covers")).on_click(cx.listener(|this, _, _, cx| this.clear_visual_cache(cx))))
                            .child(Button::new("clear-local-activity").danger().label(self.tr("Очистить историю", "Clear history")).on_click(cx.listener(|this, _, _, cx| this.clear_local_activity(cx)))),
                    )
                    .child(settings_item_description(self.tr("Очистка не трогает токен, настройки, закладки и прогресс глав; аудиофайлы не удаляются, потому что клиент их не сохраняет.", "Clearing does not touch the token, settings, bookmarks or chapter progress; no audio files are removed because the client never saves them.")))
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Обновления", "Updates")))
                    .child(settings_item_description(self.update_status_text()))
                    .child(
                        div()
                            .v_flex()
                            .gap_4()
                            .child(settings_toggle_row(
                                self.tr("Автообновление", "Auto-update"),
                                None,
                                canonical_switch("auto-update-toggle", self.auto_update).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.auto_update = !this.auto_update;
                                        this.persist_settings();
                                        if this.auto_update {
                                            this.start_update_check(cx);
                                        } else {
                                            cx.notify();
                                        }
                                    },
                                )),
                            ))
                            .child(
                                div().h_flex().gap_2()
                                    .child(Button::new("check-updates").ghost().label(self.tr("Проверить", "Check")).on_click(cx.listener(|this, _, _, cx| this.start_update_check(cx))))
                                    .when(matches!(&self.update_status, UpdateEvent::Installed { .. }), |this| {
                                        this.child(Button::new("restart-after-update").primary().label(self.tr("Перезапустить", "Restart")).on_click(cx.listener(|this, _, _, cx| this.restart_after_update(cx))))
                                    }),
                            )
                    )
                    .child(settings_item_description(self.tr("При включённом автообновлении приложение само проверяет GitHub Releases, скачивает сборку для текущей платформы, проверяет SHA-256 и устанавливает обновление.", "When auto-update is enabled, the app checks GitHub Releases itself, downloads the build for the current platform, verifies SHA-256, and installs the update.")))
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Что нового и диагностика", "What’s new and diagnostics")))
                    .child(settings_item_description(format!("Установленная линия релизов: {} · кеш хранится в {}", latest_changelog().0, cache_dir().display())))
                    .child(
                        div()
                            .v_flex()
                            .gap_2()
                            .p_3()
                            .rounded_lg()
                            .bg(color_panel2())
                            .child(
                                div().text_sm().font_medium().child(format!(
                                    "FPS {:.0} · CPU {:.1}% · RAM {}",
                                    self.debug_fps,
                                    self.debug_cpu_percent.unwrap_or(0.0),
                                    self.debug_memory_mb
                                        .map(|value| format!("{value:.1} МиБ"))
                                        .unwrap_or_else(|| "—".into())
                                ))
                            )
                            .child(settings_item_description(format!(
                                "Renderer: {} · анимации {:?}/{:?} · окно {:.0}×{:.0}",
                                if software_rendering() { "software/llvmpipe" } else { "GPU" },
                                self.animation_quality,
                                self.animation_style,
                                self.viewport_width,
                                self.viewport_height,
                            )))
                            .child(settings_item_description(format!(
                                "Сеть: {} запросов · {} ошибок · {:.1} МиБ ответов",
                                crate::api::network_stats().requests,
                                crate::api::network_stats().errors,
                                crate::api::network_stats().response_bytes as f64 / 1024.0 / 1024.0,
                            )))
                            .child(settings_item_description(format!(
                                "Аудио: {} · {} · буфер {:.0}% · prefetch {}/{}",
                                self.output_device.as_deref().unwrap_or("системное"),
                                if self.stream_quality_label.is_empty() { "поток ещё не выбран".to_string() } else { self.stream_quality_label.clone() },
                                self.audio_buffer_fraction() * 100.0,
                                self.audio_prefetch_cache.len(),
                                self.audio_prefetch_keys.len(),
                            ))),
                    )
                    .child(
                        div().h_flex().gap_2().flex_wrap()
                            .child(Button::new("open-changelog").ghost().label(self.tr("Что нового", "What’s new")).on_click(cx.listener(|this, _, _, cx| {
                                this.changelog_visible = true;
                                cx.notify();
                            })))
                            .child(Button::new("copy-diagnostics").ghost().label(self.tr("Скопировать диагностику", "Copy diagnostics")).on_click(cx.listener(|this, _, _, cx| this.copy_diagnostics_report(cx))))
                            .child(Button::new("issue-draft").ghost().label(self.tr("Сообщить о проблеме", "Report a problem")).on_click(cx.listener(|this, _, _, cx| this.open_issue_draft(cx))))
                            .child({
                                let button = Button::new("toggle-debug-overlay").label(if self.debug_overlay { self.tr("Отладочная панель: вкл", "Debug panel: on") } else { self.tr("Отладочная панель", "Debug panel") }).on_click(cx.listener(|this, _, _, cx| {
                                    this.debug_overlay = !this.debug_overlay;
                                    this.debug_frame_count = 0;
                                    this.debug_measured_at = Instant::now();
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                button.ghost().selected(self.debug_overlay)
                            })
                    )
                    .child(settings_item_description(self.tr("Отчёт содержит только версию, ОС, аудио-backend, размер кеша и состояние обновлений — токен и личные данные в него не попадают.", "The report contains only the version, OS, audio backend, cache size and update state — no token or personal data is included.")))
            )
            .child(
                div().v_flex().gap_3()
                    .child(settings_item_title(self.tr("Авторизация", "Authorization")))
                    .when_some(self.account.clone(), |this, account| {
                        let registered = if account.registered_at.is_empty() {
                            String::new()
                        } else {
                            format!(
                                " · аккаунт с {}",
                                account.registered_at.chars().take(10).collect::<String>()
                            )
                        };
                        let vendor = if account.subscription_vendor.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", account.subscription_vendor)
                        };
                        this.child(settings_item_description(format!(
                            "{} · {}{}{}",
                            account.display_name,
                            localized_account_subscription_summary(&account, self.interface_language),
                            registered,
                            vendor,
                        )))
                        .when(!account.permissions.is_empty(), |this| {
                            this.child(settings_item_description(format!(
                                "{}: {}",
                                self.tr("Возможности аккаунта", "Account capabilities"),
                                account.permissions.join(", ")
                            )))
                        })
                    })
                    .child(settings_item_description(self.tr("Токен хранится локально в ~/.config/yandexfast/token с правами 600.", "The token is stored locally in ~/.config/yandexfast/token with mode 600.")))
                    .child(
                        div().h_flex().gap_2()
                            .child(Button::new("logout").danger().label(self.tr("Выйти", "Log out")).on_click(cx.listener(|this, _, _, cx| this.logout(cx))))
                            .child(Button::new("device-login-settings").label(self.tr("Войти через устройство", "Sign in with device")).on_click(cx.listener(|this, _, _, cx| this.start_device_login(cx))))
                    )
            )
            .child({
                let nav_modifier = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
                div().v_flex().gap_2().p_5().rounded_xl().bg(color_panel())
                    .child(settings_item_title(self.tr("Горячие клавиши", "Keyboard shortcuts")))
                    .child(settings_item_description(self.tr("Space/Ctrl+Space — пауза/плей · Ctrl+←/→ — трек · Ctrl+Shift+←/→ — ±15 секунд", "Space/Ctrl+Space — pause/play · Ctrl+←/→ — track · Ctrl+Shift+←/→ — ±15 seconds")))
                    .child(settings_item_description(self.tr("Ctrl+↑/↓ — громкость · Ctrl+M — без звука · Ctrl+Shift+S/R — перемешать/повтор", "Ctrl+↑/↓ — volume · Ctrl+M — mute · Ctrl+Shift+S/R — shuffle/repeat")))
                    .child(settings_item_description(self.tr("{nav_modifier}+1…6 — разделы · {nav_modifier}+F — поиск · {nav_modifier}+K — команды · {nav_modifier}+L — лайк · {nav_modifier}+T — радио", "{nav_modifier}+1…6 — sections · {nav_modifier}+F — search · {nav_modifier}+K — commands · {nav_modifier}+L — like · {nav_modifier}+T — radio").replace("{nav_modifier}", nav_modifier)))
                    .child(settings_item_description(self.tr("Ctrl+Q — очередь · Ctrl+B — закладка · Ctrl+Tab — фильтр поиска · Ctrl+[ / ] — скорость · Enter/Ctrl+Enter/Shift+Enter — трек из списка", "Ctrl+Q — queue · Ctrl+B — bookmark · Ctrl+Tab — search filter · Ctrl+[ / ] — speed · Enter/Ctrl+Enter/Shift+Enter — track from list")))
            })
            .child(
                div().v_flex().gap_2().p_5().rounded_xl().bg(color_panel())
                    .child(settings_item_title(self.tr("О приложении", "About")))
                    .child(settings_item_description(format!("YandexFast {} · {}", env!("CARGO_PKG_VERSION"), self.tr("Неофициальный клиент · Rust + GPUI Kit · без Chromium", "Unofficial client · Rust + GPUI Kit · without Chromium"))))
                    .child(settings_item_description(self.tr("Публичная open-source сборка для энтузиастов. Не является продуктом Яндекса, не аффилирована с ним и не одобрена им.", "A public open-source build for enthusiasts. It is not a Yandex product, is not affiliated with Yandex and is not endorsed by it.")))
                    .child(settings_item_description(self.tr("Сервис, товарные знаки и контент принадлежат их правообладателям. Приложение распространяется as-is по MIT.", "The service, trademarks and content belong to their respective owners. The app is distributed as-is under MIT.")))
                    .child(settings_item_description(self.tr("Вопросы и ошибки: владелец проекта через GitHub Issues.", "Questions and bugs: contact the project owner through GitHub Issues.")))
                    .child(
                        Button::new("open-github-issues")
                            .ghost()
                            .label(self.tr("Открыть GitHub Issues", "Open GitHub Issues"))
                            .on_click(cx.listener(|_, _, _, _| {
                                let _ = open::that("https://github.com/yakushevhk/YandexMusic/issues");
                            })),
                    )
                    .child(settings_item_description(self.status.clone()))
            )
    }

    fn render_auth(&mut self, cx: &mut Context<Self>) -> Div {
        let stage_path = auth_stage_background_path();
        let language_button = |language: InterfaceLanguage,
                               id: &'static str,
                               label: &'static str,
                               cx: &mut Context<Self>| {
            let active = self.interface_language == language;
            let button = Button::new(id)
                .label(label)
                .xsmall()
                .rounded_full()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_interface_language(language, window, cx);
                }));
            if active {
                button.primary()
            } else {
                button.ghost()
            }
        };

        div()
            .v_flex()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(color_black())
            .child(
                img(stage_path)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.,
                linear_color_stop(color_black().opacity(0.28), 0.),
                linear_color_stop(color_black().opacity(0.08), 0.42),
            )))
            .child(
                div()
                    .absolute()
                    .top(px(20.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(if self.interface_language == InterfaceLanguage::English {
                        svg()
                            .data(include_bytes!("../assets/brand/logo-center-en.svg"))
                            .w(px(331.2))
                            .h(px(48.))
                            .text_color(color_yellow())
                            .into_any_element()
                    } else {
                        svg()
                            .data(include_bytes!("../assets/brand/logo-center-ru.svg"))
                            .w(px(392.4))
                            .h(px(48.))
                            .text_color(color_yellow())
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .v_flex()
                            .w_full()
                            .max_w(px(760.))
                            .px_4()
                            .items_center()
                            .gap_4()
                            .child({
                                let (heading_first, heading_second) = match self.interface_language {
                                    InterfaceLanguage::Russian => {
                                        ("Войдите в аккаунт", "чтобы открыть приложение")
                                    }
                                    InterfaceLanguage::English => {
                                        ("Log in to your account", "to open the app")
                                    }
                                    InterfaceLanguage::Kazakh => {
                                        ("Қосымшаны ашу үшін", "аккаунтқа кіріңіз")
                                    }
                                    InterfaceLanguage::Uzbek => {
                                        ("Ilovani ochish uchun", "hisobingizga kiring")
                                    }
                                };
                                div()
                                    .v_flex()
                                    .w_full()
                                    .items_center()
                                    .text_center()
                                    .whitespace_normal()
                                    .text_size(px(48.))
                                    .line_height(px(48.))
                                    .font_bold()
                                    .text_color(color_fg().opacity(0.96))
                                    .child(heading_first)
                                    .child(heading_second)
                            })
                            .child(
                                div()
                                    .w_full()
                                    .text_center()
                                    .text_base()
                                    .text_color(color_fg().opacity(0.62))
                                    .child(self.tr(
                                        "Яндекс Музыка доступна по мультиподписке Плюс",
                                        "Only users with a Plus multi-subscription have access to Yandex Music",
                                    )),
                            )
                            .child(
                                Button::new("device-login")
                                    .primary()
                                    .large()
                                    .w(px(120.))
                                    .rounded_full()
                                    .label(self.tr("Войти", "Log in"))
                                    .loading(self.connecting)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.start_device_login(cx)
                                    })),
                            )
                            .when_some(self.device_code.clone(), |this, code| {
                                this.child(
                                    div()
                                        .v_flex()
                                        .items_center()
                                        .gap_1()
                                        .mt_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(color_fg().opacity(0.58))
                                                .child(self.tr(
                                                    "Код подтверждения",
                                                    "Confirmation code",
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_3xl()
                                                .font_bold()
                                                .text_color(color_yellow())
                                                .child(code.user_code),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(color_fg().opacity(0.62))
                                                .child(code.verification_url),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(color_fg().opacity(0.5))
                                                .child(match self.interface_language {
                                                    InterfaceLanguage::Russian => format!(
                                                        "Код действует около {} мин.",
                                                        code.expires_in.div_ceil(60)
                                                    ),
                                                    InterfaceLanguage::English => format!(
                                                        "The code is valid for about {} minutes.",
                                                        code.expires_in.div_ceil(60)
                                                    ),
                                                    InterfaceLanguage::Kazakh => format!(
                                                        "Код шамамен {} минут жарамды.",
                                                        code.expires_in.div_ceil(60)
                                                    ),
                                                    InterfaceLanguage::Uzbek => format!(
                                                        "Kod taxminan {} daqiqa amal qiladi.",
                                                        code.expires_in.div_ceil(60)
                                                    ),
                                                }),
                                        ),
                                )
                            })
                            .when_some(self.error.clone(), |this, error| {
                                this.child(
                                    div()
                                        .text_sm()
                                        .text_center()
                                        .text_color(gpui_kit::red())
                                        .child(error),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(18.))
                    .v_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .h_flex()
                            .gap_1()
                            .children([
                                (InterfaceLanguage::Russian, "auth-lang-ru", "Русский"),
                                (InterfaceLanguage::English, "auth-lang-en", "English"),
                                (InterfaceLanguage::Kazakh, "auth-lang-kk", "Қазақша"),
                                (InterfaceLanguage::Uzbek, "auth-lang-uz", "O‘zbekcha"),
                            ]
                            .into_iter()
                            .map(|(language, id, label)| {
                                language_button(language, id, label, cx)
                            })),
                    )
                    .child(
                        div()
                            .w(px(320.))
                            .child(
                                Input::new(&self.token_input)
                                    .content_type(InputContentType::Password)
                                    .mask_toggle()
                                    .cleanable(true),
                            ),
                    )
                    .child(
                        Button::new("connect")
                            .ghost()
                            .xsmall()
                            .rounded_full()
                            .label(self.tr("Подключить token", "Connect token"))
                            .loading(self.connecting)
                            .on_click(cx.listener(|this, _, _, cx| this.connect_input(cx))),
                    ),
            )
    }

    fn render_player(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let viewport_width: f32 = window.viewport_size().width.into();
        let viewport_height: f32 = window.viewport_size().height.into();
        let compact_player = viewport_width < 1080.0;
        let tiny_player = viewport_width < 900.0;
        let micro_player = viewport_width < 768.0;
        let nano_player = viewport_width < 560.0;
        let controls_gap = if viewport_width <= 1280.0 { 16.0 } else { 32.0 };
        let transport_cluster_width = 136.0;
        let sonata_width = 44.0
            + controls_gap
            + 32.0
            + controls_gap
            + transport_cluster_width
            + controls_gap
            + 32.0
            + controls_gap
            + 44.0;
        let canonical_desktop_player = !compact_player;
        let canonical_side_width = ((viewport_width - 40.0 - sonata_width) / 2.0).max(240.0);
        let left_width = if nano_player {
            44.0
        } else if micro_player {
            140.0
        } else if tiny_player {
            150.0
        } else if compact_player {
            190.0
        } else {
            canonical_side_width
        };
        let right_width = if micro_player {
            104.0
        } else if tiny_player {
            112.0
        } else if compact_player {
            172.0
        } else {
            canonical_side_width
        };
        let cover_size = if micro_player {
            36.0
        } else if tiny_player {
            48.0
        } else {
            64.0
        };
        let player_gap = if canonical_desktop_player {
            0.0
        } else if tiny_player {
            8.0
        } else {
            12.0
        };
        let track = self.current_track.clone();
        let liked = track
            .as_ref()
            .is_some_and(|t| self.liked_ids.contains(&t.id));
        let disliked = track
            .as_ref()
            .is_some_and(|t| self.disliked_ids.contains(&t.id));
        let seek_value = if self.duration > 0.0 {
            (self.position / self.duration).clamp(0.0, 1.0) * 1000.0
        } else {
            0.0
        } as f32;
        let buffer_progress = self.audio_buffer_fraction().clamp(0.0, 1.0);
        let buffer_visible =
            self.current_track.is_some() && (self.audio_loading || buffer_progress < 0.995);
        let current_slider_value = self.seek_slider.read(cx).value().start();
        if !self.seek_dragging && (current_slider_value - seek_value).abs() > 1.0 {
            self.seek_slider
                .update(cx, |state, cx| state.set_value(seek_value, window, cx));
        }
        let player_background = player_bar_background(if track.is_some() {
            self.cover_palette
        } else {
            None
        });
        div()
            .h_flex()
            .group("desktop-player")
            .h(px(80.))
            .w_full()
            .flex_shrink_0()
            .relative()
            .items_center()
            .gap(px(player_gap))
            .px_2()
            .rounded_xl()
            .bg(player_background)
            .border_1()
            .border_color(color_border())
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(relative((seek_value / 1000.0).clamp(0.0, 1.0)))
                    .rounded_lg()
                    .bg(color_fg().opacity(if self.current_track.is_some() {
                        0.051
                    } else {
                        0.0
                    })),
            )
            .child(
                div()
                    .id("player-current-track")
                    .h_flex()
                    .w(px(left_width))
                    .gap_2()
                    .pr_4()
                    .items_center()
                    .on_click(cx.listener({
                        let track = track.clone();
                        move |this, event: &ClickEvent, _, cx| {
                            if let Some(track) = track.clone() {
                                if event.click_count() >= 2 {
                                    this.open_now_playing(cx);
                                } else {
                                    let index = this.queue_index.unwrap_or(0);
                                    let wave = this.queue_is_wave;
                                    let tracks =
                                        TrackRowQueue::Snapshot(Arc::new(this.queue.clone()));
                                    this.open_track_modal(track, tracks, index, wave, cx);
                                }
                            }
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener({
                            let track = track.clone();
                            move |this, event: &MouseDownEvent, _, cx| {
                                if let Some(track) = track.clone() {
                                    this.open_current_track_context_menu(track, event.position, cx);
                                }
                            }
                        }),
                    )
                    .when_some(track.clone(), |this, track| {
                        this.child(
                            div()
                                .id("player-cover-open")
                                .group("player-cover")
                                .relative()
                                .flex_shrink_0()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.open_now_playing(cx);
                                }))
                                .child(cover(track.cover_url("120x120"), cover_size, false))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded_lg()
                                        .bg(gpui_kit::Hsla {
                                            h: 0.0,
                                            s: 0.0,
                                            l: 0.0,
                                            a: 0.5,
                                        })
                                        .invisible()
                                        .group_hover("player-cover", |style| style.visible())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            div()
                                                .size(px(40.))
                                                .rounded_full()
                                                .bg(gpui_kit::Hsla {
                                                    h: 0.0,
                                                    s: 0.0,
                                                    l: 26.0 / 255.0,
                                                    a: 0.9,
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_color(gpui_kit::Hsla {
                                                    h: 0.0,
                                                    s: 0.0,
                                                    l: 1.0,
                                                    a: 1.0,
                                                })
                                                .child(Icon::new(IconName::Maximize).size_5()),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .v_flex()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .h_flex()
                                        .min_w_0()
                                        .items_center()
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex_shrink(1.)
                                                .truncate()
                                                .text_size(px(14.))
                                                .line_height(px(20.))
                                                .font_medium()
                                                .text_color(gpui_kit::Hsla {
                                                    h: 0.0,
                                                    s: 0.0,
                                                    l: if light_theme() {
                                                        26.0 / 255.0
                                                    } else {
                                                        1.0
                                                    },
                                                    a: 1.0,
                                                })
                                                .child(track.title.clone()),
                                        )
                                        .child(
                                            canonical_player_icon_button(
                                                "player-current-more",
                                                IconName::Ellipsis,
                                                20.,
                                                32.,
                                                false,
                                                self.tr("Действия с треком", "Track actions"),
                                            )
                                            .on_click(
                                                cx.listener({
                                                    let track = track.clone();
                                                    move |this, event: &ClickEvent, _, cx| {
                                                        cx.stop_propagation();
                                                        this.open_current_track_context_menu(
                                                            track.clone(),
                                                            event.position(),
                                                            cx,
                                                        );
                                                    }
                                                }),
                                            ),
                                        ),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(14.))
                                        .line_height(px(20.))
                                        .font_medium()
                                        .text_color(color_muted())
                                        .child(track.artist_line()),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child({
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(controls_gap))
                            .child(
                                canonical_player_icon_button(
                                    "player-like",
                                    IconName::Heart,
                                    24.,
                                    44.,
                                    liked,
                                    self.tr("Лайк текущего трека", "Like current track"),
                                )
                                .disabled(self.current_track.is_none())
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.toggle_like_current(cx)),
                                ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(controls_gap))
                                    .child(
                                        canonical_player_icon_button(
                                            "player-shuffle",
                                            IconName::Shuffle,
                                            24.,
                                            32.,
                                            self.shuffle,
                                            self.tr("Перемешать", "Shuffle"),
                                        )
                                        .disabled(self.current_track.is_none())
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.toggle_shuffle(cx)),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .relative()
                                                    .child(
                                                        canonical_player_icon_button(
                                                            "prev",
                                                            IconName::SkipBack,
                                                            20.,
                                                            44.,
                                                            self.current_track.is_some(),
                                                            self.tr(
                                                                "Предыдущий трек",
                                                                "Previous track",
                                                            ),
                                                        )
                                                        .disabled(self.current_track.is_none())
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.previous_track(cx)
                                                        })),
                                                    )
                                                    .when(self.playback_hints_visible(), |this| {
                                                        this.child(overlay_shortcut_badge("←"))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .child(
                                                        canonical_player_play_button(
                                                            !self.paused
                                                                && !self.player_empty
                                                                && self.current_track.is_some(),
                                                            self.audio_loading,
                                                            self.current_track.is_none(),
                                                            self.tr(
                                                                "Пауза или воспроизведение",
                                                                "Pause or play",
                                                            ),
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_play(cx)
                                                        })),
                                                    )
                                                    .when(self.playback_hints_visible(), |this| {
                                                        this.child(overlay_shortcut_badge("Space"))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .child(
                                                        canonical_player_icon_button(
                                                            "next",
                                                            IconName::SkipForward,
                                                            20.,
                                                            44.,
                                                            self.current_track.is_some(),
                                                            self.tr("Следующий трек", "Next track"),
                                                        )
                                                        .disabled(self.current_track.is_none())
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.next_track(true, cx)
                                                        })),
                                                    )
                                                    .when(self.playback_hints_visible(), |this| {
                                                        this.child(overlay_shortcut_badge("→"))
                                                    }),
                                            ),
                                    )
                                    .child(
                                        canonical_player_icon_button(
                                            "player-repeat",
                                            IconName::Repeat,
                                            24.,
                                            32.,
                                            self.repeat != RepeatMode::Off,
                                            self.tr("Повтор", "Repeat"),
                                        )
                                        .disabled(self.current_track.is_none())
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.cycle_repeat(cx)),
                                        ),
                                    ),
                            )
                            .child(
                                canonical_player_icon_button(
                                    "player-dislike",
                                    IconName::ThumbsDown,
                                    24.,
                                    44.,
                                    disliked,
                                    if disliked {
                                        "Убрать дизлайк"
                                    } else {
                                        "Не нравится"
                                    },
                                )
                                .disabled(self.current_track.is_none())
                                .on_click(cx.listener(|this, _, _, cx| this.dislike_current(cx))),
                            )
                    }),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top_0()
                    .h(px(20.))
                    .invisible()
                    .group_hover("desktop-player", |style| style.visible())
                    .child(
                        div()
                            .absolute()
                            .left(px(1.))
                            .right(px(1.))
                            .top(px(1.))
                            .h(px(4.))
                            .rounded_full()
                            .bg(color_fg().opacity(if buffer_visible { 0.12 } else { 0.08 }))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(buffer_progress))
                                    .rounded_full()
                                    .bg(color_fg().opacity(if buffer_visible {
                                        0.16
                                    } else {
                                        0.0
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(-6.))
                            .right(px(-6.))
                            .top(px(-8.))
                            .h(px(24.))
                            .child(Slider::new(&self.seek_slider)),
                    ),
            )
            .when_some(
                waveform_strip(
                    if self.player_bar_visual == PlayerBarVisual::Waveform {
                        self.audio_envelope.as_ref()
                    } else {
                        None
                    },
                    (seek_value / 1000.0).clamp(0.0, 1.0),
                ),
                |this, waveform| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .right(px(10.))
                            .bottom(px(2.))
                            .invisible()
                            .group_hover("desktop-player", |style| style.visible())
                            .child(waveform),
                    )
                },
            )
            .child(
                div()
                    .h_flex()
                    .w(px(right_width))
                    .justify_end()
                    .items_center()
                    .gap_4()
                    .pl_4()
                    .pr_2()
                    .when(!nano_player, |this| {
                        this.child(
                            canonical_player_icon_button(
                                "lyrics-open",
                                IconName::MicVocal,
                                24.,
                                32.,
                                self.current_track
                                    .as_ref()
                                    .is_some_and(|track| track.lyrics_available),
                                self.tr("Текст песни", "Lyrics"),
                            )
                            .disabled(
                                self.current_track
                                    .as_ref()
                                    .is_none_or(|track| !track.lyrics_available),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.open_lyrics(cx))),
                        )
                        .child(
                            div()
                                .relative()
                                .child(
                                    canonical_player_icon_button(
                                        "queue-open",
                                        IconName::ListMusic,
                                        24.,
                                        32.,
                                        self.current_track.is_some(),
                                        self.tr("Очередь", "Queue"),
                                    )
                                    .disabled(self.current_track.is_none())
                                    .on_click(cx.listener(
                                        |this, _, window, cx| {
                                            this.show_queue_focus_current_window(window, cx)
                                        },
                                    )),
                                )
                                .when(self.playback_hints_visible(), |this| {
                                    this.child(overlay_shortcut_badge("Q"))
                                }),
                        )
                        .child(
                            canonical_player_icon_button(
                                "player-overflow",
                                IconName::Settings,
                                24.,
                                32.,
                                true,
                                self.tr("Дополнительные кнопки плеера", "More player controls"),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.open_context_menu(
                                        ContextMenuTarget::PlayerSoundSettings,
                                        point(
                                            px(viewport_width - 462.0),
                                            px(viewport_height - 320.0),
                                        ),
                                        cx,
                                    );
                                },
                            )),
                        )
                    })
                    .when(!compact_player, |this| {
                        this.child(
                            div()
                                .group("volume-control")
                                .relative()
                                .h_flex()
                                .items_center()
                                .child(
                                    canonical_player_icon_button(
                                        "volume-mute",
                                        IconName::Volume2,
                                        24.,
                                        32.,
                                        self.muted_volume.is_none(),
                                        if self.muted_volume.is_some() {
                                            self.tr("Включить звук", "Unmute")
                                        } else {
                                            self.tr("Выключить звук", "Mute")
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |this, _, window, cx| this.toggle_mute(window, cx),
                                    )),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .bottom(px(32.))
                                        .right(px(-6.))
                                        .w(px(44.))
                                        .h(px(216.))
                                        .py_2()
                                        .px_3()
                                        .rounded_3xl()
                                        .bg(color_panel())
                                        .border_1()
                                        .border_color(canonical_outline_stroke(false, false))
                                        .invisible()
                                        .group_hover("volume-control", |style| style.visible())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(Slider::new(&self.volume_slider).vertical()),
                                ),
                        )
                    }),
            )
    }

    fn content_scroll_id(&self) -> String {
        match self.page {
            Page::Home => "home".into(),
            Page::Search => format!("search-{}", self.query),
            Page::NonMusic => "non-music".into(),
            Page::Library => match self.library_tab {
                LibraryTab::Overview => "library-overview".into(),
                LibraryTab::Tracks => "library-tracks".into(),
                LibraryTab::Playlists => "library-playlists".into(),
                LibraryTab::Albums => "library-albums".into(),
                LibraryTab::Artists => "library-artists".into(),
                LibraryTab::Podcasts => "library-podcasts".into(),
                LibraryTab::History => "library-history".into(),
                LibraryTab::Stats => "library-stats".into(),
            },
            Page::Wave => "wave".into(),
            Page::Stations => "stations".into(),
            Page::Chart => "chart".into(),
            Page::Settings => "settings".into(),
            Page::Queue => "queue".into(),
            Page::Lyrics => format!(
                "lyrics-{}",
                self.lyrics_track_id.clone().unwrap_or_default()
            ),
            Page::NowPlaying => "now-playing".into(),
            Page::AlbumDetail => match &self.detail {
                Some(DetailData::Album { album, .. }) => format!("album-{}", album.id),
                _ => "album-detail".into(),
            },
            Page::ArtistDetail => match &self.detail {
                Some(DetailData::Artist { artist, .. }) => format!("artist-{}", artist.id),
                _ => "artist-detail".into(),
            },
            Page::PlaylistDetail => match &self.detail {
                Some(DetailData::Playlist { playlist, .. }) => {
                    format!("playlist-{}-{}", playlist.uid, playlist.kind)
                }
                _ => "playlist-detail".into(),
            },
        }
    }

    fn render_content(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        viewport: Size<Pixels>,
    ) -> Div {
        self.viewport_width = viewport.width.into();
        self.viewport_height = viewport.height.into();
        match self.page {
            Page::Home => self.render_home(cx),
            Page::Search => self.render_search(window, cx),
            Page::Library | Page::NonMusic => self.render_library(cx),
            Page::Wave => self.render_wave(cx, viewport),
            Page::Stations => self.render_stations(cx),
            Page::Chart => self.render_chart(cx),
            Page::Queue => self.render_queue(cx),
            Page::Lyrics => self.render_lyrics(cx),
            Page::NowPlaying => self.render_now_playing(cx),
            Page::Settings => self.render_settings(cx),
            Page::AlbumDetail | Page::ArtistDetail | Page::PlaylistDetail => self.render_detail(cx),
        }
    }
}

fn wave_dark_chrome(page: Page, mini_player: bool) -> bool {
    // The immersive Wave intentionally keeps a black title bar even in light
    // theme, but the mini player is ordinary chrome and must follow the theme.
    page == Page::Wave && !mini_player
}

impl Render for YandexFast {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.debug_frame_count = self.debug_frame_count.saturating_add(1);
        let wave_dark_scene = wave_dark_chrome(self.page, self.mini_player);
        let title_bar = TitleBar::new()
            .bg(if wave_dark_scene {
                SCRIM_BLACK
            } else {
                color_black()
            })
            .border_color(if wave_dark_scene {
                SCRIM_BLACK
            } else {
                color_black()
            })
            .window_controls(true);

        if self.account.is_none() {
            return div()
                .v_flex()
                .size_full()
                .bg(color_black())
                .text_color(color_fg())
                .child(title_bar)
                .child(div().flex_1().min_h_0().child(self.render_auth(cx)))
                .into_any_element();
        }

        if self.window_activation_requested {
            self.window_activation_requested = false;
            window.activate_window();
        }

        if self.mini_player_requested {
            self.mini_player_requested = false;
            self.toggle_mini_player(window, cx);
        }

        if self.mini_player {
            return div()
                .v_flex()
                .id("yandexfast-mini-root")
                .track_focus(&self.root_focus)
                .key_context("YandexFast")
                .size_full()
                .bg(color_black())
                .text_color(color_fg())
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    this.handle_root_key_down(event, window, cx);
                }))
                .on_action(cx.listener(|this, _: &TogglePlayback, _, cx| {
                    this.toggle_play(cx);
                    cx.notify();
                }))
                .on_action(
                    cx.listener(|this, _: &NextTrackAction, _, cx| this.next_track(true, cx)),
                )
                .on_action(
                    cx.listener(|this, _: &PreviousTrackAction, _, cx| this.previous_track(cx)),
                )
                .on_action(cx.listener(|this, _: &MiniPlayerAction, window, cx| {
                    this.toggle_mini_player(window, cx)
                }))
                .child(title_bar)
                .child(self.render_mini_player(cx))
                .into_any_element();
        }

        let error_banner = self.error.clone();
        let notice_banner = self.notice.clone();
        // Полноэкранный режим Волны включается только после запуска её очереди.
        // До этого обычный плеер остаётся видимым, чтобы фоновый трек не потерял
        // единственные кнопки управления.
        let wave_immersive =
            self.page == Page::Wave && self.queue_is_wave && self.current_track.is_some();
        let now_playing_immersive = self.page == Page::NowPlaying && self.current_track.is_some();
        let chrome_immersive = wave_immersive || now_playing_immersive;
        let root_viewport = window.viewport_size();
        let root_viewport_width: f32 = root_viewport.width.into();
        let root_viewport_height: f32 = root_viewport.height.into();
        self.viewport_width = root_viewport_width;
        let observed_size = (
            root_viewport_width.round().max(1.0) as u32,
            root_viewport_height.round().max(1.0) as u32,
        );
        if self.observed_window_size != Some(observed_size) {
            self.observed_window_size = Some(observed_size);
            self.window_size_changed_at = Some(Instant::now());
        }
        if self
            .window_size_changed_at
            .is_some_and(|changed| changed.elapsed() > Duration::from_millis(1200))
        {
            self.window_width = observed_size.0 as f32;
            self.window_height = observed_size.1 as f32;
            self.window_size_changed_at = None;
            self.persist_settings();
        }
        let wave_animation_quality = self.effective_animation_quality();
        let wave_background_active = wave_immersive && !self.paused;
        let has_error = error_banner.is_some();
        let error_estimated_lines = error_banner.as_ref().map_or(1, |error| {
            ((error.chars().count() as f32 * 7.0) / 420.0)
                .ceil()
                .max(1.0) as usize
        });
        let page_transition_epoch = self.page_transition_epoch;
        let debug_lines = if self.debug_overlay {
            Some(format!(
                "fps {:.0} · cpu {} · ram {} · covers {:.0} MiB · wave {:.0} MiB\n{} × {} · {:?}/{:?}",
                self.debug_fps,
                self.debug_cpu_percent
                    .map(|value| format!("{value:.0}%"))
                    .unwrap_or_else(|| "n/a".into()),
                self.debug_memory_mb
                    .map(|value| format!("{value:.0} MiB"))
                    .unwrap_or_else(|| "n/a".into()),
                self.cover_cache_mb,
                self.wave_cache_mb,
                root_viewport_width.round() as u32,
                root_viewport_height.round() as u32,
                self.animation_quality,
                self.animation_style,
            ))
        } else {
            None
        };
        let context_menu = self.render_context_menu(
            cx,
            root_viewport_width,
            root_viewport_height,
            !wave_immersive,
        );
        let track_modal = self.render_track_modal(cx);
        div()
            .v_flex()
            .id("yandexfast-root")
            .track_focus(&self.root_focus)
            .key_context("YandexFast")
            .relative()
            .size_full()
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.go_back(cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.go_forward(cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.queue_dragging.take().is_some() {
                        cx.notify();
                    }
                    this.finish_detail_drag(cx);
                }),
            )
            .on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
                let mode =
                    if !this.shortcut_hints || event.modifiers.alt || event.modifiers.function {
                        None
                    } else if cfg!(target_os = "macos") {
                        if event.modifiers.platform {
                            Some(ShortcutHintMode::Navigation)
                        } else if event.modifiers.control {
                            Some(ShortcutHintMode::Playback)
                        } else {
                            None
                        }
                    } else if event.modifiers.control || event.modifiers.platform {
                        Some(ShortcutHintMode::All)
                    } else {
                        None
                    };
                if this.shortcut_hint_mode != mode {
                    this.shortcut_hint_mode = mode;
                    this.shortcut_hints_since = mode.map(|_| Instant::now());
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.handle_horizontal_swipe(event, window, cx)
            }))
            .bg(app_background())
            .text_color(color_fg())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_root_key_down(event, window, cx);
            }))
            .on_action(cx.listener(|this, _: &TogglePlayback, _, cx| {
                this.toggle_play(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NextTrackAction, _, cx| this.next_track(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousTrackAction, _, cx| this.previous_track(cx)))
            .on_action(cx.listener(|this, _: &SeekForwardAction, _, cx| {
                this.seek_by(15.0);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SeekBackwardAction, _, cx| {
                this.seek_by(-15.0);
                cx.notify();
            }))
            .on_action(
                cx.listener(|this, _: &VolumeUpAction, window, cx| {
                    this.volume_by(0.08, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &VolumeDownAction, window, cx| {
                this.volume_by(-0.08, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MuteAction, window, cx| this.toggle_mute(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleShuffleAction, _, cx| this.toggle_shuffle(cx)))
            .on_action(cx.listener(|this, _: &CycleRepeatAction, _, cx| this.cycle_repeat(cx)))
            .on_action(cx.listener(|this, _: &GoHomeAction, window, cx| {
                this.open_main_page(Page::Home, cx);
                this.root_focus.focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoWaveAction, window, cx| {
                this.open_main_page(Page::Wave, cx);
                this.root_focus.focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoLibraryAction, window, cx| {
                this.open_main_page(Page::Library, cx);
                this.root_focus.focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoChartAction, window, cx| {
                this.open_main_page(Page::Chart, cx);
                this.root_focus.focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoStationsAction, window, cx| {
                this.open_main_page(Page::Stations, cx);
                this.root_focus.focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoSettingsAction, window, cx| {
                this.open_main_page(Page::Settings, cx);
                this.root_focus.focus(window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &LikeCurrentAction, _, cx| this.toggle_like_current(cx)),
            )
            .on_action(cx.listener(|this, _: &TrackRadioAction, _, cx| this.load_track_radio(cx)))
            .on_action(cx.listener(|this, _: &FocusSearchAction, window, cx| {
                this.open_main_page(Page::Search, cx);
                let handle = this.search_input.read(cx).focus_handle(cx);
                handle.focus(window, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CommandPaletteAction, window, cx| {
                this.toggle_command_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CommandPaletteNextAction, _, cx| {
                this.move_command_palette_selection(1, cx)
            }))
            .on_action(
                cx.listener(|this, _: &CommandPalettePreviousAction, _, cx| {
                    this.move_command_palette_selection(-1, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &MiniPlayerAction, window, cx| {
                this.toggle_mini_player(window, cx)
            }))
            .on_action(cx.listener(|this, _: &ListUpAction, window, cx| {
                this.move_track_keyboard_focus(-1, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ListDownAction, window, cx| {
                this.move_track_keyboard_focus(1, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &ListActivateAction, _, cx| this.activate_keyboard_track(cx)),
            )
            .on_action(
                cx.listener(|this, _: &ListPlayNextAction, _, cx| {
                    this.queue_focused_track_next(cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &ListQueueEndAction, _, cx| this.queue_focused_track_end(cx)),
            )
            .on_action(cx.listener(|this, _: &ListLikeAction, _, cx| this.like_focused_track(cx)))
            .on_action(cx.listener(|this, _: &ShowQueueAction, window, cx| {
                this.show_queue_focus_current_window(window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &BookmarkCurrentAction, _, cx| this.add_bookmark_here(cx)),
            )
            .on_action(
                cx.listener(|this, _: &CycleSearchFilterAction, _, cx| {
                    this.cycle_search_filter(cx)
                }),
            )
            .on_action(cx.listener(|this, _: &SpeedDownAction, _, cx| {
                let speed = (this.playback_speed - 0.25).max(0.75);
                this.set_playback_speed(speed, cx)
            }))
            .on_action(cx.listener(|this, _: &SpeedUpAction, _, cx| {
                let speed = (this.playback_speed + 0.25).min(2.0);
                this.set_playback_speed(speed, cx)
            }))
            .on_action(cx.listener(|this, _: &CloseOverlayAction, window, cx| {
                this.close_overlay(cx);
                this.root_focus.focus(window, cx);
            }))
            .child(title_bar)
            .child(
                div()
                    .h_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(wave_immersive, |this| {
                        this.child(wave_particles(
                            wave_background_active,
                            wave_animation_quality,
                            root_viewport_width,
                            root_viewport_height,
                            self.animation_style,
                            self.cover_palette,
                            self.wave_visual_bands(),
                            self.wave_visual_pulse,
                            self.background_intensity,
                            true,
                            self.wave_seed.as_deref(),
                        ))
                    })
                    .when(
                        !(wave_immersive && self.wave_focus_mode) && !now_playing_immersive,
                        |this| this.child(self.render_sidebar(cx)),
                    )
                    .child(
                        div()
                            .v_flex()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .when(!chrome_immersive, |this| this.p_3())
                                    .child(
                                        div()
                                            .size_full()
                                            .when(!chrome_immersive, |this| {
                                                this.rounded_2xl()
                                                    .bg(color_panel2())
                                                    .border_1()
                                                    .border_color(color_border())
                                                    .overflow_hidden()
                                            })
                                            .child({
                                                let virtual_library_tracks = self.page
                                                    == Page::Library
                                                    && self.library_tab == LibraryTab::Tracks;
                                                div()
                                                    .id(self.content_scroll_id())
                                                    .size_full()
                                                    .when(
                                                        !virtual_library_tracks
                                                            && !matches!(
                                                                self.page,
                                                                Page::Search | Page::Settings
                                                            ),
                                                        |this| this.overflow_y_scroll(),
                                                    )
                                                    .child(
                                                        self.render_content(
                                                            window,
                                                            cx,
                                                            window.viewport_size(),
                                                        )
                                                        .with_animation(
                                                            ElementId::NamedInteger(
                                                                "page-transition".into(),
                                                                page_transition_epoch,
                                                            ),
                                                            Animation::new(Duration::from_millis(
                                                                180,
                                                            ))
                                                            .with_easing(ease_out_quint()),
                                                            |content, delta| content.opacity(delta),
                                                        ),
                                                    )
                                            }),
                                    ),
                            )
                            .when_some(track_modal, |this, modal| this.child(modal))
                            .when(self.wave_settings_open && self.page == Page::Home, |this| {
                                this.child(self.render_wave_settings_panel(cx))
                            })
                            .when_some(error_banner, |this, error| {
                                this.child(
                                    div()
                                        .absolute()
                                        .bottom(px(104.))
                                        .left(relative(0.5))
                                        .ml(-px(250.))
                                        .w(px(500.))
                                        .min_h(px(48.))
                                        .h_flex()
                                        .pl_4()
                                        .pr_2()
                                        .py_3()
                                        .rounded_2xl()
                                        .bg(gpui_kit::Hsla {
                                            h: 0.0,
                                            s: 0.0,
                                            l: 26.0 / 255.0,
                                            a: 0.86,
                                        })
                                        .border_1()
                                        .border_color(gpui_kit::Hsla {
                                            h: 0.0,
                                            s: 0.0,
                                            l: 41.0 / 255.0,
                                            a: 1.0,
                                        })
                                        .shadow_lg()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .whitespace_normal()
                                                .text_size(px(14.))
                                                .line_height(px(20.))
                                                .text_color(color_fg().opacity(0.92))
                                                .child(error),
                                        )
                                        .child(
                                            div()
                                                .id("error-notification-close")
                                                .size(px(32.))
                                                .ml_3()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .child(
                                                    Icon::new(IconName::Close)
                                                        .with_size(px(20.))
                                                        .text_color(color_muted()),
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.error = None;
                                                    this.error_at = None;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            })
                            .when_some(notice_banner, |this, notice| {
                                this.child(
                                    div()
                                        .absolute()
                                        .bottom(px(if has_error {
                                            160.0
                                                + (error_estimated_lines.saturating_sub(1) as f32
                                                    * 20.0)
                                        } else {
                                            104.0
                                        }))
                                        .left(relative(0.5))
                                        .ml(-px(250.))
                                        .w(px(500.))
                                        .min_h(px(48.))
                                        .h_flex()
                                        .px_2()
                                        .py_2()
                                        .rounded_2xl()
                                        .bg(gpui_kit::Hsla {
                                            h: 0.0,
                                            s: 0.0,
                                            l: 26.0 / 255.0,
                                            a: 0.86,
                                        })
                                        .border_1()
                                        .border_color(gpui_kit::Hsla {
                                            h: 0.0,
                                            s: 0.0,
                                            l: 41.0 / 255.0,
                                            a: 1.0,
                                        })
                                        .shadow_lg()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .whitespace_normal()
                                                .text_size(px(14.))
                                                .line_height(px(20.))
                                                .text_color(color_fg().opacity(0.92))
                                                .child(notice),
                                        )
                                        .child(
                                            div()
                                                .id("notice-notification-close")
                                                .size(px(32.))
                                                .ml_3()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .child(
                                                    Icon::new(IconName::Close)
                                                        .with_size(px(20.))
                                                        .text_color(color_muted()),
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.notice = None;
                                                    this.notice_at = None;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            }),
                    ),
            )
            .when(!chrome_immersive, |this| {
                this.child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .pb_3()
                        .child(self.render_player(window, cx)),
                )
            })
            .when_some(debug_lines, |this, lines| {
                this.child(
                    div()
                        .absolute()
                        .top(px(76.))
                        .right(px(18.))
                        .px_3()
                        .py_2()
                        .rounded_xl()
                        .bg(color_black().opacity(0.78))
                        .border_1()
                        .border_color(color_fg().opacity(0.08))
                        .text_xs()
                        .text_color(color_accent_text())
                        .child(lines),
                )
            })
            .when_some(context_menu, |this, menu| this.child(menu))
            .when(self.changelog_visible && !self.onboarding_visible, |this| {
                this.child(self.render_changelog_overlay(cx))
            })
            .when(self.onboarding_visible, |this| {
                this.child(self.render_onboarding(cx))
            })
            .when(self.command_palette_visible, |this| {
                this.child(self.render_command_palette(cx))
            })
            .into_any_element()
    }
}

#[cfg(target_os = "macos")]
fn quit_application(_: &QuitApplicationAction, cx: &mut App) {
    cx.quit();
}

#[cfg(target_os = "macos")]
fn hide_application(_: &HideApplicationAction, cx: &mut App) {
    cx.hide();
}

#[cfg(target_os = "macos")]
fn hide_other_applications(_: &HideOthersAction, cx: &mut App) {
    cx.hide_other_apps();
}

#[cfg(target_os = "macos")]
fn with_active_window(cx: &mut App, update: impl FnOnce(&mut Window) + 'static) {
    let window = cx
        .active_window()
        .or_else(|| cx.window_stack().and_then(|stack| stack.into_iter().next()))
        .or_else(|| cx.windows().into_iter().next());
    if let Some(window) = window {
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, _| update(window));
        });
    }
}

#[cfg(target_os = "macos")]
fn minimize_active_window(_: &MinimizeWindowAction, cx: &mut App) {
    with_active_window(cx, |window| window.minimize_window());
}

#[cfg(target_os = "macos")]
fn zoom_active_window(_: &ZoomWindowAction, cx: &mut App) {
    with_active_window(cx, |window| window.zoom_window());
}

#[cfg(target_os = "macos")]
fn toggle_active_window_fullscreen(_: &ToggleFullScreenWindowAction, cx: &mut App) {
    with_active_window(cx, |window| window.toggle_fullscreen());
}

#[cfg(target_os = "macos")]
fn close_active_window(_: &CloseWindowAction, cx: &mut App) {
    with_active_window(cx, |window| window.remove_window());
}

#[cfg(target_os = "macos")]
fn configure_macos_menus(cx: &mut App) {
    cx.set_menus([
        Menu::new("YandexFast").items([
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide YandexFast", HideApplicationAction),
            MenuItem::action("Hide Others", HideOthersAction),
            MenuItem::separator(),
            MenuItem::action("Quit YandexFast", QuitApplicationAction),
        ]),
        Menu::new("File").items([MenuItem::action("Close Window", CloseWindowAction)]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", gpui_kit::component::input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", gpui_kit::component::input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", gpui_kit::component::input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", gpui_kit::component::input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", gpui_kit::component::input::Paste, OsAction::Paste),
            MenuItem::os_action(
                "Select All",
                gpui_kit::component::input::SelectAll,
                OsAction::SelectAll,
            ),
        ]),
        Menu::new("Playback").items([
            MenuItem::action("Play/Pause", TogglePlayback),
            MenuItem::action("Next Track", NextTrackAction),
            MenuItem::action("Previous Track", PreviousTrackAction),
            MenuItem::separator(),
            MenuItem::action("Seek Forward 10 Seconds", SeekForwardAction),
            MenuItem::action("Seek Backward 10 Seconds", SeekBackwardAction),
            MenuItem::separator(),
            MenuItem::action("Like Current Track", LikeCurrentAction),
            MenuItem::action("Radio by Current Track", TrackRadioAction),
            MenuItem::separator(),
            MenuItem::action("Show Queue", ShowQueueAction),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", MinimizeWindowAction),
            MenuItem::action("Zoom", ZoomWindowAction),
            MenuItem::separator(),
            MenuItem::action("Enter Full Screen", ToggleFullScreenWindowAction),
        ]),
    ]);
}

fn main_window_options(cx: &mut App) -> WindowOptions {
    let settings = load_settings();
    let width = if settings.window_width >= 460.0 {
        settings.window_width
    } else {
        1280.0
    };
    let height = if settings.window_height >= 180.0 {
        settings.window_height
    } else {
        800.0
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(width), px(height)),
            cx,
        )),
        window_min_size: Some(size(px(460.), px(180.))),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some("com.yandexfast.app".into()),
        ..TitleBar::window_options()
    }
}

fn open_main_window(cx: &mut App) {
    let options = main_window_options(cx);
    gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| YandexFast::new(window, cx))
    })
    .detach_and_log_err(cx);
}

#[cfg(target_os = "linux")]
fn register_linux_url_scheme() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let applications = PathBuf::from(home).join(".local/share/applications");
    if fs::create_dir_all(&applications).is_err() {
        return;
    }
    let desktop = applications.join("yandexfast.desktop");
    let exec = exe.to_string_lossy().replace(' ', "\\ ");
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=YandexFast\nExec={exec} %u\nNoDisplay=false\nTerminal=false\nMimeType=x-scheme-handler/yandexfast;\nCategories=Audio;Music;\n"
    );
    if fs::read_to_string(&desktop).ok().as_deref() != Some(content.as_str())
        && fs::write(&desktop, content).is_err()
    {
        return;
    }
    // Регистрация локальная для пользователя и обратимая удалением desktop-файла.
    // Ошибки xdg-utils не критичны: файл всё равно остаётся корректной декларацией.
    let _ = std::process::Command::new("update-desktop-database")
        .arg(&applications)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let _ = std::process::Command::new("xdg-mime")
        .args([
            "default",
            "yandexfast.desktop",
            "x-scheme-handler/yandexfast",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

fn register_ui_fonts(cx: &mut App) {
    // DejaVu Sans на Linux и fallback-системные шрифты на других платформах дают
    // широкую, «размытую» типографику, заметно отличающуюся от macOS. Inter держим
    // внутри приложения, чтобы кириллический интерфейс выглядел одинаково на всех ОС.
    static INTER_FONTS: [&[u8]; 4] = [
        include_bytes!("../assets/fonts/Inter-Regular.ttf"),
        include_bytes!("../assets/fonts/Inter-Medium.ttf"),
        include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
        include_bytes!("../assets/fonts/Inter-Bold.ttf"),
    ];
    let fonts = INTER_FONTS
        .iter()
        .map(|bytes| Cow::Borrowed(*bytes))
        .collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("failed to register bundled Inter fonts: {error}");
    }
}

pub fn run() {
    #[cfg(target_os = "linux")]
    register_linux_url_scheme();

    // Linux/Windows передают custom URL как argv при запуске через desktop/реестр;
    // macOS дополнительно присылает повторные открытия через on_open_urls ниже.
    for arg in std::env::args().skip(1) {
        if arg.starts_with("yandexfast://") || parse_yandex_music_link(&arg).is_some() {
            EXTERNAL_URL_EVENTS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(arg);
        }
    }

    let application = gpui_kit::application().with_assets(gpui_kit::assets::AllAssets);
    application.on_open_urls(|urls| {
        let mut pending = EXTERNAL_URL_EVENTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pending.extend(urls);
    });
    #[cfg(target_os = "macos")]
    application.on_reopen(|cx| {
        if cx.windows().is_empty() {
            open_main_window(cx);
        }
    });
    application.run(|cx| {
        gpui_kit::init(cx);
        register_ui_fonts(cx);
        if software_rendering() {
            gpui_kit::base::Theme::global_mut(cx).cursor_blink =
                gpui_kit::base::input::CursorBlink::steady();
        }
        #[cfg(target_os = "macos")]
        {
            cx.on_action(quit_application);
            cx.on_action(hide_application);
            cx.on_action(hide_other_applications);
            cx.on_action(minimize_active_window);
            cx.on_action(zoom_active_window);
            cx.on_action(toggle_active_window_fullscreen);
            cx.on_action(close_active_window);
            cx.bind_keys([
                KeyBinding::new("cmd-q", QuitApplicationAction, None),
                KeyBinding::new("cmd-h", HideApplicationAction, None),
                KeyBinding::new("cmd-alt-h", HideOthersAction, None),
                KeyBinding::new("cmd-w", CloseWindowAction, None),
                KeyBinding::new("cmd-m", MinimizeWindowAction, None),
                KeyBinding::new("cmd-ctrl-f", ToggleFullScreenWindowAction, None),
                KeyBinding::new("cmd-z", gpui_kit::component::input::Undo, None),
                KeyBinding::new("cmd-shift-z", gpui_kit::component::input::Redo, None),
                KeyBinding::new("cmd-x", gpui_kit::component::input::Cut, None),
                KeyBinding::new("cmd-c", gpui_kit::component::input::Copy, None),
                KeyBinding::new("cmd-v", gpui_kit::component::input::Paste, None),
                KeyBinding::new("cmd-a", gpui_kit::component::input::SelectAll, None),
                KeyBinding::new("cmd-1", GoHomeAction, Some("YandexFast")),
                KeyBinding::new("cmd-2", GoWaveAction, Some("YandexFast")),
                KeyBinding::new("cmd-3", GoLibraryAction, Some("YandexFast")),
                KeyBinding::new("cmd-4", GoChartAction, Some("YandexFast")),
                KeyBinding::new("cmd-5", GoSettingsAction, Some("YandexFast")),
                KeyBinding::new("cmd-6", GoStationsAction, Some("YandexFast")),
                KeyBinding::new("cmd-f", FocusSearchAction, Some("YandexFast")),
                KeyBinding::new("cmd-l", LikeCurrentAction, Some("YandexFast")),
                KeyBinding::new("cmd-t", TrackRadioAction, Some("YandexFast")),
                KeyBinding::new("cmd-k", CommandPaletteAction, Some("YandexFast")),
            ]);
        }
        cx.bind_keys([
            KeyBinding::new("ctrl-space", TogglePlayback, Some("YandexFast")),
            KeyBinding::new("ctrl-right", NextTrackAction, Some("YandexFast")),
            KeyBinding::new("ctrl-left", PreviousTrackAction, Some("YandexFast")),
            KeyBinding::new("ctrl-shift-right", SeekForwardAction, Some("YandexFast")),
            KeyBinding::new("ctrl-shift-left", SeekBackwardAction, Some("YandexFast")),
            KeyBinding::new("ctrl-up", VolumeUpAction, Some("YandexFast")),
            KeyBinding::new("ctrl-down", VolumeDownAction, Some("YandexFast")),
            KeyBinding::new("ctrl-m", MuteAction, Some("YandexFast")),
            KeyBinding::new("ctrl-shift-s", ToggleShuffleAction, Some("YandexFast")),
            KeyBinding::new("ctrl-shift-r", CycleRepeatAction, Some("YandexFast")),
            KeyBinding::new("ctrl-1", GoHomeAction, Some("YandexFast")),
            KeyBinding::new("ctrl-2", GoWaveAction, Some("YandexFast")),
            KeyBinding::new("ctrl-3", GoLibraryAction, Some("YandexFast")),
            KeyBinding::new("ctrl-4", GoChartAction, Some("YandexFast")),
            KeyBinding::new("ctrl-5", GoSettingsAction, Some("YandexFast")),
            KeyBinding::new("ctrl-6", GoStationsAction, Some("YandexFast")),
            KeyBinding::new("ctrl-l", LikeCurrentAction, Some("YandexFast")),
            KeyBinding::new("ctrl-t", TrackRadioAction, Some("YandexFast")),
            KeyBinding::new("ctrl-f", FocusSearchAction, Some("YandexFast")),
            KeyBinding::new("ctrl-q", ShowQueueAction, Some("YandexFast")),
            KeyBinding::new("ctrl-b", BookmarkCurrentAction, Some("YandexFast")),
            KeyBinding::new("ctrl-tab", CycleSearchFilterAction, Some("YandexFast")),
            KeyBinding::new("ctrl-[", SpeedDownAction, Some("YandexFast")),
            KeyBinding::new("ctrl-]", SpeedUpAction, Some("YandexFast")),
            KeyBinding::new("ctrl-k", CommandPaletteAction, Some("YandexFast")),
            KeyBinding::new("ctrl-n", CommandPaletteNextAction, Some("YandexFast")),
            KeyBinding::new("ctrl-p", CommandPalettePreviousAction, Some("YandexFast")),
            KeyBinding::new("up", ListUpAction, Some("YandexFast")),
            KeyBinding::new("down", ListDownAction, Some("YandexFast")),
            KeyBinding::new("enter", ListActivateAction, Some("YandexFast")),
            KeyBinding::new("ctrl-enter", ListPlayNextAction, Some("YandexFast")),
            KeyBinding::new("shift-enter", ListQueueEndAction, Some("YandexFast")),
            KeyBinding::new("ctrl-shift-l", ListLikeAction, Some("YandexFast")),
            KeyBinding::new("escape", CloseOverlayAction, Some("YandexFast")),
        ]);
        #[cfg(target_os = "macos")]
        configure_macos_menus(cx);
        open_main_window(cx);
    });
}
#[cfg(test)]
mod tests {
    use super::{
        account_subscription_summary, analyze_cover_palette, kazakh_text, parse_csv_line,
        playback_quality_badge, playlist_csv, rate_limited, seed_hue, stream_quality_key,
        track_from_csv_cells, uzbek_text, wave_aura_animation_enabled, wave_aura_dynamics,
        wave_aura_svg, wave_dark_chrome, AnimationQuality, InterfaceLanguage, Page, WaveAuraLayer,
    };

    #[test]
    fn interface_language_resolves_new_and_legacy_settings() {
        assert_eq!(
            InterfaceLanguage::resolve("", false),
            InterfaceLanguage::Russian
        );
        assert_eq!(
            InterfaceLanguage::resolve("", true),
            InterfaceLanguage::English
        );
        assert_eq!(
            InterfaceLanguage::resolve("kk", false),
            InterfaceLanguage::Kazakh
        );
        assert_eq!(
            InterfaceLanguage::resolve("uz", true),
            InterfaceLanguage::Uzbek
        );
    }

    #[test]
    fn kazakh_and_uzbek_cover_core_navigation() {
        for russian in [
            "Поиск",
            "Моя волна",
            "Станции",
            "Для вас",
            "Моя коллекция",
            "Настройки",
            "Плейлисты",
        ] {
            assert!(kazakh_text(russian).is_some(), "kazakh missing {russian}");
            assert!(uzbek_text(russian).is_some(), "uzbek missing {russian}");
        }
        assert_eq!(kazakh_text("Настройки"), Some("Баптаулар"));
        assert_eq!(uzbek_text("Настройки"), Some("Sozlamalar"));
    }

    #[test]
    fn stream_quality_key_distinguishes_all_three_modes() {
        assert_eq!(stream_quality_key("42", true, false), "42:lossless");
        assert_eq!(stream_quality_key("42", false, false), "42:nq");
        assert_eq!(stream_quality_key("42", false, true), "42:lq");
    }

    #[test]
    fn playback_quality_badge_distinguishes_lossless_and_hq() {
        assert_eq!(playback_quality_badge(""), None);
        assert_eq!(
            playback_quality_badge("lossless · flac · 900 kbps"),
            Some(("FLAC", true))
        );
        assert_eq!(
            playback_quality_badge("hq · mp3 · 320 kbps"),
            Some(("HQ", false))
        );
        assert_eq!(
            playback_quality_badge("nq · mp3 · 192 kbps"),
            Some(("NQ", false))
        );
        assert_eq!(
            playback_quality_badge("lq · aac · 64 kbps"),
            Some(("LQ", false))
        );
    }

    #[test]
    fn fallback_plus_subscription_hides_synthetic_expiry() {
        let account = crate::api::Account {
            plus: true,
            subscription_product: "subscription".into(),
            subscription_expires: "2026-12-29T00:00:00+00:00".into(),
            subscription_is_fallback: true,
            ..Default::default()
        };
        assert_eq!(account_subscription_summary(&account), "Plus");

        let real = crate::api::Account {
            subscription_is_fallback: false,
            ..account
        };
        assert!(account_subscription_summary(&real).contains("до 2026-12-29"));
    }

    #[test]
    fn wave_visual_envelope_is_rate_limited_in_both_directions() {
        assert_eq!(rate_limited(0.0, 1.0, 0.35, 0.18, 0.1), 0.035);
        assert_eq!(rate_limited(1.0, 0.0, 0.35, 0.18, 0.1), 0.982);
        assert_eq!(rate_limited(0.99, 1.0, 0.35, 0.18, 1.0), 1.0);
        assert_eq!(rate_limited(0.5, 0.5, 0.35, 0.18, 0.1), 0.5);
    }

    #[test]
    fn wave_aura_layers_are_preblurred_embedded_raster_masks() {
        for layer in [
            WaveAuraLayer::Haze,
            WaveAuraLayer::Base,
            WaveAuraLayer::WispsA,
            WaveAuraLayer::WispsB,
        ] {
            let svg = std::str::from_utf8(wave_aura_svg(layer)).unwrap();
            assert!(svg.contains("<svg"));
            assert!(svg.contains("data:image/webp;base64,"));
            assert!(!svg.contains("feGaussianBlur"));
            assert!(!svg.contains("<path"));
        }
    }

    #[test]
    fn wave_aura_dynamics_visibly_follow_frequency_bands() {
        let quiet = wave_aura_dynamics(true, (0.0, 0.0, 0.0), 1.0, 0.0);
        let loud = wave_aura_dynamics(true, (1.0, 1.0, 1.0), 1.0, 1.0);
        assert!(loud.haze_scale > quiet.haze_scale + 0.07);
        assert!(loud.base_scale > quiet.base_scale + 0.12);
        assert!(loud.wisps_scale > quiet.wisps_scale + 0.14);
        assert!(loud.base_alpha > quiet.base_alpha + 0.3);
        assert!(loud.wisps_alpha > quiet.wisps_alpha + 0.3);
        assert!(loud.pulse_alpha > quiet.pulse_alpha + 0.3);
    }

    #[test]
    fn cover_palette_is_decoded_by_content_not_extension() {
        let path = std::env::temp_dir().join(format!(
            "yandexfast-palette-test-{}.img",
            std::process::id()
        ));
        let png_path = path.with_extension("png");
        let image = image::RgbImage::from_pixel(24, 24, image::Rgb([224, 32, 48]));
        image.save(&png_path).unwrap();
        std::fs::copy(&png_path, &path).unwrap();
        let _ = std::fs::remove_file(&png_path);
        let palette = analyze_cover_palette(&path).expect("palette");
        let _ = std::fs::remove_file(&path);
        assert!(palette.h < 0.04 || palette.h > 0.96, "hue: {}", palette.h);
        assert!(palette.s >= 0.48);
    }

    #[test]
    fn wave_aura_is_static_without_playback_or_in_eco() {
        assert!(!wave_aura_animation_enabled(
            false,
            AnimationQuality::Balanced
        ));
        assert!(!wave_aura_animation_enabled(true, AnimationQuality::Eco));
        assert!(wave_aura_animation_enabled(
            true,
            AnimationQuality::Balanced
        ));

        let paused = wave_aura_dynamics(false, (1.0, 1.0, 1.0), 1.0, 1.0);
        assert_eq!(paused.energy, 0.0);
        assert_eq!(paused.bass, 0.0);
        assert_eq!(paused.base_scale, 1.0);
        assert!(paused.base_alpha < 0.2);
    }

    #[test]
    fn wave_aura_transient_pulse_adds_visible_attack() {
        let sustained = wave_aura_dynamics(true, (0.45, 0.35, 0.2), 1.0, 0.0);
        let attack = wave_aura_dynamics(true, (0.45, 0.35, 0.2), 1.0, 1.0);
        assert!(attack.base_scale > sustained.base_scale + 0.07);
        assert!(attack.wisps_scale > sustained.wisps_scale + 0.09);
        assert!(attack.pulse_alpha > sustained.pulse_alpha + 0.25);
    }

    #[test]
    fn wave_mood_hues_are_explicit_and_distinct() {
        let hues = [
            seed_hue("mood:energetic"),
            seed_hue("mood:calm"),
            seed_hue("mood:happy"),
            seed_hue("genre:electronic"),
        ];
        for (index, hue) in hues.iter().enumerate() {
            assert!((0.0..1.0).contains(hue));
            for other in &hues[index + 1..] {
                assert!((hue - other).abs() > 0.05);
            }
        }
    }

    #[test]
    fn mini_player_uses_themed_chrome_even_from_wave() {
        assert!(wave_dark_chrome(Page::Wave, false));
        assert!(!wave_dark_chrome(Page::Wave, true));
        assert!(!wave_dark_chrome(Page::Home, false));
    }

    #[test]
    fn playlist_csv_roundtrip_preserves_commas_and_ids() {
        let track = crate::api::Track {
            id: "42".into(),
            title: "Привет, \"музыка\"".into(),
            artists: vec!["Артист Один".into(), "Артист Два".into()],
            artist_ids: Vec::new(),
            album_id: "77".into(),
            album_title: "Альбом, с запятой".into(),
            duration_ms: 123_000,
            cover_uri: String::new(),
            available: true,
            lyrics_available: false,
            explicit: false,
            content_type: String::new(),
            remember_position: false,
            stream_position_sec: None,
            stream_finished: false,
        };
        let csv = playlist_csv(&[track]);
        let cells = parse_csv_line(csv.lines().nth(1).unwrap());
        let parsed = track_from_csv_cells(&cells).expect("csv track");
        assert_eq!(parsed.id, "42");
        assert_eq!(parsed.album_id, "77");
        assert_eq!(parsed.title, "Привет, \"музыка\"");
        assert_eq!(parsed.album_title, "Альбом, с запятой");
        assert_eq!(parsed.duration_ms, 123_000);
    }
}
