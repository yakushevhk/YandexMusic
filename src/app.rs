//! Графический интерфейс неофициального клиента YandexFast на базе Rust и GPUI Kit.
//! Поддерживает стриминг, «Мою волну», поиск, библиотеку, тексты песен и нативное меню macOS.

use crate::api::*;
use crate::global_hotkeys::{GlobalHotkeyAction, GlobalHotkeys};
use crate::local::{self, HistoryEntry, ListeningStats};
use crate::media::MediaIntegration;
use crate::player::{AudioData, PlayerEvent, PlayerHandle};
use crate::text::{humanize_error, parse_lrc, plain_lyric_lines, LyricLine};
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
use gpui_kit::component::{Icon, Sizable, StyledExt, Theme, ThemeMode, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rand::seq::SliceRandom;
use rodio::Source as _;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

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
    l: 0.015,
    a: 1.0,
};
const SCRIM_BLACK: gpui_kit::Hsla = gpui_kit::Hsla {
    h: 0.0,
    s: 0.0,
    l: 0.015,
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
        h: 0.145,
        s: 1.0,
        l: 0.52,
        a: 1.0,
    }
}

fn color_accent_text() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.145,
        s: 1.0,
        l: if light_theme() { 0.25 } else { 0.52 },
        a: 1.0,
    }
}

fn color_black() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.955 } else { 0.015 },
        a: 1.0,
    }
}

fn color_panel() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.9 } else { 0.065 },
        a: 1.0,
    }
}

fn color_panel2() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.985 } else { 0.11 },
        a: 1.0,
    }
}

fn color_border() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.0 } else { 1.0 },
        a: 0.09,
    }
}

fn color_fg() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.08 } else { 0.96 },
        a: 1.0,
    }
}

fn color_muted() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.34 } else { 0.65 },
        a: 1.0,
    }
}

fn color_dim() -> gpui_kit::Hsla {
    gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: if light_theme() { 0.44 } else { 0.52 },
        a: 1.0,
    }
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
        MiniPlayerAction,
        ListUpAction,
        ListDownAction,
        ListActivateAction,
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
    PlayerOverflow {
        micro: bool,
    },
}

#[derive(Clone)]
struct ContextMenuState {
    x: f32,
    y: f32,
    target: ContextMenuTarget,
}

#[derive(Clone)]
struct NavEntry {
    page: Page,
    detail: Option<DetailData>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PlaylistExport {
    app: String,
    version: String,
    title: String,
    exported_at: String,
    tracks: Vec<Track>,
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
    Eco,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum AnimationStyle {
    #[default]
    Nebula,
    Aurora,
    Comet,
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
#[serde(rename_all = "lowercase")]
enum EqPreset {
    #[default]
    Flat,
    Bass,
    Vocal,
    Treble,
}

impl EqPreset {
    fn gains_db(self) -> [f32; 3] {
        match self {
            Self::Flat => [0.0, 0.0, 0.0],
            Self::Bass => [4.0, 0.0, -1.0],
            Self::Vocal => [-1.0, 3.0, 1.0],
            Self::Treble => [-1.0, 0.0, 4.0],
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

#[derive(Clone, Serialize, Deserialize)]
struct AppSettings {
    lossless: bool,
    volume: f32,
    #[serde(default)]
    animation_quality: AnimationQuality,
    #[serde(default)]
    animation_style: AnimationStyle,
    #[serde(default = "default_playback_speed")]
    playback_speed: f32,
    #[serde(default)]
    eq_preset: EqPreset,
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
    last_changelog_version: String,
    #[serde(default)]
    onboarding_seen: bool,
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
    compact_sidebar: bool,
    #[serde(default)]
    compact_tracklist: bool,
    #[serde(default = "default_true")]
    shortcut_hints: bool,
    #[serde(default)]
    player_bar_visual: PlayerBarVisual,
    #[serde(default = "default_true")]
    auto_update: bool,
    #[serde(default)]
    window_width: f32,
    #[serde(default)]
    window_height: f32,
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
    [
        "search", "wave", "stations", "home", "library", "chart", "settings",
    ]
    .iter()
    .map(|key| (*key).to_string())
    .collect()
}

fn normalized_sidebar_order(saved: &[String]) -> Vec<String> {
    let defaults = default_sidebar_order();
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
            volume: 0.82,
            animation_quality: AnimationQuality::Auto,
            animation_style: AnimationStyle::Nebula,
            playback_speed: 1.0,
            eq_preset: EqPreset::Flat,
            crossfade_enabled: true,
            crossfade_seconds: 0.7,
            prefetch_mode: PrefetchMode::Balanced,
            background_intensity: 1.0,
            sidebar_order: default_sidebar_order(),
            pinned_playlists: Vec::new(),
            last_changelog_version: String::new(),
            onboarding_seen: false,
            english_ui: false,
            light_theme: false,
            debug_overlay: false,
            output_device: None,
            mini_player: false,
            compact_sidebar: false,
            compact_tracklist: false,
            shortcut_hints: true,
            player_bar_visual: PlayerBarVisual::Waveform,
            auto_update: true,
            window_width: 1280.0,
            window_height: 820.0,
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
    beat_ms: Option<u64>,
}

impl AudioEnvelope {
    fn level(&self, values: &[f32], position: f64, offset: isize) -> f32 {
        if values.is_empty() || self.fps <= 0.0 {
            return 0.32;
        }
        let center = (position.max(0.0) * self.fps as f64) as isize + offset;
        let index = center.clamp(0, values.len().saturating_sub(1) as isize) as usize;
        values[index]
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
    command_input: Entity<InputState>,
    command_palette_visible: bool,
    context_menu: Option<ContextMenuState>,
    mini_player: bool,
    mini_player_requested: bool,
    normal_window_size: Option<Size<Pixels>>,
    window_width: f32,
    window_height: f32,
    observed_window_size: Option<(u32, u32)>,
    window_size_changed_at: Option<Instant>,
    shortcut_hint_mode: Option<ShortcutHintMode>,
    shortcut_hints_since: Option<Instant>,
    playlist_input: Entity<InputState>,
    import_input: Entity<InputState>,
    detail_filter_input: Entity<InputState>,
    volume_slider: Entity<SliderState>,
    seek_slider: Entity<SliderState>,
    token: String,
    account: Option<Account>,
    page: Page,
    page_transition_epoch: u64,
    return_page: Page,
    nav_history: Vec<NavEntry>,
    nav_forward: Vec<NavEntry>,
    library_tab: LibraryTab,
    podcast_filter: PodcastShelfFilter,
    query: String,
    search_generation: u64,
    detail_generation: u64,
    connecting: bool,
    home_loading: bool,
    library_loading: bool,
    library_generation: u64,
    liked_tracks_loading: bool,
    liked_tracks_autoplay_pending: bool,
    liked_tracks_retry_after: Option<Instant>,
    liked_tracks_scroll: UniformListScrollHandle,
    search_loading: bool,
    detail_loading: bool,
    wave_loading: bool,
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
    wave_batch_by_track: HashMap<String, String>,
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
    animation_quality: AnimationQuality,
    animation_style: AnimationStyle,
    cover_palette: Option<gpui_kit::Hsla>,
    cover_palette_track_id: Option<String>,
    playback_speed: f32,
    eq_preset: EqPreset,
    crossfade_enabled: bool,
    crossfade_seconds: f32,
    prefetch_mode: PrefetchMode,
    background_intensity: f32,
    crossfade_triggered_generation: u64,
    sleep_timer: Option<SleepTimer>,
    history: Vec<HistoryEntry>,
    stats: ListeningStats,
    recent_searches: Vec<String>,
    similar_tracks: Vec<Track>,
    similar_tracks_track_id: Option<String>,
    similar_tracks_loading: bool,
    bookmarks: HashMap<String, Vec<f64>>,
    sidebar_order: Vec<String>,
    pinned_playlists: Vec<String>,
    last_changelog_version: String,
    changelog_visible: bool,
    onboarding_seen: bool,
    onboarding_visible: bool,
    english_ui: bool,
    light_theme: bool,
    debug_overlay: bool,
    debug_frame_count: u32,
    debug_fps: f32,
    debug_cpu_percent: Option<f32>,
    debug_memory_mb: Option<f32>,
    debug_measured_at: Instant,
    output_device: Option<String>,
    output_devices: Vec<(String, bool)>,
    compact_sidebar: bool,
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
        .text_xl()
        .font_semibold()
        .text_color(color_fg())
        .child(title.into())
}

fn muted(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color_muted()).child(text.into())
}

fn skeleton_bar(width: f32, height: f32, opacity: f32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .rounded_full()
        .bg(color_fg().opacity(opacity))
}

fn skeleton_track_rows(count: usize) -> Div {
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
}

fn skeleton_cards(count: usize) -> Div {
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
        after: (active + 1..timed.len().min(active + 4))
            .map(|index| timed[index].text.clone())
            .collect(),
        line_progress,
    })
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
        after,
        line_progress,
    } = window;
    let side_size = if short_layout { 11.5 } else { 12.5 };
    let side_line = |text: String, opacity: f32| {
        div()
            .w_full()
            .text_center()
            .truncate()
            .text_size(px(side_size))
            .line_height(px(side_size + 4.0))
            .text_color(color_fg().opacity(opacity))
            .child(text)
    };
    div()
        .v_flex()
        .w_full()
        .max_w(px(max_width))
        .items_center()
        .gap_1()
        .px_4()
        .py_3()
        .rounded_3xl()
        .bg(color_black().opacity(0.24))
        .border_1()
        .border_color(color_fg().opacity(0.07))
        .children({
            before
                .iter()
                .enumerate()
                // В коротком layout мини-karaoke — одна чистая активная строка,
                // а не стена мелкого текста. Полный контекст остаётся на странице lyrics.
                .filter(|_| !short_layout)
                .map(|(index, line)| side_line(line.clone(), 0.25 + index as f32 * 0.17))
        })
        .child(
            div()
                .v_flex()
                .w_full()
                .gap_1()
                .child({
                    let words: Vec<String> =
                        current.split_whitespace().map(str::to_string).collect();
                    let word_count = words.len().max(1) as f32;
                    div()
                        .h_flex()
                        .w_full()
                        .flex_wrap()
                        .justify_center()
                        .gap_1()
                        .children(words.into_iter().enumerate().map(|(index, word)| {
                            let word_progress =
                                (line_progress * word_count - index as f32).clamp(0.0, 1.0);
                            div()
                                .text_size(px(current_size))
                                .line_height(px(current_size + 5.0))
                                .font_bold()
                                .text_color(if word_progress >= 0.92 {
                                    color_accent_text()
                                } else if word_progress > 0.0 {
                                    color_accent_text().opacity(0.58)
                                } else {
                                    color_fg().opacity(0.42)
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
                            .bg(color_fg().opacity(0.12))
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
                .take(if short_layout { 0 } else { 2 })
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
            color_yellow().opacity(0.16)
        } else {
            color_black().opacity(0.24)
        })
        .border_1()
        .border_color(if emphasized {
            color_yellow().opacity(0.34)
        } else {
            color_fg().opacity(0.08)
        })
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).small().text_color(if emphasized {
            color_accent_text()
        } else {
            color_fg().opacity(0.78)
        }))
        .hover(|this| {
            this.bg(if emphasized {
                color_yellow().opacity(0.22)
            } else {
                color_fg().opacity(0.1)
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

fn empty_state(title: &str, body: &str) -> Div {
    div()
        .v_flex()
        .w_full()
        .gap_2()
        .p_5()
        .rounded_2xl()
        .bg(color_panel().opacity(0.62))
        .border_1()
        .border_color(color_border())
        .child(
            div()
                .font_semibold()
                .text_color(color_fg())
                .child(title.to_string()),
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

fn panel_background() -> Background {
    linear_gradient(
        150.,
        linear_color_stop(color_panel2().opacity(0.92), 0.),
        linear_color_stop(color_panel().opacity(0.92), 1.),
    )
}

fn visualizer(id: &'static str, paused: bool, quality: AnimationQuality) -> AnyElement {
    let frame = div().h_flex().h(px(22.)).items_end().gap(px(3.));
    if paused || quality != AnimationQuality::Full {
        let bars: Vec<Div> = (0..7)
            .map(|index| {
                div()
                    .w(px(3.))
                    .h(px(4.0 + index as f32 % 2.0))
                    .rounded_full()
                    .bg(color_dim())
            })
            .collect();
        return frame.children(bars).into_any_element();
    }

    let max_fps = match quality {
        AnimationQuality::Full => 10.0,
        _ => 6.0,
    };
    frame
        .with_animation(
            id,
            Animation::new(Duration::from_millis(1150))
                .repeat_synced()
                .with_max_fps(max_fps),
            move |this, delta| {
                let phase = delta * std::f32::consts::TAU;
                let bars: Vec<Div> = (0..7)
                    .map(|index| {
                        let offset = index as f32 * 0.73;
                        let primary =
                            ((phase * (1.0 + index as f32 * 0.06)) + offset).sin() * 0.5 + 0.5;
                        let shimmer = ((phase * 2.0) + index as f32 * 0.39).cos() * 0.5 + 0.5;
                        let height = 5.0 + primary * 13.0 + shimmer * 4.0;
                        div()
                            .w(px(3.))
                            .h(px(height))
                            .rounded_full()
                            .bg(color_yellow().opacity(0.68 + primary * 0.32))
                    })
                    .collect();
                this.children(bars)
            },
        )
        .into_any_element()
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

fn hsl_css(color: gpui_kit::Hsla) -> String {
    let chroma = (1.0 - (2.0 * color.l - 1.0).abs()) * color.s;
    let hue = color.h * 6.0;
    let x = chroma * (1.0 - ((hue % 2.0) - 1.0).abs());
    let (red, green, blue) = match hue as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let lightness = color.l - chroma / 2.0;
    format!(
        "#{:02x}{:02x}{:02x}",
        ((red + lightness) * 255.0).round() as u8,
        ((green + lightness) * 255.0).round() as u8,
        ((blue + lightness) * 255.0).round() as u8,
    )
}

fn wave_blob_svg(opacity: f32) -> Vec<u8> {
    // GPUI uses SVG luminance/alpha as a monochrome mask; the element's text color supplies the tint.
    // Multiple soft ellipses make the shape read as an irregular Gaussian cloud rather than a flat circle.
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><defs><radialGradient id="g"><stop offset="0%" stop-color="#fff" stop-opacity="{opacity:.2}"/><stop offset="34%" stop-color="#fff" stop-opacity="{high:.2}"/><stop offset="62%" stop-color="#fff" stop-opacity="{mid:.2}"/><stop offset="100%" stop-color="#fff" stop-opacity="0"/></radialGradient></defs><ellipse cx="50" cy="50" rx="42" ry="32" fill="url(#g)" transform="rotate(-13 50 50)"/><ellipse cx="38" cy="43" rx="22" ry="16" fill="url(#g)" opacity="0.72" transform="rotate(21 38 43)"/><ellipse cx="64" cy="58" rx="24" ry="17" fill="url(#g)" opacity="0.58" transform="rotate(-28 64 58)"/></svg>"##,
        opacity = opacity,
        high = opacity * 0.72,
        mid = opacity * 0.28,
    )
    .into_bytes()
}

fn wave_dot_svg(color: gpui_kit::Hsla, opacity: f32) -> Vec<u8> {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="{}" opacity="{:.2}"/></svg>"#,
        hsl_css(color),
        opacity,
    )
    .into_bytes()
}

fn wave_drift(
    period_ms: u64,
    dx: f32,
    dy: f32,
    scale: f32,
    alpha: f32,
    max_fps: f32,
) -> gpui_kit::TimedTransformation {
    gpui_kit::TimedTransformation::new(Duration::from_millis(period_ms))
        .from(
            gpui_kit::Transformation::translate(point(px(-dx), px(-dy)))
                .with_scaling(size(scale * 0.94, scale * 0.94))
                .with_rotation(gpui_kit::radians(-0.045))
                .with_alpha(alpha * 0.72),
        )
        .to(gpui_kit::Transformation::translate(point(px(dx), px(dy)))
            .with_scaling(size(scale * 1.06, scale * 1.06))
            .with_rotation(gpui_kit::radians(0.045))
            .with_alpha(alpha))
        .with_easing(gpui_kit::Easing::EaseInOut)
        .alternate()
        .with_max_fps(max_fps)
}

fn nebula_beat(
    period_ms: u64,
    scale: f32,
    alpha: f32,
    max_fps: f32,
) -> gpui_kit::TimedTransformation {
    gpui_kit::TimedTransformation::new(Duration::from_millis(period_ms))
        .from(
            gpui_kit::Transformation::default()
                .with_scaling(size(scale * 0.92, scale * 0.92))
                .with_alpha(alpha * 0.58),
        )
        .to(gpui_kit::Transformation::default()
            .with_scaling(size(scale * 1.1, scale * 1.1))
            .with_alpha(alpha))
        .with_scale_easing(gpui_kit::Easing::Heartbeat)
        .with_alpha_easing(gpui_kit::Easing::Heartbeat)
        .with_max_fps(max_fps)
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
    let image =
        image::open(path)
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
    let hash = seed.bytes().fold(0_u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    (hash % 360) as f32 / 360.0
}

#[allow(clippy::too_many_arguments)]
fn wave_particles(
    active: bool,
    quality: AnimationQuality,
    viewport_width: f32,
    viewport_height: f32,
    style: AnimationStyle,
    palette: Option<gpui_kit::Hsla>,
    beat_ms: Option<u64>,
    bands: (f32, f32, f32),
    intensity: f32,
    mood_seed: Option<&str>,
) -> AnyElement {
    let intensity = intensity.clamp(0.35, 1.35);
    let (low_band, mid_band, high_band) = bands;
    let energy = (low_band * 0.48 + mid_band * 0.34 + high_band * 0.18).clamp(0.0, 1.0);
    let yellow = gpui_kit::Hsla {
        h: 0.135,
        s: 1.0,
        l: 0.56,
        a: 1.0,
    };
    let amber = gpui_kit::Hsla {
        h: 0.075,
        s: 1.0,
        l: 0.55,
        a: 1.0,
    };
    let coral = gpui_kit::Hsla {
        h: 0.025,
        s: 0.95,
        l: 0.57,
        a: 1.0,
    };
    let magenta = gpui_kit::Hsla {
        h: 0.875,
        s: 0.92,
        l: 0.57,
        a: 1.0,
    };
    let purple = gpui_kit::Hsla {
        h: 0.735,
        s: 0.82,
        l: 0.55,
        a: 1.0,
    };
    let blue = gpui_kit::Hsla {
        h: 0.62,
        s: 0.88,
        l: 0.56,
        a: 1.0,
    };

    let seed_accent = mood_seed.map(|seed| gpui_kit::Hsla {
        h: seed_hue(seed),
        s: 0.92,
        l: 0.57,
        a: 1.0,
    });
    // У explicit mood/genre/activity-станций характер сцены важнее случайной
    // палитры очередной обложки: иначе «Спокойствие» может остаться красным от
    // прошлого трека. Для обычной пользовательской Волны обложка по-прежнему важнее.
    let station_seed_accent = mood_seed
        .filter(|seed| {
            seed.starts_with("mood:") || seed.starts_with("genre:") || seed.starts_with("activity:")
        })
        .and(seed_accent);
    let accent = station_seed_accent
        .or(palette)
        .or(seed_accent)
        .unwrap_or(yellow);
    let scene_colors = wave_scene_colors(
        accent,
        [blue, purple, yellow, magenta, coral, amber],
        palette.is_some() || seed_accent.is_some(),
    );

    // Все шесть цветов уже находятся в одной статической baked texture. Это и есть
    // основной фон; он не создаёт ни continuous SVG rasterization, ни несколько
    // полупрозрачных full-screen passes на каждый кадр.
    let scene_texture = wave_scene_texture(&scene_colors, style);
    let scene_key = scene_texture
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("wave-scene")
        .to_string();
    let scene_opacity = (if active { 0.76 } else { 0.62 } * intensity).clamp(0.14, 0.9);
    // При смене обложки/станции baked scene плавно проявляется за 600 мс.
    // Старая текстура не перерисовывается каждый кадр: анимация меняет только opacity
    // уже готового bitmap, поэтому плавность почти бесплатна для GPU/CPU.
    thread_local! {
        static LAST_SCENE_TEXTURE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }
    let previous_scene = LAST_SCENE_TEXTURE.with(|last| {
        let mut last = last.borrow_mut();
        if last.as_ref() == Some(&scene_texture) {
            None
        } else {
            last.replace(scene_texture.clone())
        }
    });
    let scene = img(scene_texture)
        .absolute()
        .inset_0()
        .size_full()
        .object_fit(ObjectFit::Cover)
        .with_animation(
            scene_key.clone(),
            Animation::new(Duration::from_millis(600)).with_max_fps(24.0),
            move |scene, delta| scene.opacity(scene_opacity * delta),
        );
    let mut children: Vec<AnyElement> = Vec::new();
    if let Some(previous_scene) = previous_scene {
        let previous_key = format!("{}-out", scene_key);
        // Старая сцена не исчезает резко: один уже готовый bitmap уходит в ноль,
        // пока новый проявляется поверх. Перерисовки пикселей при этом нет — меняется
        // только opacity, поэтому crossfade остаётся дешёвым даже в Balanced/Auto.
        children.push(
            img(previous_scene)
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover)
                .with_animation(
                    previous_key,
                    Animation::new(Duration::from_millis(600)).with_max_fps(24.0),
                    move |scene, delta| {
                        scene.opacity(scene_opacity * (1.0 - delta).clamp(0.0, 1.0))
                    },
                )
                .into_any_element(),
        );
    }
    children.push(scene.into_any_element());

    // Видимое движение делается не перерисовкой огромного фона, а композитингом
    // двух уже растрированных мягких SVG-слоёв. Они меняют только transform/alpha,
    // поэтому на GPU дают живой переливающийся фон почти бесплатно, а на software
    // rendering Auto остаётся Eco и не включает эту непрерывную анимацию.
    let motion_enabled = matches!(quality, AnimationQuality::Full | AnimationQuality::Balanced);
    if motion_enabled {
        let motion_fps = if quality == AnimationQuality::Full {
            8.0
        } else {
            4.0
        };
        let layer_alpha =
            (if active { 0.15 + energy * 0.04 } else { 0.11 } * intensity).clamp(0.07, 0.22);
        let aurora_scale = 1.72;
        let accent_warm = shift_hue(accent, -0.075);
        let accent_cool = shift_hue(accent, 0.085);
        let layers = [
            (accent_warm, 0.08, 0.1, 0.48, 0.4, 19_400, 34.0, 26.0),
            (accent_cool, 0.46, 0.02, 0.44, 0.38, 15_600, 28.0, -34.0),
        ];
        for (index, (color, x, y, width_factor, height_factor, period, dx, dy)) in
            layers.into_iter().enumerate()
        {
            let width = viewport_width * width_factor / aurora_scale;
            let height = viewport_height * height_factor / aurora_scale;
            let mask_alpha = 0.72;
            let data = wave_blob_svg(mask_alpha);
            let layer = svg()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(px(width.max(120.0)))
                .h(px(height.max(100.0)))
                .data(&data)
                .text_color(color.opacity((layer_alpha / mask_alpha).clamp(0.0, 1.0)));
            let layer = layer.with_timed_transformation(wave_drift(
                period + index as u64 * 260,
                dx,
                dy,
                aurora_scale,
                1.0,
                motion_fps,
            ));
            children.push(layer.into_any_element());
        }
    }

    let viewport_basis = viewport_width.max(viewport_height * 1.45);
    let heartbeat_fps = match quality {
        AnimationQuality::Full => 15.0,
        AnimationQuality::Balanced => 8.0,
        AnimationQuality::Eco | AnimationQuality::Auto => 0.0,
    };
    // Один меньший accent-sprite остаётся живым и beat-synced. Он намеренно не
    // растрируется в полном размере: облако мягкое, поэтому upscale через GPU
    // неотличим визуально, но существенно дешевле по памяти и fill-rate.
    let raster_scale = 2.0;
    let full_width = viewport_basis * 0.54;
    let full_height = full_width * 0.78;
    let draw_width = full_width / raster_scale;
    let draw_height = full_height / raster_scale;
    let origin_x = 0.22 + (full_width - draw_width) * 0.5 / viewport_width.max(1.0);
    let origin_y = 0.12 + (full_height - draw_height) * 0.5 / viewport_height.max(1.0);
    let mask_alpha = 0.8;
    let pulse_alpha = if active {
        ((0.3 + energy * 0.28 + low_band * 0.08) * intensity).clamp(0.2, 0.76)
    } else {
        0.22
    };
    let pulse_data = wave_blob_svg(mask_alpha);
    let pulse = svg()
        .absolute()
        .left(relative(origin_x))
        .top(relative(origin_y))
        .w(px(draw_width))
        .h(px(draw_height))
        .data(&pulse_data)
        .text_color(accent.opacity((pulse_alpha / mask_alpha).clamp(0.0, 1.0)));
    let pulse = if active && quality == AnimationQuality::Full {
        // Период берётся из автокорреляции аудио. Это не фазовый beat-sync,
        // но пульс всё же следует реальному темпу трека, а не мерцает случайно.
        pulse.with_timed_transformation(nebula_beat(
            beat_ms
                .map(|period| period.saturating_mul(2))
                .unwrap_or(1_080),
            raster_scale,
            0.9,
            heartbeat_fps,
        ))
    } else {
        pulse.with_transformation(
            gpui_kit::Transformation::default().with_scaling(size(raster_scale, raster_scale)),
        )
    };
    children.push(pulse.into_any_element());

    let particle_opacity =
        (if active { 0.52 + energy * 0.18 } else { 0.28 } * intensity).clamp(0.1, 0.72);
    let (mut particle_count, particle_fps) = match quality {
        AnimationQuality::Full => (10, 8.0),
        AnimationQuality::Balanced => (6, 4.0),
        AnimationQuality::Eco | AnimationQuality::Auto => (4, 0.0),
    };
    if style == AnimationStyle::Comet {
        particle_count = (particle_count as f32 * 1.35) as usize;
    }
    particle_count = ((particle_count as f32) * (0.65 + intensity * 0.35))
        .round()
        .max(2.0) as usize;
    let animate_particles =
        active && matches!(quality, AnimationQuality::Full | AnimationQuality::Balanced);
    let particle_neutral = gpui_kit::Hsla {
        h: 0.0,
        s: 0.0,
        l: 0.97,
        a: 1.0,
    };
    let particles: Vec<AnyElement> = (0..particle_count)
        .map(|index| {
            let seed = index as f32;
            // Большинство точек образует широкое созвездие вокруг центральной
            // сцены, а не равномерный шум по всему окну. Оставшиеся частицы дают
            // воздух по краям; количество и fps не меняются, поэтому структура
            // становится осмысленнее без дополнительной цены рендеринга.
            let orbital = index % 5 != 4;
            let angle = 0.42 + index as f32 * 2.399_963;
            let random_x = (((seed + 1.0) * 12.9898).sin() * 43_758.547)
                .fract()
                .abs()
                .clamp(0.015, 0.96);
            let random_y = (((seed + 1.0) * 78.233).sin() * 24_680.135)
                .fract()
                .abs()
                .clamp(0.03, 0.93);
            let (x, y, drift_x, drift_y) = if orbital {
                let radius_x = 0.24 + (index % 3) as f32 * 0.055;
                let radius_y = 0.16 + (index % 4) as f32 * 0.032;
                let x = (0.5 + angle.cos() * radius_x).clamp(0.025, 0.975);
                let y = (0.43 + angle.sin() * radius_y).clamp(0.04, 0.92);
                let drift = 12.0 + (index % 4) as f32 * 3.0;
                (x, y, -angle.sin() * drift, angle.cos() * drift * 0.72)
            } else {
                (
                    random_x,
                    random_y,
                    14.0 + (index % 5) as f32 * 2.0,
                    16.0 + (index % 7) as f32 * 1.8,
                )
            };
            let color = if index % 3 == 0 {
                accent
            } else {
                particle_neutral
            };
            let particle_mask_alpha = 0.5;
            let data = wave_dot_svg(color, particle_mask_alpha);
            let size_px = 4.2 + (index % 4) as f32 * 1.1;
            let particle = svg()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(px(size_px))
                .h(px(size_px))
                .data(&data)
                .text_color(
                    color.opacity((particle_opacity / particle_mask_alpha).clamp(0.0, 1.0)),
                );
            let particle = if animate_particles {
                particle.with_timed_transformation(wave_drift(
                    5_600 + index as u64 * 240,
                    drift_x,
                    drift_y,
                    1.0,
                    1.0,
                    particle_fps,
                ))
            } else {
                particle
            };
            particle.into_any_element()
        })
        .collect();
    children.extend(particles);

    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .children(children)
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
    let radius = if rounded { size / 2.0 } else { 12.0 };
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
    let info = client.stream_info(&track.id, lossless)?;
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

fn detect_beat_period_ms(values: &[f32], fps: f32) -> Option<u64> {
    let min_gap = (fps * 0.35).round().max(2.0) as usize;
    let max_gap = (fps * 1.5).round() as usize;
    if values.len() < max_gap * 4 {
        return None;
    }

    let mut peaks: Vec<usize> = Vec::new();
    for index in 1..values.len().saturating_sub(1) {
        let value = values[index];
        if value < 0.38 || value < values[index - 1] || value < values[index + 1] {
            continue;
        }
        if let Some(last) = peaks.last_mut() {
            let distance = index.saturating_sub(*last);
            if distance < min_gap {
                if value > values[*last] {
                    *last = index;
                }
                continue;
            }
        }
        peaks.push(index);
    }

    let mut histogram: HashMap<usize, usize> = HashMap::new();
    for pair in peaks.windows(2) {
        let distance = pair[1].saturating_sub(pair[0]);
        if (min_gap..=max_gap).contains(&distance) {
            *histogram.entry(distance).or_default() += 1;
        }
    }
    histogram
        .into_iter()
        .filter(|(_, count)| *count >= 2)
        .max_by_key(|(distance, count)| (*count, -(*distance as isize)))
        .map(|(distance, _)| ((distance as f32 * 1000.0) / fps).round() as u64)
        .filter(|period| (350..=1500).contains(period))
}

fn analyze_audio_envelope(data: AudioData) -> Option<AudioEnvelope> {
    let byte_len = data.byte_len();
    let builder = rodio::Decoder::builder()
        .with_data(data)
        .with_seekable(true);
    let builder = if let Some(byte_len) = byte_len {
        builder.with_byte_len(byte_len)
    } else {
        builder
    };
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
    // Для beat/envelope достаточно первых 45 секунд. Без этого анализ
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
    let beat_ms = detect_beat_period_ms(&low, fps);
    Some(AudioEnvelope {
        low,
        mid: normalize_envelope(mid),
        high: normalize_envelope(high),
        fps,
        beat_ms,
    })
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
            theme.primary_hover = color_yellow().opacity(0.86);
            theme.primary_active = color_yellow().opacity(0.72);
            theme.primary_foreground = ON_YELLOW;
            theme.button_primary = color_yellow();
            theme.button_primary_hover = color_yellow().opacity(0.86);
            theme.button_primary_active = color_yellow().opacity(0.72);
            theme.button_primary_foreground = ON_YELLOW;
            theme.accent = color_yellow().opacity(0.18);
            theme.accent_foreground = color_accent_text();
            theme.link = color_accent_text();
            theme.caret = color_accent_text();
            theme.ring = color_yellow().opacity(0.55);
            theme.selection = color_yellow().opacity(0.28);
            theme.progress_bar = color_yellow();
            theme.list_hover = if light {
                color_fg().opacity(0.06)
            } else {
                color_panel2().opacity(0.46)
            };
            theme.radius = px(12.);
            theme.radius_lg = px(20.);
            theme.window_radius = px(18.);
        });
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.set_window_title("YandexFast");
        let settings = load_settings();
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

        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("OAuth-токен Яндекс Музыки")
                .masked(true)
        });
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Треки, книги, подкасты, альбомы, артисты")
        });
        let command_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Команда: волна, лайк, очередь, пауза…")
        });
        let playlist_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Название нового плейлиста"));
        let import_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Путь к JSON-экспорту плейлиста"));
        let detail_filter_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Поиск в списке треков"));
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

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe_in(
            &search_input,
            window,
            |this, state, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    this.query = state.read(cx).value().to_string();
                    this.search_generation = this.search_generation.wrapping_add(1);
                    let generation = this.search_generation;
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
        subscriptions.push(
            cx.subscribe(
                &volume_slider,
                |this, _, event: &SliderEvent, cx| match event {
                    SliderEvent::Change(value) => {
                        this.volume = value.start() / 100.0;
                        this.player.volume(this.volume);
                        cx.notify();
                    }
                    SliderEvent::Release(value) => {
                        this.volume = value.start() / 100.0;
                        this.player.volume(this.volume);
                        // Drag по volume присылает Change почти на каждый пиксель.
                        // Настройку пишем только один раз на release, а не десятки
                        // JSON-файлов за один жест.
                        this.persist_settings();
                        cx.notify();
                    }
                },
            ),
        );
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
            command_input,
            command_palette_visible: false,
            context_menu: None,
            mini_player: false,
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
                820.0
            },
            observed_window_size: None,
            window_size_changed_at: None,
            shortcut_hint_mode: None,
            shortcut_hints_since: None,
            playlist_input,
            import_input,
            detail_filter_input,
            volume_slider,
            seek_slider,
            token: String::new(),
            account: None,
            page: Page::Home,
            page_transition_epoch: 0,
            return_page: Page::Home,
            nav_history: Vec::new(),
            nav_forward: Vec::new(),
            library_tab: LibraryTab::Tracks,
            podcast_filter: PodcastShelfFilter::All,
            query: String::new(),
            search_generation: 0,
            detail_generation: 0,
            connecting: false,
            home_loading: false,
            library_loading: false,
            library_generation: 0,
            liked_tracks_loading: false,
            liked_tracks_autoplay_pending: false,
            liked_tracks_retry_after: None,
            liked_tracks_scroll: UniformListScrollHandle::new(),
            search_loading: false,
            detail_loading: false,
            wave_loading: false,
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
            wave_batch_by_track: HashMap::new(),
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
            animation_quality: settings.animation_quality,
            animation_style: settings.animation_style,
            cover_palette: None,
            cover_palette_track_id: None,
            playback_speed: settings.playback_speed,
            eq_preset: settings.eq_preset,
            crossfade_enabled: settings.crossfade_enabled,
            crossfade_seconds: settings.crossfade_seconds.clamp(0.4, 6.0),
            prefetch_mode: settings.prefetch_mode,
            background_intensity: settings.background_intensity.clamp(0.35, 1.35),
            crossfade_triggered_generation: 0,
            sleep_timer: None,
            history: local::load_history(),
            stats: local::load_stats(),
            recent_searches: local::load_recent_searches(),
            similar_tracks: Vec::new(),
            similar_tracks_track_id: None,
            similar_tracks_loading: false,
            bookmarks: local::load_bookmarks(),
            sidebar_order: normalized_sidebar_order(&settings.sidebar_order),
            pinned_playlists: settings.pinned_playlists.clone(),
            last_changelog_version: settings.last_changelog_version.clone(),
            changelog_visible: settings.onboarding_seen
                && settings.last_changelog_version != latest_changelog().0,
            onboarding_seen: settings.onboarding_seen,
            onboarding_visible: !settings.onboarding_seen,
            english_ui: settings.english_ui,
            light_theme: settings.light_theme,
            debug_overlay: settings.debug_overlay,
            debug_frame_count: 0,
            debug_fps: 0.0,
            debug_cpu_percent: None,
            debug_memory_mb: None,
            debug_measured_at: Instant::now(),
            output_device: settings.output_device.clone(),
            output_devices: Vec::new(),
            compact_sidebar: settings.compact_sidebar,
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
            tray: TrayIntegration::new(settings.english_ui),
            global_hotkeys: GlobalHotkeys::new(),
            media_track_id: None,
            window_activation_requested: false,
            status: "Готов".into(),
            error: None,
            error_at: None,
            notice: None,
            notice_at: None,
            seek_dragging: false,
            device_code: None,
            lyrics: None,
            lyrics_track_id: None,
            lyrics_loading: false,
            update_rx,
            update_status: initial_update_status,
            viewport_width: 1440.0,
            viewport_height: 900.0,
            _subscriptions: subscriptions,
        };
        app.player.volume(app.volume);
        app.player.speed(app.playback_speed);
        app.player.eq(app.eq_preset.gains_db());
        app.player
            .crossfade(app.crossfade_enabled, app.crossfade_seconds);
        app.player.output_device(app.output_device.clone());
        app.start_clock(cx);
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
            // анимированного фона. Balanced сохраняет яркую сцену и музыкальный пульс
            // через position-updates почти без дополнительной цены.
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
        self.audio_envelope
            .as_ref()
            .map(|envelope| envelope.bands(self.position, 0))
            .unwrap_or((0.38, 0.34, 0.3))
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
            volume: self.volume,
            animation_quality: self.animation_quality,
            animation_style: self.animation_style,
            playback_speed: self.playback_speed,
            eq_preset: self.eq_preset,
            crossfade_enabled: self.crossfade_enabled,
            crossfade_seconds: self.crossfade_seconds,
            prefetch_mode: self.prefetch_mode,
            background_intensity: self.background_intensity,
            sidebar_order: normalized_sidebar_order(&self.sidebar_order),
            pinned_playlists: self.pinned_playlists.clone(),
            last_changelog_version: self.last_changelog_version.clone(),
            onboarding_seen: self.onboarding_seen,
            english_ui: self.english_ui,
            light_theme: self.light_theme,
            debug_overlay: self.debug_overlay,
            output_device: self.output_device.clone(),
            mini_player: self.mini_player,
            compact_sidebar: self.compact_sidebar,
            compact_tracklist: self.compact_tracklist,
            shortcut_hints: self.shortcut_hints,
            player_bar_visual: self.player_bar_visual,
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
            Some(SleepTimer::EndOfTrack) => "Остановка после текущего трека/главы".into(),
            None => "Таймер сна выключен".into(),
        }
    }

    fn set_sleep_timer(&mut self, minutes: Option<u64>, cx: &mut Context<Self>) {
        self.sleep_timer = minutes
            .map(|minutes| SleepTimer::At(Instant::now() + Duration::from_secs(minutes * 60)));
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

    fn set_eq_preset(&mut self, preset: EqPreset, cx: &mut Context<Self>) {
        self.eq_preset = preset;
        self.player.eq(preset.gains_db());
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
        format!(
            "YandexFast diagnostics\nversion: {version}\npackage: {}\nos: {}\narch: {}\nsoftware rendering: {}\nanimation: {:?}/{:?}\naudio output: {}\ncache: {:.1} MiB ({})\nupdate status: {}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            software_rendering(),
            self.animation_quality,
            self.animation_style,
            self.output_device.as_deref().unwrap_or("system default"),
            directory_size_mb(&cache),
            cache.display(),
            self.update_status_text(),
        )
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
        self.prefetch_covers(urls, cx);
        self.show_notice("Visual cache очищен; обложки загрузятся заново".into());
        cx.notify();
    }

    fn clear_local_activity(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        self.stats = ListeningStats::default();
        self.recent_searches.clear();
        local::clear_activity();
        self.show_notice("Локальная история, статистика и поиски очищены".into());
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
        self.media_track_id = Some(track.id.clone());
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> Duration {
        let mut dirty = false;
        if self.debug_overlay && self.debug_measured_at.elapsed() >= Duration::from_secs(1) {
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
                souvlaki::MediaControlEvent::Play => self.player.resume(),
                souvlaki::MediaControlEvent::Pause | souvlaki::MediaControlEvent::Stop => {
                    self.player.pause();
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
                    self.persist_settings();
                }
                souvlaki::MediaControlEvent::SetShuffle(enabled) => {
                    self.shuffle = enabled;
                }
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
        if matches!(self.sleep_timer, Some(SleepTimer::At(at)) if at <= Instant::now()) {
            self.sleep_timer = None;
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
                            AnimationQuality::Eco => 2.0,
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
                        dirty |= second_changed || state_changed;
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
                        "Аудио-устройство нестабильно или отключено. Выберите другое устройство в настройках звука."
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
        // Idle-приложение не должно просыпаться 4 раза в секунду только ради
        // polling'а каналов. В активном воспроизведении сохраняем прежние
        // 250 мс, а в паузе/без трека опрашиваем в 2.4 раза реже.
        if self.debug_overlay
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
            self.show_error("Вставьте OAuth-токен или используйте вход через устройство".into());
            cx.notify();
            return;
        }
        self.connect_token(token, true, cx);
    }

    fn connect_token(&mut self, token: String, persist: bool, cx: &mut Context<Self>) {
        self.connecting = true;
        self.error = None;
        self.status = "Проверяю токен…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token.clone());
                    client.account().map(|account| (token, account))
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
                        this.load_library(cx);
                        this.load_liked_playlist_keys(cx);
                    }
                    Err(err) => {
                        this.show_error(format!("Не удалось войти: {err:#}"));
                        this.status = "Нужен вход".into();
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
                "Код устройства уже активен. Введите его или дождитесь истечения.".into(),
            );
            cx.notify();
            return;
        }
        self.error = None;
        self.status = "Запрашиваю код устройства…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let code_result = cx
                .background_spawn(async move { request_device_code() })
                .await;
            let Ok(code) = code_result else {
                this.update(cx, |this, cx| {
                    this.show_error(format!(
                        "Device Flow не стартовал: {}",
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
                this.status = format!("Введите код {}", code.user_code);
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
                                "Вход через устройство не завершился: {err:#}. Запросите новый код."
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
                this.status = "Нужен вход".into();
                this.show_error(
                    "Код устройства истёк. Нажмите «Войти через ya.ru/device» ещё раз.".into(),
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
                    Err(err) => this.show_error(format!("Главная: {err:#}")),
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

    fn load_library(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty() || self.library_loading {
            return;
        }
        let Some(account) = self.account.clone() else {
            return;
        };
        self.library_loading = true;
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
                    Err(err) => this.show_error(format!("Моя музыка: {err:#}")),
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
                self.status = "Жду загрузку коллекции…".into();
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
                        this.show_error(format!("Моя музыка: {err:#}"));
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
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    YandexClient::new(token).create_playlist(account.uid, &title)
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
        let path = dir.join(format!("{}-{}.json", safe_title, playlist.kind));
        let export = PlaylistExport {
            app: "YandexFast".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            title: playlist.title.clone(),
            exported_at: chrono::Local::now().to_rfc3339(),
            tracks,
        };
        match serde_json::to_string_pretty(&export)
            .map_err(anyhow::Error::from)
            .and_then(|text| fs::write(&path, text).map_err(anyhow::Error::from))
        {
            Ok(()) => self.show_notice(format!(
                "Metadata плейлиста экспортирована: {}",
                path.display()
            )),
            Err(err) => self.show_error(format!("Экспорт плейлиста: {err:#}")),
        }
        cx.notify();
    }

    fn import_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.import_input.read(cx).value().trim().to_string();
        if input.is_empty() {
            self.show_notice("Укажите путь к JSON-экспорту плейлиста".into());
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
                    let export: PlaylistExport = serde_json::from_str(&text)?;
                    if export.tracks.is_empty() {
                        anyhow::bail!("в файле нет треков");
                    }
                    let client = YandexClient::new(token);
                    let title = if export.title.trim().is_empty() {
                        "Импортированный плейлист"
                    } else {
                        export.title.trim()
                    };
                    let playlist = client.create_playlist(account.uid, title)?;
                    let mut revision = playlist.revision;
                    let mut added = 0_usize;
                    for track in export.tracks.iter().rev().take(300) {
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
                    Ok::<_, anyhow::Error>((playlist, added, export.tracks.len()))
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
        let title = self.playlist_input.read(cx).value().trim().to_string();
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
                                .find(|item| item.kind == playlist.kind)
                            {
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
                    Err(err) => this.show_error(format!("Поиск: {err:#}")),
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
        eprintln!(
            "NAVDBG back history={} forward={}",
            self.nav_history.len(),
            self.nav_forward.len()
        );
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
        eprintln!(
            "NAVDBG after-back history={} forward={} page={:?}",
            self.nav_history.len(),
            self.nav_forward.len(),
            self.page
        );
    }

    fn go_forward(&mut self, cx: &mut Context<Self>) {
        eprintln!(
            "NAVDBG forward history={} forward={}",
            self.nav_history.len(),
            self.nav_forward.len()
        );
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

    fn load_wave(&mut self, autoplay: bool, cx: &mut Context<Self>) {
        self.load_wave_with_seed(None, autoplay, cx);
    }

    fn load_track_radio(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current_track.clone() else {
            return;
        };
        self.page = Page::Wave;
        self.load_wave_with_seed(Some(format!("track:{}", track.id)), true, cx);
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
                        if autoplay && !this.wave_tracks.is_empty() {
                            let tracks = this.wave_tracks.clone();
                            this.play_tracks_with_mode(tracks, 0, true, cx);
                        }
                    }
                    Err(err) => this.show_error(format!("Моя Волна: {err:#}")),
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
        self.status = "Собираю discovery mix из серверных похожих треков".into();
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
                    Err(err) => this.show_error(format!("Станции: {err:#}")),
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
        if self.command_palette_visible || self.onboarding_visible {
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

    fn play_tracks_shuffled(&mut self, mut tracks: Vec<Track>, cx: &mut Context<Self>) {
        tracks.shuffle(&mut rand::rng());
        self.play_tracks(tracks, 0, cx);
    }

    fn play_tracks(&mut self, tracks: Vec<Track>, index: usize, cx: &mut Context<Self>) {
        self.play_tracks_with_mode(tracks, index, false, cx);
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

    fn load_similar_tracks(&mut self, track: Track, cx: &mut Context<Self>) {
        if self.similar_tracks_track_id.as_deref() == Some(track.id.as_str()) {
            return;
        }
        self.similar_tracks_loading = true;
        self.similar_tracks_track_id = Some(track.id.clone());
        let generation = self.generation;
        let token = self.token.clone();
        let track_id = track.id.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { YandexClient::new(token).similar_tracks(&track_id) })
                .await;
            this.update(cx, |this, cx| {
                if this.generation == generation
                    && this.similar_tracks_track_id.as_deref() == Some(track.id.as_str())
                {
                    this.similar_tracks_loading = false;
                    if let Ok(similar) = result {
                        this.prefetch_covers(cover_urls_for_tracks(&similar), cx);
                        this.similar_tracks = similar;
                    } else {
                        this.similar_tracks.clear();
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn play_current(&mut self, cx: &mut Context<Self>) {
        self.record_current_listen(false, false);
        self.persist_playback_position(true);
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
        self.similar_tracks = Vec::new();
        self.similar_tracks_track_id = None;
        self.similar_tracks_loading = false;
        self.prefetch_covers(
            vec![track.cover_url("120x120"), track.cover_url("400x400")],
            cx,
        );
        if self.queue_is_wave && track.lyrics_available {
            self.request_lyrics(cx);
        }
        if !track.remember_position {
            self.load_similar_tracks(track.clone(), cx);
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
        self.status = format!("Загружаю {} — {}", track.artist_line(), track.title);
        let audio_key = format!("{}:{}", track.id, self.lossless);
        let cached_audio = self.audio_prefetch_cache.remove(&audio_key);
        // Держим не больше одного-двух следующих потоков и только в памяти.
        // На диск аудио не пишется даже для prefetch — это принципиальное ограничение клиента.
        self.audio_prefetch_cache.clear();
        cx.notify();
        self.player.stop();
        let token = self.token.clone();
        let lossless = self.lossless;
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
                        prepare_audio(token, track, lossless, !force_memory_audio)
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

    fn prefetch_upcoming_audio(&mut self, cx: &mut Context<Self>) {
        if self.token.is_empty()
            || self.queue.len() < 2
            || self.repeat == RepeatMode::One
            || self.prefetch_mode == PrefetchMode::Off
        {
            return;
        }
        let Some(current) = self.queue_index else {
            return;
        };
        let next = if current + 1 < self.queue.len() {
            current + 1
        } else if self.repeat == RepeatMode::All {
            0
        } else {
            return;
        };
        if next == current {
            return;
        }
        let Some(track) = self.queue.get(next).cloned() else {
            return;
        };
        // Длинные главы могут весить десятки мегабайт. Их не prefetch-им заранее:
        // память и трафик важнее, а переход между главами в книгах не чувствителен
        // к двум-трём секундам подготовки так же сильно, как переход между песнями.
        if track.duration_ms > 15 * 60 * 1000 {
            return;
        }
        let key = format!("{}:{}", track.id, self.lossless);
        if self.audio_prefetch_cache.contains_key(&key)
            || !self.audio_prefetch_keys.insert(key.clone())
        {
            return;
        }
        let token = self.token.clone();
        let lossless = self.lossless;
        let prefetch_mode = self.prefetch_mode;
        let generation = self.generation;
        let expected_track_id = track.id.clone();
        cx.spawn(async move |this, cx| {
            // Даём текущему progressive-потоку забрать первые секунды аудио до того,
            // как начнём качать следующий трек. Заодно пропускаем prefetch при быстром
            // переключении треков, чтобы не тратить трафик на уже ненужную очередь.
            let prefetch_delay = match prefetch_mode {
                PrefetchMode::Off => return,
                PrefetchMode::Balanced => 2500,
                PrefetchMode::Eager => 650,
            };
            cx.background_executor()
                .timer(Duration::from_millis(prefetch_delay))
                .await;
            let still_needed = this
                .update(cx, |this, _| {
                    let valid = this.generation == generation
                        && this
                            .queue
                            .get(next)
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
                .background_spawn(async move { prepare_audio(token, track, lossless, false) })
                .await;
            this.update(cx, |this, _| {
                this.audio_prefetch_keys.remove(&key);
                if this.generation != generation {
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
                    Err(err) => this.show_error(format!("Моя Волна: {err:#}")),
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

    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        if self.current_track.is_none() {
            return;
        }
        if self.player_empty {
            self.play_current(cx);
        } else if self.paused {
            self.player.resume();
        } else {
            self.player.pause();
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

    fn volume_by(&mut self, delta: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.volume = (self.volume + delta).clamp(0.0, 1.0);
        self.player.volume(self.volume);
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
            // cpal enumeration может быть заметно дорогой, поэтому она выполняется
            // только при входе в настройки, а не на каждый position-tick render.
            self.output_devices = crate::player::output_devices();
        }
        let should_load_stations = page == Page::Stations && self.stations.is_empty();
        let should_load_loved_releases =
            page == Page::Home && self.loved_releases.is_empty() && !self.loved_releases_loading;
        self.page = page;
        if should_load_stations {
            self.load_stations(cx);
        }
        if should_load_loved_releases {
            self.load_loved_releases(cx);
        }
        self.page_transition_epoch = self.page_transition_epoch.wrapping_add(1);
        self.nav_history.clear();
        self.nav_forward.clear();
        cx.notify();
    }

    fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.shuffle = !self.shuffle;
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
            self.status = "Убираю дизлайк".into();
        } else {
            self.disliked_ids.insert(track_id.clone());
            self.send_wave_feedback("dislike", Some(track), Some(self.position), None);
            self.status = "Не нравится — переключаю".into();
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
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let client = YandexClient::new(token);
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
        self.context_menu = Some(ContextMenuState {
            x: position.x.into(),
            y: position.y.into(),
            target,
        });
        cx.stop_propagation();
        cx.notify();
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
        self.status = "Готов".into();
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
        let menu_width = 300.0;
        let row_count = match &menu.target {
            ContextMenuTarget::Track { track, .. } => {
                7.0 + f32::from(!track.album_id.is_empty())
                    + f32::from(!track.artist_ids.is_empty())
            }
            ContextMenuTarget::Playlist(_) | ContextMenuTarget::Account => 4.0,
            ContextMenuTarget::Album(_) | ContextMenuTarget::Artist(_) => 3.0,
            ContextMenuTarget::PlayerOverflow { micro } => {
                if *micro {
                    11.0
                } else {
                    5.0
                }
            }
        };
        // Реальная строка выше своего text-sm: вертикальные padding'и, gap и
        // рамка панели в сумме дают почти 44 px на пункт. Заниженная оценка
        // позволяла последним пунктам уезжать под нижний плеер у нижних строк.
        let compact_menu_rows = viewport_height < 560.0;
        let row_height = if compact_menu_rows { 36.0 } else { 44.0 };
        let menu_height = row_count * row_height + 14.0;
        let x = menu
            .x
            .clamp(8.0, (viewport_width - menu_width - 8.0).max(8.0));
        // У нижнего края учитываем высоту bottom player: иначе последние строки
        // menu у нижних треков/current-track визуально залезают на плеер. В
        // полноэкранной Волне плеер скрыт, поэтому там оставляем только безопасный
        // внешний отступ.
        let bottom_reserve = if reserve_player_space { 132.0 } else { 24.0 };
        let y = menu.y.clamp(
            8.0,
            (viewport_height - menu_height - bottom_reserve).max(8.0),
        );
        let mut rows: Vec<AnyElement> = Vec::new();
        macro_rules! menu_row {
            ($id:expr, $label:expr, $handler:expr) => {{
                let handler = $handler;
                let row = div()
                    .id($id)
                    .h_flex()
                    .w_full()
                    .items_center()
                    .px_3()
                    .rounded_lg()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(color_fg().opacity(0.88))
                    .hover(|this| this.bg(color_fg().opacity(0.075)).text_color(color_fg()))
                    .child($label)
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        handler(event, window, cx);
                    });
                rows.push(
                    if compact_menu_rows {
                        row.py_1()
                    } else {
                        row.py_2()
                    }
                    .into_any_element(),
                );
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
                    "Слушать",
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
                    "Играть следующим",
                    cx.listener(move |this, _, _, cx| {
                        this.queue_track_next(next_track.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let end_track = track.clone();
                menu_row!(
                    "context-track-queue-end",
                    "Добавить в конец очереди",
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
                        "Убрать лайк"
                    } else {
                        "Лайк"
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_track_like(like_track.clone(), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                if !track.album_id.is_empty() {
                    let album_id = track.album_id.clone();
                    menu_row!(
                        "context-track-album",
                        "Открыть альбом",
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
                        .unwrap_or_else(|| "Исполнитель".into());
                    menu_row!(
                        "context-track-artist",
                        "Открыть исполнителя",
                        cx.listener(move |this, _, window, cx| {
                            this.open_artist(
                                Artist {
                                    id: artist_id.clone(),
                                    name: artist_name.clone(),
                                    cover_uri: String::new(),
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
                    "Копировать название и исполнителя",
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
                    "Поделиться — копировать ссылку",
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-track-browser",
                    "Открыть в браузере",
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
                    "Открыть плейлист",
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
                        "Открепить"
                    } else {
                        "Закрепить"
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
                    "Поделиться — копировать ссылку",
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-playlist-browser",
                    "Открыть в браузере",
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
                    "Открыть альбом",
                    cx.listener(move |this, _, window, cx| {
                        this.open_album(open_id.clone(), Some(window), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let url = format!("https://music.yandex.ru/album/{album_id}");
                let copy_url = url.clone();
                menu_row!(
                    "context-album-copy",
                    "Поделиться — копировать ссылку",
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-album-browser",
                    "Открыть в браузере",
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
                    "Открыть исполнителя",
                    cx.listener(move |this, _, window, cx| {
                        this.open_artist(open_artist.clone(), Some(window), cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let url = format!("https://music.yandex.ru/artist/{}", artist.id);
                let copy_url = url.clone();
                menu_row!(
                    "context-artist-copy",
                    "Поделиться — копировать ссылку",
                    cx.listener(move |this, _, _, cx| {
                        this.copy_share_link(copy_url.clone(), cx)
                    })
                );
                menu_row!(
                    "context-artist-browser",
                    "Открыть в браузере",
                    cx.listener(move |this, _, _, cx| {
                        let _ = open::that(&url);
                        this.close_context_menu_deferred(cx);
                    })
                );
            }
            ContextMenuTarget::PlayerOverflow { micro } => {
                if *micro {
                    menu_row!(
                        "context-player-shuffle",
                        if self.shuffle {
                            "Выключить перемешивание"
                        } else {
                            "Включить перемешивание"
                        },
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_shuffle(cx);
                            this.close_context_menu_deferred(cx);
                        })
                    );
                    menu_row!(
                        "context-player-repeat",
                        match self.repeat {
                            RepeatMode::Off => "Включить повтор очереди",
                            RepeatMode::All => "Повторять один трек",
                            RepeatMode::One => "Выключить повтор",
                        },
                        cx.listener(move |this, _, _, cx| {
                            this.cycle_repeat(cx);
                            this.close_context_menu_deferred(cx);
                        })
                    );
                    menu_row!(
                        "context-player-back15",
                        "Назад на 15 секунд",
                        cx.listener(move |this, _, _, cx| {
                            this.seek_by(-15.0);
                            this.close_context_menu_deferred(cx);
                        })
                    );
                    menu_row!(
                        "context-player-forward15",
                        "Вперёд на 15 секунд",
                        cx.listener(move |this, _, _, cx| {
                            this.seek_by(15.0);
                            this.close_context_menu_deferred(cx);
                        })
                    );
                    menu_row!(
                        "context-player-mini",
                        "Мини-плеер",
                        cx.listener(move |this, _, window, cx| {
                            this.toggle_mini_player(window, cx);
                            this.close_context_menu_deferred(cx);
                        })
                    );
                    menu_row!(
                        "context-player-now-playing",
                        "Сейчас играет",
                        cx.listener(move |this, _, _, cx| {
                            this.open_now_playing(cx);
                            this.close_context_menu_deferred(cx);
                        })
                    );
                }
                menu_row!(
                    "context-player-radio",
                    "Радио по текущему треку",
                    cx.listener(move |this, _, _, cx| {
                        this.load_track_radio(cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-player-lyrics",
                    "Текст песни",
                    cx.listener(move |this, _, _, cx| {
                        this.open_lyrics(cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                let disliked = self
                    .current_track
                    .as_ref()
                    .is_some_and(|track| self.disliked_ids.contains(&track.id));
                menu_row!(
                    "context-player-dislike",
                    if disliked {
                        "Убрать дизлайк"
                    } else {
                        "Не нравится"
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.dislike_current(cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-player-volume-down",
                    "Громкость ниже",
                    cx.listener(move |this, _, window, cx| {
                        this.volume_by(-0.08, window, cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-player-volume-up",
                    "Громкость выше",
                    cx.listener(move |this, _, window, cx| {
                        this.volume_by(0.08, window, cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
            }
            ContextMenuTarget::Account => {
                menu_row!(
                    "context-account-settings",
                    "Настройки аккаунта",
                    cx.listener(move |this, _, _, cx| {
                        this.open_main_page(Page::Settings, cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-account-diagnostics",
                    "Скопировать диагностику",
                    cx.listener(move |this, _, _, cx| {
                        this.copy_diagnostics_report(cx);
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-account-browser",
                    "Открыть аккаунт в браузере",
                    cx.listener(move |this, _, _, cx| {
                        let _ = open::that("https://passport.yandex.ru/profile");
                        this.close_context_menu_deferred(cx);
                    })
                );
                menu_row!(
                    "context-account-logout",
                    "Выйти",
                    cx.listener(move |this, _, _, cx| this.logout(cx))
                );
            }
        }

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
                        .gap_1()
                        .p_2()
                        .rounded_xl()
                        .bg(color_panel())
                        .border_1()
                        .border_color(color_fg().opacity(0.18))
                        .shadow_lg()
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(
                            div()
                                .id("context-menu-rows")
                                .v_flex()
                                .gap_1()
                                .max_h(px((viewport_height - 34.0).max(160.0)))
                                .overflow_y_scrollbar()
                                .children(rows),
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
        if self.english_ui {
            english
        } else {
            russian
        }
    }

    fn command_palette_items(&self, cx: &App) -> Vec<(&'static str, &'static str)> {
        let query = self.command_input.read(cx).value().to_lowercase();
        [
            ("home", self.tr("Перейти: Для вас", "Go: Home")),
            ("wave", self.tr("Перейти: Моя Волна", "Go: My Wave")),
            (
                "library",
                self.tr("Перейти: Моя коллекция", "Go: My Collection"),
            ),
            ("chart", self.tr("Перейти: Чарт", "Go: Chart")),
            ("settings", self.tr("Перейти: Настройки", "Go: Settings")),
            ("search", self.tr("Перейти: Поиск", "Go: Search")),
            ("queue", self.tr("Показать очередь", "Show queue")),
            ("mini", self.tr("Мини-плеер", "Mini player")),
            ("now", self.tr("Сейчас играет", "Now playing")),
            ("lyrics", self.tr("Текст песни", "Lyrics")),
            ("wavefocus", self.tr("Фокус-режим Волны", "Wave focus mode")),
            ("play", self.tr("Пауза / воспроизведение", "Pause / play")),
            ("next", self.tr("Следующий трек", "Next track")),
            ("prev", self.tr("Предыдущий трек", "Previous track")),
            ("like", self.tr("Лайк текущего трека", "Like current track")),
            ("radio", self.tr("Радио по треку", "Track radio")),
            ("shuffle", self.tr("Перемешать", "Shuffle")),
            ("repeat", self.tr("Повтор", "Repeat")),
            (
                "sleep",
                self.tr("Таймер сна 30 минут", "Sleep timer 30 minutes"),
            ),
            (
                "sleepoff",
                self.tr("Выключить таймер сна", "Disable sleep timer"),
            ),
        ]
        .into_iter()
        .filter(|(command, label)| {
            query.trim().is_empty()
                || label.to_lowercase().contains(query.trim())
                || command.contains(query.trim())
        })
        .collect()
    }

    fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_palette_visible = !self.command_palette_visible;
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
            window.resize(size(px(460.), px(168.)));
        } else {
            window.resize(
                self.normal_window_size
                    .take()
                    .unwrap_or_else(|| size(px(1180.), px(780.))),
            );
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
                this.child(cover(track.cover_url("200x200"), 82.0, false))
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
                            .child(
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
                                    ),
                            )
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
                                            .accessibility_label("Предыдущий трек")
                                            .disabled(self.current_track.is_none())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.previous_track(cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("mini-play")
                                            .primary()
                                            .accessibility_label("Пауза или воспроизведение")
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
                                            .accessibility_label("Следующий трек")
                                            .disabled(self.current_track.is_none())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.next_track(true, cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("mini-like")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Heart)
                                            .accessibility_label("Лайк")
                                            .selected(self.liked_ids.contains(&track.id))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_like_current(cx)
                                            })),
                                    ),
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
        match command {
            "home" => self.open_main_page(Page::Home, cx),
            "wave" => self.open_main_page(Page::Wave, cx),
            "library" => self.open_main_page(Page::Library, cx),
            "chart" => self.open_main_page(Page::Chart, cx),
            "settings" => self.open_main_page(Page::Settings, cx),
            "search" => self.open_main_page(Page::Search, cx),
            "queue" => self.show_queue_focus_current(cx),
            "mini" => self.request_mini_player_toggle(cx),
            "now" => self.open_now_playing(cx),
            "lyrics" => self.open_lyrics(cx),
            "wavefocus" => self.toggle_wave_focus_mode(cx),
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

    fn run_first_command_palette_item(&mut self, cx: &mut Context<Self>) {
        if let Some((command, _)) = self.command_palette_items(cx).first().copied() {
            self.run_command_palette_item(command, cx);
        }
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
                    .border_color(color_yellow().opacity(0.28))
                    .shadow_lg()
                    .child(div().text_2xl().font_bold().text_color(color_fg()).child(self.tr("Добро пожаловать в YandexFast", "Welcome to YandexFast")))
                    .child(muted(self.tr("Быстрый старт: запустите Мою Волну, зажмите Cmd/Ctrl для подсказок, откройте Cmd/Ctrl+K для команд, а в книгах используйте ±15 секунд, скорость и закладки.", "Quick start: launch My Wave, hold Cmd/Ctrl for hints, open Cmd/Ctrl+K for commands, and use ±15 seconds, speed and bookmarks in books.")))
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
                    .border_color(color_yellow().opacity(0.3))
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
            .border_color(color_yellow().opacity(0.24))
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
            .children(items.into_iter().take(9).map(|(command, label)| {
                div()
                    .id(format!("command-{command}"))
                    .px_3()
                    .py_2()
                    .rounded_xl()
                    .bg(color_fg().opacity(0.045))
                    .cursor_pointer()
                    .text_color(color_fg())
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.run_command_palette_item(command, cx);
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
        let item = ListItem::new(id).py_2().rounded_xl();
        let item = if collapsed { item.px_1() } else { item.px_3() };
        item.bg(if active {
            color_fg().opacity(0.07)
        } else {
            color_black().opacity(0.0)
        })
        .accessibility_label(label)
        .child(
            div()
                .relative()
                .h_flex()
                .w_full()
                .gap_3()
                .items_center()
                .when(collapsed, |this| this.justify_center())
                .text_color(color_fg())
                .child(Icon::new(icon).small().text_color(if active {
                    color_fg()
                } else {
                    color_muted()
                }))
                .when(!collapsed, |this| {
                    this.child(div().font_medium().child(label))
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
            this.open_main_page(page, cx);
            this.root_focus.focus(window, cx);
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
        ListItem::new(id)
            .w(px(184.))
            .p_3()
            .rounded_2xl()
            .bg(panel_background())
            .border_1()
            .border_color(color_border())
            .shadow_lg()
            .accessibility_label(format!("{title}, {subtitle}"))
            .child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(cover(cover_url, 160.0, false))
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
                            .child(subtitle),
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
        cx: &mut Context<Self>,
    ) -> ListItem {
        let current = self
            .current_track
            .as_ref()
            .is_some_and(|t| t.id == track.id);
        let editable_row = editable_playlist.is_some();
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
        let item = ListItem::new(format!("track-{}-{}", track.id, index))
            .w_full()
            .px_3()
            .rounded_xl();
        let item = if compact_row {
            item.py_1()
        } else {
            item.py_2()
        };
        item.bg(if current {
            color_yellow().opacity(0.13)
        } else if multi_selected {
            color_yellow().opacity(0.09)
        } else if keyboard_selected {
            color_panel2().opacity(0.72)
        } else {
            color_black().opacity(0.0)
        })
        .border_1()
        .border_color(if multi_selected {
            color_yellow().opacity(0.36)
        } else if keyboard_selected {
            color_yellow().opacity(0.52)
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
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.queue_dragging.take().is_some() {
                    cx.notify();
                }
            }),
        )
        .child(
            div()
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(if narrow_row { 8.0 } else { 12.0 }))
                .child(
                    div()
                        .id(format!("play-track-{}-{}", track.id, index))
                        .h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(if narrow_row { 8.0 } else { 12.0 }))
                        .cursor_pointer()
                        .child(
                            div()
                                .w_6()
                                .text_xs()
                                .text_color(if current {
                                    color_accent_text()
                                } else {
                                    color_dim()
                                })
                                .child(format!("{}", index + 1)),
                        )
                        .when(!compact_row, |this| {
                            this.child(cover(track.cover_url("100x100"), 42.0, false))
                        })
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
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
                                                .font_medium()
                                                .text_color(if current {
                                                    color_accent_text()
                                                } else if unavailable {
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
                                                        .bg(color_yellow().opacity(0.16))
                                                        .text_color(color_accent_text())
                                                        .child(label),
                                                )
                                            },
                                        )
                                        .when(track.stream_finished, |this| {
                                            this.child(
                                                Icon::new(IconName::CircleCheck)
                                                    .small()
                                                    .text_color(color_accent_text()),
                                            )
                                        }),
                                )
                                .when(!compact_row, |this| {
                                    this.child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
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
                                let queue = match &tracks {
                                    TrackRowQueue::Snapshot(tracks) => tracks.as_ref().clone(),
                                    TrackRowQueue::LikedLibrary => this
                                        .library
                                        .as_ref()
                                        .map(|library| library.liked_tracks.clone())
                                        .unwrap_or_default(),
                                };
                                this.play_tracks_with_mode(queue, index, wave, cx);
                            }
                        })),
                )
                .when_some(
                    track
                        .artist_ids
                        .first()
                        .cloned()
                        .filter(|_| !very_narrow_row),
                    |this, artist_id| {
                        let artist_name = track.artists.first().cloned().unwrap_or_default();
                        this.child(
                            div()
                                .id(format!("track-artist-{}-{}", track.id, index))
                                .w_6()
                                .cursor_pointer()
                                .child(
                                    Icon::new(IconName::UserRound)
                                        .small()
                                        .text_color(color_dim()),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_artist(
                                        Artist {
                                            id: artist_id.clone(),
                                            name: artist_name.clone(),
                                            ..Default::default()
                                        },
                                        Some(window),
                                        cx,
                                    )
                                })),
                        )
                    },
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
                                .accessibility_label("Переместить в очереди выше")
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
                                .accessibility_label("Переместить в очереди ниже")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.move_queue_track(index, index + 1, cx);
                                })),
                        )
                    })
                })
                .when_some(editable_playlist.clone(), |this, playlist| {
                    this.child(
                        Button::new(format!("move-playlist-track-up-{}-{}", track.id, index))
                            .ghost()
                            .xsmall()
                            .icon(IconName::ChevronUp)
                            .accessibility_label("Переместить выше")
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
                            .accessibility_label("Переместить ниже")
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
                            .accessibility_label("Убрать из плейлиста")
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
                        .id(format!("track-like-{}-{}", track.id, index))
                        .w_6()
                        .cursor_pointer()
                        .child(Icon::new(IconName::Heart).small().text_color(if liked {
                            color_accent_text()
                        } else {
                            color_dim().opacity(0.48)
                        }))
                        .on_click(cx.listener({
                            let track = track.clone();
                            move |this, _, _, cx| this.toggle_track_like(track.clone(), cx)
                        })),
                )
                .child(
                    div()
                        .w(px(if very_narrow_row { 42.0 } else { 56.0 }))
                        .text_right()
                        .text_xs()
                        .text_color(color_muted())
                        .child(if track.duration_ms == 0 {
                            "—".into()
                        } else {
                            fmt_duration(track.duration_ms)
                        }),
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
        let item_count = track_count + usize::from(can_load_more);
        let show_album = self.viewport_width >= 1120.0;
        let list = uniform_list(
            "liked-tracks-virtual",
            item_count,
            cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                let retry_ready = this
                    .liked_tracks_retry_after
                    .is_none_or(|retry_after| Instant::now() >= retry_after);
                if can_load_more
                    && retry_ready
                    && range.end + 8 >= track_count
                    && !this.liked_tracks_loading
                {
                    cx.on_next_frame(window, |this, _, cx| {
                        if this.page == Page::Library && this.library_tab == LibraryTab::Tracks {
                            this.load_more_liked_tracks(cx);
                        }
                    });
                }
                range
                    .map(|index| {
                        if index < track_count {
                            let track = shared_library.liked_tracks[index].clone();
                            div()
                                .h(px(if this.compact_tracklist { 52.0 } else { 76.0 }))
                                .w_full()
                                .px_1()
                                .py_1()
                                .overflow_hidden()
                                .child(this.track_row(
                                    track,
                                    index,
                                    TrackRowQueue::LikedLibrary,
                                    false,
                                    None,
                                    false,
                                    show_album,
                                    this.focused_track_index == Some(index),
                                    cx,
                                ))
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

        div()
            .v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .p_2()
            .rounded_2xl()
            .bg(color_panel().opacity(0.72))
            .border_1()
            .border_color(color_border())
            .child(list)
    }

    fn track_list(&self, tracks: &[Track], cx: &mut Context<Self>) -> Div {
        self.track_list_with_wave(tracks, false, cx)
    }

    fn track_list_with_wave(&self, tracks: &[Track], wave: bool, cx: &mut Context<Self>) -> Div {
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
                    self.viewport_width >= 1120.0,
                    self.focused_track_index == Some(i),
                    cx,
                )
                .into_any_element()
            })
            .collect();
        div()
            .v_flex()
            .w_full()
            .gap_1()
            .p_2()
            .rounded_2xl()
            .bg(color_panel().opacity(0.72))
            .border_1()
            .border_color(color_border())
            .children(rows)
    }

    fn queue_track_list(&self, tracks: &[Track], wave: bool, cx: &mut Context<Self>) -> Div {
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
                    true,
                    self.viewport_width >= 1120.0,
                    self.focused_track_index == Some(i),
                    cx,
                )
                .into_any_element()
            })
            .collect();
        div()
            .v_flex()
            .w_full()
            .gap_1()
            .p_2()
            .rounded_2xl()
            .bg(color_panel().opacity(0.72))
            .border_1()
            .border_color(color_border())
            .children(rows)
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
                    cx,
                )
                .into_any_element()
            })
            .collect();
        div()
            .v_flex()
            .w_full()
            .gap_1()
            .p_2()
            .rounded_2xl()
            .bg(color_panel().opacity(0.72))
            .border_1()
            .border_color(color_border())
            .children(rows)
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
                    cx,
                )
                .into_any_element()
            })
            .collect();
        div()
            .v_flex()
            .w_full()
            .gap_1()
            .p_2()
            .rounded_2xl()
            .bg(color_panel().opacity(0.72))
            .border_1()
            .border_color(color_border())
            .children(rows)
    }

    fn play_all_button(
        &self,
        id: &'static str,
        tracks: Vec<Track>,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .primary()
            .icon(IconName::Play)
            .label("Слушать")
            .on_click(cx.listener(move |this, _, _, cx| {
                let playable: Vec<Track> = tracks
                    .iter()
                    .filter(|track| track.available && track.duration_ms > 0)
                    .cloned()
                    .collect();
                if playable.is_empty() {
                    this.show_error("В этом списке нет доступных треков".into());
                } else {
                    this.play_tracks(playable, 0, cx);
                }
            }))
    }

    fn collapsed_sidebar(&self) -> bool {
        self.viewport_width < 900.0
    }

    fn sidebar_width_for_viewport(&self, viewport_width: f32) -> f32 {
        if viewport_width < 900.0 {
            84.0
        } else if self.compact_sidebar {
            224.0
        } else {
            252.0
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
        .px_2()
        .rounded_xl();
        let item = if compact { item.py_1() } else { item.py_2() };
        item.accessibility_label(format!("Плейлист {}", playlist.title))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(if compact { 8.0 } else { 12.0 }))
                    .when(!compact, |this| {
                        this.child(cover(playlist.cover_url("100x100"), 34.0, false))
                    })
                    .child(
                        div()
                            .v_flex()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(color_fg())
                                    .child(playlist.title.clone()),
                            )
                            .when(!compact, |this| {
                                this.child(div().text_xs().text_color(color_dim()).child({
                                    let base = if playlist.owner.is_empty() {
                                        "Плейлист".to_string()
                                    } else {
                                        playlist.owner.clone()
                                    };
                                    if self
                                        .pinned_playlists
                                        .contains(&Self::playlist_key(&playlist))
                                    {
                                        format!("закреплён · {base}")
                                    } else {
                                        base
                                    }
                                }))
                            }),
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

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> Div {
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
                    .map(|playlist| self.sidebar_playlist_item(playlist, cx).into_any_element())
                    .collect()
            })
            .unwrap_or_default();

        let collapsed = self.collapsed_sidebar();
        let sidebar_width = self.sidebar_width_for_viewport(self.viewport_width);
        let sidebar = div().v_flex().w(px(sidebar_width)).h_full().flex_shrink_0();
        let sidebar = if collapsed {
            sidebar.p_3().gap_4()
        } else {
            sidebar.p_5().gap_6()
        };
        sidebar
            .bg(
                if self.page == Page::Wave && self.queue_is_wave && self.current_track.is_some() {
                    color_black().opacity(if light_theme() { 0.78 } else { 0.32 })
                } else {
                    color_black()
                },
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .when(collapsed, |this| this.justify_center())
                    .gap_2()
                    .child(
                        Icon::new(IconName::Asterisk)
                            .size_8()
                            .text_color(color_accent_text()),
                    )
                    .when(!collapsed, |this| {
                        this.child(
                            div()
                                .v_flex()
                                .child(
                                    div()
                                        .font_bold()
                                        .text_lg()
                                        .line_height(px(20.))
                                        .text_color(color_accent_text())
                                        .child("Yandex"),
                                )
                                .child(
                                    div()
                                        .font_bold()
                                        .text_lg()
                                        .line_height(px(20.))
                                        .text_color(color_accent_text())
                                        .child("Music"),
                                ),
                        )
                    }),
            )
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
                                self.tr("Моя Волна", "My Wave"),
                                IconName::AudioWaveform,
                                Page::Wave,
                            ),
                            "stations" => (
                                "nav-stations",
                                self.tr("Станции", "Stations"),
                                IconName::Radio,
                                Page::Stations,
                            ),
                            "home" => (
                                "nav-home",
                                self.tr("Для вас", "For You"),
                                IconName::Sparkles,
                                Page::Home,
                            ),
                            "library" => (
                                "nav-library",
                                self.tr("Моя коллекция", "Collection"),
                                IconName::Library,
                                Page::Library,
                            ),
                            "chart" => (
                                "nav-chart",
                                self.tr("Чарт", "Chart"),
                                IconName::ChartNoAxesColumn,
                                Page::Chart,
                            ),
                            "settings" => (
                                "nav-settings",
                                self.tr("Настройки", "Settings"),
                                IconName::Settings,
                                Page::Settings,
                            ),
                            _ => return None,
                        };
                        Some(self.nav_item(id, label, icon, page, cx).into_any_element())
                    })
                    .collect();
                div().v_flex().gap_1().children(nav_rows)
            })
            .when(!collapsed && !playlist_rows.is_empty(), |this| {
                this.child(
                    div()
                        .v_flex()
                        .gap_1()
                        .child(
                            div()
                                .px_2()
                                .pb_1()
                                .text_xs()
                                .font_medium()
                                .text_color(color_dim())
                                .child(self.tr("Плейлисты", "Playlists")),
                        )
                        .child(
                            div()
                                .v_flex()
                                .gap_1()
                                .max_h(px(330.))
                                .overflow_y_scrollbar()
                                .children(playlist_rows),
                        ),
                )
            })
            .child(div().flex_1())
            .when_some(self.account.clone(), |this, account| {
                let initial = account
                    .display_name
                    .chars()
                    .next()
                    .unwrap_or('Я')
                    .to_uppercase()
                    .collect::<String>();
                this.child(
                    div()
                        .id("sidebar-account")
                        .h_flex()
                        .items_center()
                        .when(collapsed, |this| this.justify_center())
                        .gap_3()
                        .p_2()
                        .rounded_xl()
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
                                .size_10()
                                .rounded_full()
                                .bg(color_panel2())
                                .border_1()
                                .border_color(if account.plus {
                                    color_yellow().opacity(0.72)
                                } else {
                                    color_border()
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(div().font_semibold().text_color(color_fg()).child(initial)),
                        )
                        .when(!collapsed, |this| {
                            this.child(
                                div()
                                    .v_flex()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_sm()
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(account.display_name),
                                    )
                                    .child(if account.plus {
                                        div()
                                            .px_2()
                                            .py_1()
                                            .rounded_full()
                                            .bg(color_yellow())
                                            .text_xs()
                                            .font_bold()
                                            .text_color(ON_YELLOW)
                                            .child("Plus")
                                    } else {
                                        div().text_xs().text_color(color_dim()).child("Без Plus")
                                    }),
                            )
                        }),
                )
            })
    }

    fn render_topbar(&mut self, cx: &mut Context<Self>) -> Div {
        div()
            .h_flex()
            .h(px(66.))
            .w_full()
            .flex_shrink_0()
            .items_center()
            .gap_4()
            .px_5()
            .when(
                !self.nav_history.is_empty() || !self.nav_forward.is_empty(),
                |this| {
                    this.child(
                        div()
                            .h_flex()
                            .gap_1()
                            .child(
                                Button::new("navigation-back")
                                    .ghost()
                                    .icon(IconName::ChevronLeft)
                                    .accessibility_label("Назад")
                                    .disabled(self.nav_history.is_empty())
                                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
                            )
                            .child(
                                Button::new("navigation-forward")
                                    .ghost()
                                    .icon(IconName::ChevronRight)
                                    .accessibility_label("Вперёд")
                                    .disabled(self.nav_forward.is_empty())
                                    .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx))),
                            ),
                    )
                },
            )
            .when(self.page == Page::Search, |this| {
                this.child(
                    div()
                        .w(px(590.))
                        .max_w_full()
                        .rounded_full()
                        .bg(color_panel().opacity(0.82))
                        .border_1()
                        .border_color(color_border())
                        .shadow_sm()
                        .child(
                            Input::new(&self.search_input)
                                .prefix(Icon::new(IconName::Search).small())
                                .cleanable(true),
                        ),
                )
            })
            .child(div().flex_1())
            .when_some(
                self.account.clone().filter(|_| !self.collapsed_sidebar()),
                |this, account| {
                    this.child(
                        div()
                            .h_flex()
                            .gap_2()
                            .items_center()
                            .rounded_full()
                            .px_3()
                            .py_2()
                            .bg(color_panel().opacity(0.82))
                            .border_1()
                            .border_color(color_border())
                            .child(if account.plus {
                                Icon::new(IconName::BadgeCheck)
                                    .small()
                                    .text_color(color_accent_text())
                            } else {
                                Icon::new(IconName::UserRound)
                                    .small()
                                    .text_color(color_muted())
                            })
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(color_fg())
                                    .child(account.display_name),
                            ),
                    )
                },
            )
    }

    fn render_home(&mut self, cx: &mut Context<Self>) -> Div {
        let dense_height = self.viewport_height < 620.0;
        let content_width = self.content_width_estimate();
        let title_size = if content_width < 520.0 {
            30.0
        } else if content_width < 760.0 {
            36.0
        } else {
            42.0
        };
        let continue_card_width = if content_width < 620.0 {
            content_width
        } else {
            ((content_width - 20.0) / 2.0).min(360.0)
        };
        let quick_card_width = if content_width >= 900.0 {
            ((content_width - 64.0) / 3.0).min(380.0)
        } else if content_width >= 620.0 {
            ((content_width - 28.0) / 2.0).min(380.0)
        } else {
            content_width
        };
        let hero_cover_size = if content_width < 520.0 {
            96.0
        } else if content_width < 760.0 {
            128.0
        } else {
            174.0
        };
        let hero_title_size = if content_width < 520.0 { 24.0 } else { 30.0 };
        let mut content = div()
            .v_flex()
            .w_full()
            .max_w(px(1760.))
            .when(dense_height, |this| this.gap_4().p_4())
            .when(!dense_height, |this| this.gap_7().p_6())
            .child(
                div()
                    .text_size(px(title_size))
                    .line_height(px(title_size))
                    .font_bold()
                    .text_color(color_fg())
                    .child(self.tr("Для вас и тренды", "For you and trends")),
            );
        content = content.child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .px_4()
                        .py_2()
                        .rounded_full()
                        .bg(color_panel2())
                        .border_1()
                        .border_color(color_yellow().opacity(0.72))
                        .text_sm()
                        .font_semibold()
                        .text_color(color_fg())
                        .child(self.tr("Для вас", "For you")),
                )
                .child(
                    div()
                        .id("home-trends-tab")
                        .px_4()
                        .py_2()
                        .rounded_full()
                        .bg(color_panel2())
                        .cursor_pointer()
                        .text_sm()
                        .font_medium()
                        .text_color(color_fg())
                        .child(self.tr("Тренды", "Trends"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_main_page(Page::Chart, cx);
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
                                        .rounded_2xl()
                                        .bg(color_yellow().opacity(0.09))
                                        .border_1()
                                        .border_color(color_yellow().opacity(0.22))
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
                                                            "Книга/подкаст"
                                                        } else {
                                                            "Продолжить"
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

        let liked_count = self
            .library
            .as_ref()
            .map(|library| library.liked_track_ids.len())
            .unwrap_or(0);
        let liked_cover = self
            .library
            .as_ref()
            .and_then(|library| library.liked_tracks.first())
            .map(|track| track.cover_url("400x400"))
            .filter(|url| !url.is_empty())
            .or_else(|| {
                self.home.as_ref().and_then(|home| {
                    home.personal_playlists
                        .first()
                        .map(|playlist| playlist.cover_url("400x400"))
                })
            })
            .unwrap_or_default();
        let wave_cover = self
            .current_track
            .as_ref()
            .or_else(|| self.wave_tracks.first())
            .map(|track| track.cover_url("400x400"))
            .filter(|url| !url.is_empty())
            .or_else(|| {
                self.home.as_ref().and_then(|home| {
                    home.personal_playlists
                        .first()
                        .map(|playlist| playlist.cover_url("400x400"))
                })
            })
            .unwrap_or_default();
        let discovery_cover = self
            .history
            .first()
            .map(|entry| entry.track.cover_url("400x400"))
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| liked_cover.clone());
        content = content.child(
            div()
                .h_flex()
                .w_full()
                .gap_4()
                .flex_wrap()
                .child(
                    div()
                        .id("home-liked-card")
                        .h_flex()
                        .w(px(quick_card_width))
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_2xl()
                        .bg(color_panel().opacity(0.88))
                        .border_1()
                        .border_color(color_border())
                        .cursor_pointer()
                        .child(cover(liked_cover, 64.0, false))
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(color_fg())
                                        .child(self.tr("Мне нравится", "Liked")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(color_muted())
                                        .child(fmt_track_count(liked_count)),
                                ),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .small()
                                .text_color(color_dim()),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.library_tab = LibraryTab::Tracks;
                            this.open_main_page(Page::Library, cx);
                        })),
                )
                .child(
                    div()
                        .id("home-wave-card")
                        .h_flex()
                        .w(px(quick_card_width))
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_2xl()
                        .bg(linear_gradient(
                            110.,
                            linear_color_stop(
                                gpui_kit::Hsla {
                                    h: 0.98,
                                    s: 0.68,
                                    l: 0.22,
                                    a: 1.0,
                                },
                                0.,
                            ),
                            linear_color_stop(
                                if light_theme() {
                                    gpui_kit::Hsla {
                                        h: 0.02,
                                        s: 0.68,
                                        l: 0.42,
                                        a: 1.0,
                                    }
                                } else {
                                    color_panel().opacity(0.94)
                                },
                                1.,
                            ),
                        ))
                        .border_1()
                        .border_color(color_border())
                        .cursor_pointer()
                        .child(cover(wave_cover, 64.0, false))
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(ON_VIVID)
                                        .child(self.tr("Моя Волна", "My Wave")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(ON_VIVID.opacity(0.78))
                                        .child("персональное радио"),
                                ),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .small()
                                .text_color(ON_VIVID.opacity(0.72)),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_main_page(Page::Wave, cx);
                        })),
                )
                .child(
                    div()
                        .id("home-discovery-card")
                        .h_flex()
                        .w(px(quick_card_width))
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_2xl()
                        .bg(color_panel().opacity(0.88))
                        .border_1()
                        .border_color(color_yellow().opacity(0.18))
                        .cursor_pointer()
                        .child(cover(discovery_cover, 64.0, false))
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(color_fg())
                                        .child(self.tr("Discovery mix", "Discovery mix")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(color_muted())
                                        .child("серверные похожие треки"),
                                ),
                        )
                        .child(
                            Icon::new(IconName::Sparkles)
                                .small()
                                .text_color(color_accent_text()),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.load_discovery_mix(cx);
                        })),
                ),
        );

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
                                .rounded_2xl()
                                .bg(color_panel().opacity(0.82))
                                .border_1()
                                .border_color(color_border())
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
            return content.child(skeleton_page("Загружаю персональные рекомендации…", false));
        }
        let Some(home) = self.home.clone() else {
            return content.child("Пока нет данных. Проверьте подключение.");
        };

        if let Some(featured) = home.personal_playlists.first().cloned() {
            let featured_open = featured.clone();
            content = content.child(
                div()
                    .h_flex()
                    .w_full()
                    .min_h(px(if dense_height { 168.0 } else { 218.0 }))
                    .rounded_3xl()
                    .when(content_width < 620.0, |this| this.p_4().gap_4())
                    .when(content_width >= 620.0, |this| this.p_6().gap_6())
                    .bg(linear_gradient(
                        125.,
                        linear_color_stop(color_yellow().opacity(0.22), 0.),
                        linear_color_stop(color_panel().opacity(0.96), 0.58),
                    ))
                    .border_1()
                    .border_color(color_yellow().opacity(0.18))
                    .shadow_lg()
                    .child(
                        div()
                            .v_flex()
                            .gap_3()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(color_accent_text())
                                    .child("ПЕРСОНАЛЬНЫЙ МИКС"),
                            )
                            .child(
                                div()
                                    .text_size(px(hero_title_size))
                                    .line_height(px(hero_title_size + 2.0))
                                    .font_bold()
                                    .text_color(color_fg())
                                    .child(featured.title.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(color_muted())
                                    .child(featured.description.clone()),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        Button::new("hero-wave")
                                            .primary()
                                            .icon(IconName::Play)
                                            .label(self.tr("Слушать Волну", "Play Wave"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.load_wave(true, cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("hero-featured")
                                            .ghost()
                                            .label(self.tr("Открыть плейлист", "Open playlist"))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_playlist(
                                                    featured_open.clone(),
                                                    Some(window),
                                                    cx,
                                                )
                                            })),
                                    ),
                            ),
                    )
                    .child(cover(featured.cover_url("400x400"), hero_cover_size, false)),
            );
        }

        if !home.personal_playlists.is_empty() {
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(self.tr("Собираем для вас", "Made for you")))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
        }
        if !self.loved_releases.is_empty() {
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(
                        self.tr("Новое у любимых артистов", "New from loved artists"),
                    ))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
        } else if self.loved_releases_loading {
            content = content.child(muted("Проверяю новые релизы любимых артистов…"));
        }
        if !home.new_albums.is_empty() {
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(self.tr("Новые релизы", "New releases")))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
        }
        if !home.new_playlists.is_empty() {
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(
                        self.tr("Популярные плейлисты", "Popular playlists"),
                    ))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
        }
        if !home.chart.is_empty() {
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
                                self.tr("Чарт прямо сейчас", "Chart right now"),
                            ))
                            .child(self.play_all_button("play-chart-home", home.chart.clone(), cx)),
                    )
                    .child(
                        self.track_list(
                            &home.chart.iter().take(10).cloned().collect::<Vec<_>>(),
                            cx,
                        ),
                    ),
            );
        }
        content
    }

    fn render_search(&mut self, cx: &mut Context<Self>) -> Div {
        let dense_height = self.viewport_height < 620.0;
        let mut content = div()
            .v_flex()
            .w_full()
            .when(dense_height, |this| this.gap_4().p_4())
            .when(!dense_height, |this| this.gap_7().p_6());
        if self.query.trim().is_empty() {
            let recent = self.recent_searches.clone();
            return content
                .child(section_title(self.tr("Поиск", "Search")))
                .child(muted("Введите запрос сверху или вставьте ссылку music.yandex.ru — поиск начнётся автоматически"))
                .when(!recent.is_empty(), |this| {
                    this.child(section_title(self.tr("Недавние запросы", "Recent searches"))).child(
                        div().h_flex().gap_2().flex_wrap().children(recent.into_iter().map(|query| {
                            div()
                                .id(format!("recent-search-{}", query))
                                .px_3()
                                .py_2()
                                .rounded_full()
                                .bg(color_panel())
                                .border_1()
                                .border_color(color_border())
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
        if self.search_loading {
            return content.child(skeleton_page(
                "Ищу по трекам, альбомам, книгам и плейлистам…",
                true,
            ));
        }
        let Some(results) = self.search_results.clone() else {
            return content.child(empty_state(
                self.tr("Ничего не найдено", "Nothing found"),
                "Попробуйте изменить запрос или проверить написание.",
            ));
        };
        let filter_button = |filter: SearchFilter, label: &'static str, cx: &mut Context<Self>| {
            let active = self.search_filter == filter;
            Button::new(match filter {
                SearchFilter::All => "search-filter-all",
                SearchFilter::Tracks => "search-filter-tracks",
                SearchFilter::Albums => "search-filter-albums",
                SearchFilter::Artists => "search-filter-artists",
                SearchFilter::Playlists => "search-filter-playlists",
                SearchFilter::Books => "search-filter-books",
            })
            .label(label)
            .rounded_full()
            .ghost()
            .selected(active)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.search_filter = filter;
                cx.notify();
            }))
        };
        content = content.child(
            div()
                .h_flex()
                .gap_2()
                .flex_wrap()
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
                )),
        );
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(self.tr("Артисты", "Artists")))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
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
                            .child(section_title("Главы и выпуски"))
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(self.tr("Альбомы", "Albums")))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title("Книги и подкасты"))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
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
            content = content.child(
                div()
                    .v_flex()
                    .gap_3()
                    .child(section_title(self.tr("Плейлисты", "Playlists")))
                    .child(div().h_flex().gap_4().flex_wrap().children(cards)),
            );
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
            .when(!dense_height, |this| this.gap_5().p_6());
        if virtual_tracks {
            content = content.h_full().min_h_0().overflow_hidden();
        }
        if self.library_loading {
            return content.child(skeleton_page(
                "Загружаю библиотеку…",
                self.library_tab == LibraryTab::Tracks,
            ));
        }
        let Some(library) = self.library.clone() else {
            return content.child("Библиотека пока пуста");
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
            .bg(color_panel().opacity(0.72))
            .border_1()
            .border_color(color_border())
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
                .child(section_title(self.tr("Моя музыка", "My music")))
                .child(library_tabs)
        } else {
            div()
                .h_flex()
                .items_center()
                .justify_between()
                .child(section_title(self.tr("Моя музыка", "My music")))
                .child(library_tabs)
        };
        content = content.child(library_header);

        match self.library_tab {
            LibraryTab::Tracks => {
                content = content.child(
                    div()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .child(section_title(self.tr("Мне нравится", "Liked")))
                        .child(
                            Button::new("play-liked")
                                .primary()
                                .icon(IconName::Play)
                                .label(self.tr("Слушать", "Play"))
                                .loading(self.liked_tracks_loading)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.play_liked_collection(cx)),
                                ),
                        ),
                );
                let total_liked = library.liked_track_ids.len();
                let loaded_liked = library.liked_tracks.len();
                content = content.child(div().px_1().child(muted(format!(
                    "Показано {} из {} · остальные подгружаются при прокрутке",
                    fmt_track_count(loaded_liked),
                    fmt_track_count(total_liked)
                ))));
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
                            .child(
                                Button::new("create-playlist")
                                    .primary()
                                    .icon(IconName::Plus)
                                    .label("Создать плейлист")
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
                                    .label("Импортировать метаданные")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.import_playlist(window, cx)
                                    })),
                            )
                            .child(muted("только список треков, без аудиофайлов")),
                    );
                let cards: Vec<AnyElement> = library
                    .playlists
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
                        this.child(div().h_flex().gap_4().flex_wrap().children(cards))
                    });
            }
            LibraryTab::Albums => {
                let cards: Vec<AnyElement> = library
                    .albums
                    .iter()
                    .filter(|album| !matches!(album.content_type.as_str(), "podcast" | "audiobook"))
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
                        this.child(div().h_flex().gap_4().flex_wrap().children(cards))
                    });
            }
            LibraryTab::Artists => {
                let cards: Vec<AnyElement> = library
                    .artists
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
                        this.child(div().h_flex().gap_4().flex_wrap().children(cards))
                    });
            }
            LibraryTab::Podcasts => {
                let all_shelf_albums: Vec<crate::api::Album> = library
                    .albums
                    .iter()
                    .filter(|album| matches!(album.content_type.as_str(), "podcast" | "audiobook"))
                    .cloned()
                    .collect();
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
                    "Продолжить".into(),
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
                    "Моя полка".into(),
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
                            let button = Button::new("podcast-filter-all").label("Все").on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.podcast_filter = PodcastShelfFilter::All;
                                    cx.notify();
                                }),
                            );
                            if self.podcast_filter == PodcastShelfFilter::All {
                                button.primary()
                            } else {
                                button.ghost()
                            }
                        })
                        .child({
                            let button = Button::new("podcast-filter-podcasts")
                                .label("Подкасты")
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
                                .label("Аудиокниги")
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
                                    .child(section_title("Моя полка"))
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
                        this.child(div().h_flex().gap_4().flex_wrap().children(cards))
                    });
            }
            LibraryTab::History => {
                let tracks: Vec<Track> = self
                    .history
                    .iter()
                    .take(120)
                    .map(|entry| entry.track.clone())
                    .collect();
                content = content
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(section_title(self.tr("Недавно слушали", "Recently played")))
                            .child(muted("Локальная история этого клиента · до 300 записей")),
                    )
                    .when(tracks.is_empty(), |this| {
                        this.child(empty_state(
                            "История пока пуста",
                            "Запустите трек, главу книги или выпуск подкаста — они появятся здесь.",
                        ))
                    })
                    .when(!tracks.is_empty(), |this| {
                        this.child(self.track_list(&tracks, cx))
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
                content = content
                    .child(section_title(self.tr("Локальная статистика", "Local statistics")))
                    .child(muted("Яндекс не отдаёт персональную статистику прослушивания, поэтому здесь только данные, собранные этим клиентом на устройстве."))
                    .child(
                        div().h_flex().gap_3().flex_wrap()
                            .child(div().v_flex().min_w(px(180.)).p_4().rounded_xl().bg(color_panel()).child(div().text_2xl().font_bold().text_color(color_accent_text()).child(format!("{hours:.1} ч"))).child(muted("время прослушивания")))
                            .child(div().v_flex().min_w(px(180.)).p_4().rounded_xl().bg(color_panel()).child(div().text_2xl().font_bold().text_color(color_accent_text()).child(self.stats.completed_plays.to_string())).child(muted("дослушано треков")))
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
                    .when(artists.is_empty(), |this| this.child(muted("Пока недостаточно данных")))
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
                            div().child(muted("Пока недостаточно данных"))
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
            .when(!dense_height, |this| this.gap_5().p_6())
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .child(section_title("Чарт Яндекс Музыки"))
                    .child(self.play_all_button("play-chart", chart.clone(), cx)),
            )
            .when(chart.is_empty(), |this| this.child("Чарт ещё загружается"))
            .when(!chart.is_empty(), |this| {
                this.child(self.track_list(&chart, cx))
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn wave_mood_button(
        &self,
        id: &'static str,
        label: &'static str,
        seed: &'static str,
        color_a: gpui_kit::Hsla,
        color_b: gpui_kit::Hsla,
        rail_width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.wave_seed.as_deref() == Some(seed);
        let compact_rail = rail_width < 248.0;
        div()
            .id(id)
            .h_flex()
            .w_full()
            .items_center()
            .gap_2()
            .px_2()
            .py_2()
            .rounded_2xl()
            .cursor_pointer()
            .bg(if selected {
                color_fg().opacity(0.1)
            } else {
                color_black().opacity(0.0)
            })
            .border_1()
            .border_color(if selected {
                color_a.opacity(0.42)
            } else {
                color_fg().opacity(0.0)
            })
            .child(
                div()
                    .relative()
                    .w(px(if compact_rail { 36.0 } else { 44.0 }))
                    .h(px(if compact_rail { 36.0 } else { 44.0 }))
                    .rounded_xl()
                    .overflow_hidden()
                    .flex_shrink_0()
                    .bg(linear_gradient(
                        135.,
                        linear_color_stop(color_a, 0.),
                        linear_color_stop(color_b, 1.),
                    ))
                    .border_1()
                    .border_color(if selected {
                        color_fg().opacity(0.34)
                    } else {
                        color_fg().opacity(0.1)
                    })
                    .shadow_lg()
                    .child(
                        div()
                            .absolute()
                            .right(px(2.))
                            .top(px(2.))
                            .w(px(15.))
                            .h(px(15.))
                            .rounded_full()
                            .bg(color_fg().opacity(0.22)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(3.))
                            .bottom(px(3.))
                            .w(px(12.))
                            .h(px(12.))
                            .rounded_full()
                            .bg(SCRIM_BLACK.opacity(0.18)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .top(px(12.))
                            .w(px(11.))
                            .h(px(11.))
                            .rounded_full()
                            .bg(color_b.opacity(0.72)),
                    ),
            )
            .child(
                div().v_flex().min_w_0().flex_1().child(
                    div()
                        .truncate()
                        .text_sm()
                        .font_semibold()
                        .text_color(if selected {
                            color_fg()
                        } else {
                            color_fg().opacity(0.82)
                        })
                        .child(label),
                ),
            )
            .when(selected, |this| {
                this.child(
                    div()
                        .w(px(7.))
                        .h(px(7.))
                        .rounded_full()
                        .flex_shrink_0()
                        .bg(color_yellow())
                        .shadow_lg(),
                )
            })
            .hover(|this| this.bg(color_fg().opacity(0.065)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.load_wave_with_seed(Some(seed.to_string()), true, cx)
            }))
    }

    fn wave_mood_chip(
        &self,
        id: &'static str,
        label: &'static str,
        seed: &'static str,
        color_a: gpui_kit::Hsla,
        color_b: gpui_kit::Hsla,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.wave_seed.as_deref() == Some(seed);
        div()
            .id(id)
            .h_flex()
            .items_center()
            .gap_1()
            .px_3()
            .py_2()
            .rounded_full()
            .cursor_pointer()
            .bg(if selected {
                color_fg().opacity(0.12)
            } else {
                color_black().opacity(0.2)
            })
            .border_1()
            .border_color(if selected {
                color_yellow().opacity(0.72)
            } else {
                color_fg().opacity(0.1)
            })
            .child(
                div()
                    .w(px(14.))
                    .h(px(14.))
                    .rounded_full()
                    .bg(linear_gradient(
                        135.,
                        linear_color_stop(color_a, 0.),
                        linear_color_stop(color_b, 1.),
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(if selected {
                        color_fg()
                    } else {
                        color_fg().opacity(0.72)
                    })
                    .child(label),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.load_wave_with_seed(Some(seed.to_string()), true, cx)
            }))
    }

    fn render_stations(&mut self, cx: &mut Context<Self>) -> Div {
        let dense_height = self.viewport_height < 620.0;
        let content_width = self.content_width_estimate();
        let title_size = if content_width < 520.0 {
            30.0
        } else if content_width < 760.0 {
            36.0
        } else {
            42.0
        };
        let mut content = div()
            .v_flex()
            .w_full()
            .max_w(px(1760.))
            .when(dense_height, |this| this.gap_4().p_4())
            .when(!dense_height, |this| this.gap_6().p_6())
            .child(
                div()
                    .text_size(px(title_size))
                    .line_height(px(title_size))
                    .font_bold()
                    .text_color(color_fg())
                    .child(self.tr("Настроения и жанры", "Moods and genres")),
            )
            .child(muted("Это серверные Rotor-станции Яндекса, а не локальный алгоритм клиента. Выбор станции сразу запускает её волну."));
        if self.stations_loading {
            return content.child(skeleton_page("Загружаю серверные станции…", false));
        }
        if self.stations.is_empty() {
            return content.child(empty_state(
                "Станции пока не загружены",
                "Проверьте сеть или откройте раздел ещё раз — список приходит из Rotor API.",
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
                                div()
                                    .id(format!("station-{}", station.seed.replace(':', "-")))
                                    .h_flex()
                                    .w(px(station_width))
                                    .items_center()
                                    .gap_3()
                                    .p_3()
                                    .rounded_2xl()
                                    .bg(color_panel().opacity(0.84))
                                    .border_1()
                                    .border_color(color_border())
                                    .cursor_pointer()
                                    .child(cover(station.image_url.clone(), 58.0, false))
                                    .child(
                                        div()
                                            .v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .line_height(px(18.))
                                                    .whitespace_normal()
                                                    .line_clamp(2)
                                                    .font_semibold()
                                                    .text_color(color_fg())
                                                    .child(station.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(color_muted())
                                                    .child(
                                                        if station.description.is_empty()
                                                            || station.description == "Моя волна"
                                                        {
                                                            match station.kind.as_str() {
                                                                "mood" => {
                                                                    "Волна по настроению".into()
                                                                }
                                                                "genre" => "Жанровая волна".into(),
                                                                "activity" => {
                                                                    "Волна для активности".into()
                                                                }
                                                                _ => "Персональная станция".into(),
                                                            }
                                                        } else {
                                                            station.description.clone()
                                                        },
                                                    ),
                                            ),
                                    )
                                    .child(
                                        Icon::new(IconName::Play)
                                            .small()
                                            .text_color(color_accent_text()),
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
        let wave_active = self.queue_is_wave && self.current_track.is_some();
        let current = if self.queue_is_wave {
            self.current_track.clone()
        } else {
            None
        };
        let current_liked = current
            .as_ref()
            .map(|track| self.liked_ids.contains(&track.id))
            .unwrap_or(false);
        let track_progress = if self.duration > 0.0 {
            (self.position / self.duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let buffer_progress = self.audio_buffer_fraction().clamp(0.0, 1.0);
        let animation_quality = self.effective_animation_quality();
        let next_wave_track = if wave_active && !self.wave_focus_mode {
            self.queue_index
                .and_then(|index| self.queue.get(index + 1))
                .cloned()
        } else {
            None
        };
        let viewport_width: f32 = viewport.width.into();
        let viewport_height: f32 = viewport.height.into();
        // `viewport` здесь — всё окно, а не только правая контентная область.
        // Без вычитания sidebar адаптивные размеры Волны системно завышались.
        let sidebar_width = if self.wave_focus_mode {
            0.0
        } else {
            self.sidebar_width_for_viewport(viewport_width)
        };
        let content_width = (viewport_width - sidebar_width).max(360.0);
        let compact_width = content_width < 1120.0;
        let short_layout = viewport_height < 740.0;
        let very_short_layout = viewport_height < 590.0;
        let lyric_window = current.as_ref().and_then(|track| {
            if self.lyrics_track_id.as_ref() == Some(&track.id) {
                self.lyrics
                    .as_deref()
                    .and_then(|lines| wave_lyric_window(lines, self.position))
            } else {
                None
            }
        });
        let karaoke_visible = lyric_window.is_some() && !very_short_layout;
        let rail_width = if compact_width || self.wave_focus_mode || content_width < 980.0 {
            0.0
        } else {
            // Панель настроения масштабируется вместе с контентом, а не прыгает
            // между двумя фиксированными размерами при изменении окна.
            (content_width * 0.235).clamp(218.0, 292.0)
        };
        let central_width = (content_width - rail_width - 64.0).max(280.0);
        let wave_title_size = if very_short_layout {
            34.0
        } else if short_layout {
            44.0
        } else if compact_width {
            60.0
        } else {
            82.0
        } - if karaoke_visible { 10.0 } else { 0.0 };
        let cover_size: f32 = (if very_short_layout {
            118.0_f32
        } else if short_layout {
            150.0
        } else if compact_width {
            190.0
        } else {
            230.0
        } - if karaoke_visible { 14.0 } else { 0.0 })
        .max(104.0_f32);
        let transport_width = (central_width - 20.0)
            .clamp(300.0, 820.0)
            .min(central_width);
        let max_capsule_width = (transport_width - 108.0).max(80.0);
        let capsule_width = (transport_width - 120.0).max(120.0).min(max_capsule_width);
        let wave_heading = match self.wave_seed.as_deref() {
            Some("mood:energetic") => self.tr("Волна энергии", "Energy Vibe"),
            Some("mood:calm") => self.tr("Волна спокойствия", "Calm Vibe"),
            Some("mood:happy") => self.tr("Волна счастья", "Happy Vibe"),
            Some("genre:electronic") => self.tr("Электронная волна", "Electronic Vibe"),
            _ => self.tr("Моя Волна", "My Vibe"),
        };
        let vertical_gap = if short_layout { 8.0 } else { 16.0 };
        let vertical_padding = if short_layout { 10.0 } else { 22.0 };
        let mood_rows: Vec<AnyElement> = if rail_width > 0.0 {
            [
                (
                    "wave-mood-energy",
                    "Энергия",
                    "mood:energetic",
                    gpui_kit::Hsla {
                        h: 0.13,
                        s: 1.0,
                        l: 0.56,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.055,
                        s: 1.0,
                        l: 0.52,
                        a: 1.0,
                    },
                    0.0,
                ),
                (
                    "wave-mood-calm",
                    "Спокойствие",
                    "mood:calm",
                    gpui_kit::Hsla {
                        h: 0.62,
                        s: 0.78,
                        l: 0.58,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.76,
                        s: 0.76,
                        l: 0.56,
                        a: 1.0,
                    },
                    18.0,
                ),
                (
                    "wave-mood-happy",
                    "Счастье",
                    "mood:happy",
                    gpui_kit::Hsla {
                        h: 0.9,
                        s: 0.9,
                        l: 0.62,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.13,
                        s: 1.0,
                        l: 0.58,
                        a: 1.0,
                    },
                    5.0,
                ),
                (
                    "wave-mood-electronic",
                    "Электроника",
                    "genre:electronic",
                    gpui_kit::Hsla {
                        h: 0.74,
                        s: 0.88,
                        l: 0.6,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.56,
                        s: 0.9,
                        l: 0.58,
                        a: 1.0,
                    },
                    24.0,
                ),
            ]
            .into_iter()
            .map(|(id, label, seed, color_a, color_b, offset)| {
                let _ = offset;
                self.wave_mood_button(id, label, seed, color_a, color_b, rail_width, cx)
                    .into_any_element()
            })
            .collect()
        } else {
            Vec::new()
        };
        let compact_mood_rows: Vec<AnyElement> = if rail_width == 0.0 && !self.wave_focus_mode {
            [
                (
                    "wave-mood-energy",
                    "Энергия",
                    "mood:energetic",
                    gpui_kit::Hsla {
                        h: 0.13,
                        s: 1.0,
                        l: 0.56,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.055,
                        s: 1.0,
                        l: 0.52,
                        a: 1.0,
                    },
                ),
                (
                    "wave-mood-calm",
                    "Спокойно",
                    "mood:calm",
                    gpui_kit::Hsla {
                        h: 0.62,
                        s: 0.78,
                        l: 0.58,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.76,
                        s: 0.76,
                        l: 0.56,
                        a: 1.0,
                    },
                ),
                (
                    "wave-mood-happy",
                    "Счастье",
                    "mood:happy",
                    gpui_kit::Hsla {
                        h: 0.9,
                        s: 0.9,
                        l: 0.62,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.13,
                        s: 1.0,
                        l: 0.58,
                        a: 1.0,
                    },
                ),
                (
                    "wave-mood-electronic",
                    "Электро",
                    "genre:electronic",
                    gpui_kit::Hsla {
                        h: 0.74,
                        s: 0.88,
                        l: 0.6,
                        a: 1.0,
                    },
                    gpui_kit::Hsla {
                        h: 0.56,
                        s: 0.9,
                        l: 0.58,
                        a: 1.0,
                    },
                ),
            ]
            .into_iter()
            .map(|(id, label, seed, color_a, color_b)| {
                self.wave_mood_chip(id, label, seed, color_a, color_b, cx)
                    .into_any_element()
            })
            .collect()
        } else {
            Vec::new()
        };

        div()
            .v_flex()
            .relative()
            .w_full()
            .h_full()
            .overflow_hidden()
            .bg(if wave_active { color_black().opacity(0.1) } else { color_black() })
            .when(!wave_active, |this| {
                this.child(wave_particles(
                    false,
                    animation_quality,
                    viewport_width,
                    viewport_height,
                    self.animation_style,
                    self.cover_palette,
                    self.audio_envelope.as_ref().and_then(|envelope| envelope.beat_ms),
                    self.wave_audio_bands(),
                    self.background_intensity,
                    self.wave_seed.as_deref(),
                ))
            })
            .child(
                div()
                    .h_flex()
                    .w_full()
                    .h_full()
                    .when(rail_width > 0.0, |this| {
                        this.child(
                            div()
                                .v_flex()
                                .w(px(rail_width))
                                .h_full()
                                .flex_shrink_0()
                                .gap_2()
                                .p_5()
                                .child(
                                    div()
                                        .px_2()
                                        .pb_1()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(color_fg().opacity(0.58))
                                        .child("Настроение Волны"),
                                )
                                .children(mood_rows)
                                .child(div().flex_1()),
                        )
                    })
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .items_center()
                            .justify_center()
                            .gap(px(vertical_gap))
                            .p(px(vertical_padding))
                            .when(rail_width == 0.0, |this| {
                                this.child(
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .justify_center()
                                        .gap_1()
                                        .flex_wrap()
                                        .children(compact_mood_rows),
                                )
                            })
                            .when_some(lyric_window.clone().filter(|_| karaoke_visible), |this, window| {
                                this.child(
                                    div()
                                        .id("wave-karaoke-open")
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| this.open_lyrics(cx)))
                                        .child(wave_karaoke_block(
                                            window,
                                            compact_width,
                                            short_layout,
                                            central_width.min(if self.wave_focus_mode { 860.0 } else { 680.0 }),
                                        )),
                                )
                            })
                            .when_some(current.clone(), |this, track| {
                                let context_track = track.clone();
                                let progress_label = if self.audio_loading {
                                    format!("Загружаю {} — {}", track.artist_line(), track.title)
                                } else {
                                    format!("{} — {}", track.artist_line(), track.title)
                                };
                                this.child(
                                    div()
                                        .id("wave-current-stage")
                                        .v_flex()
                                        .relative()
                                        .w_full()
                                        .max_w(px(920.))
                                        .items_center()
                                        .gap(px(if short_layout { 8.0 } else { 12.0 }))
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener({
                                                let track = context_track.clone();
                                                move |this, event: &MouseDownEvent, _, cx| {
                                                    this.open_current_track_context_menu(
                                                        track.clone(),
                                                        event.position,
                                                        cx,
                                                    );
                                                }
                                            }),
                                        )
                                        .child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .right_0()
                                                .h_flex()
                                                .gap_2()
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
                                                        if self.wave_focus_mode { IconName::Minimize } else { IconName::Maximize },
                                                        34.0,
                                                        self.wave_focus_mode,
                                                    )
                                                    .id("wave-utility-focus")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.toggle_wave_focus_mode(cx)
                                                    })),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .pt(px(if short_layout { 24.0 } else { 32.0 }))
                                                .text_center()
                                                .font_bold()
                                                .text_size(px(wave_title_size))
                                                .line_height(px(wave_title_size))
                                                .text_color(color_fg())
                                                .child(wave_heading),
                                        )
                                        .child(
                                            div()
                                                .id("wave-current-cover")
                                                .relative()
                                                .p(px(7.))
                                                .rounded(px(28.))
                                                .bg(color_black().opacity(0.32))
                                                .border_1()
                                                .border_color(color_fg().opacity(0.1))
                                                .shadow_lg()
                                                .child(cover(track.cover_url("400x400"), cover_size, false))
                                                .child(
                                                    div()
                                                        .absolute()
                                                        .bottom(px(-11.))
                                                        .left(relative(0.5))
                                                        .ml(-px(50.))
                                                        .w(px(100.))
                                                        .h(px(26.))
                                                        .rounded_full()
                                                        .bg(color_black().opacity(0.72))
                                                        .border_1()
                                                        .border_color(color_fg().opacity(0.08))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(12.5))
                                                        .font_semibold()
                                                        .text_color(color_fg().opacity(0.88))
                                                        .child(format!(
                                                            "{} / {}",
                                                            fmt_secs(self.position),
                                                            fmt_secs(self.duration)
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .h_flex()
                                                .w(px(transport_width))
                                                .items_center()
                                                .justify_center()
                                                .gap_2()
                                                .child(
                                                    wave_circle_control(IconName::ThumbsDown, 46.0, false)
                                                        .id("wave-dislike-current")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.dislike_current(cx)
                                                        })),
                                                )
                                                .child(
                                                    div()
                                                        .id("wave-progress-capsule")
                                                        .relative()
                                                        .w(px(capsule_width))
                                                        .h(px(if short_layout { 50.0 } else { 64.0 }))
                                                        .flex_shrink_0()
                                                        .overflow_hidden()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(color_black().opacity(0.34))
                                                        .border_1()
                                                        .border_color(color_fg().opacity(0.08))
                                                        .shadow_lg()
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
                                                        .on_drag(WaveSeekDrag, |drag, _, _, cx| {
                                                            cx.new(|_| drag.clone())
                                                        })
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
                                                                .top_0()
                                                                .bottom_0()
                                                                .w(relative(buffer_progress))
                                                                .bg(color_fg().opacity(0.065)),
                                                        )
                                                        .child(
                                                            div()
                                                                .absolute()
                                                                .left_0()
                                                                .top_0()
                                                                .bottom_0()
                                                                .w(relative(track_progress as f32))
                                                                .bg(color_yellow().opacity(0.30)),
                                                        )
                                                        .child(
                                                            div()
                                                                .absolute()
                                                                .left(relative((track_progress as f32).clamp(0.012, 0.988)))
                                                                .top(px(9.))
                                                                .bottom(px(9.))
                                                                .w(px(2.5))
                                                                .rounded_full()
                                                                .bg(color_yellow().opacity(0.88))
                                                                .shadow_lg(),
                                                        )
                                                        .child(
                                                            div()
                                                                .absolute()
                                                                .inset_0()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .px_5()
                                                                .child(
                                                                    div()
                                                                        .truncate()
                                                                        .text_center()
                                                                        .text_size(px(if compact_width { 16.5 } else { 19.0 }))
                                                                        .font_semibold()
                                                                        .text_color(color_fg().opacity(0.92))
                                                                        .child(progress_label),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .absolute()
                                                                .inset_0()
                                                                .opacity(0.01)
                                                                .child(
                                                                    Slider::new(&self.seek_slider)
                                                                        .tab_stop(false)
                                                                        .accessibility_label("Перемотка трека"),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    wave_circle_control(IconName::Heart, 46.0, current_liked)
                                                        .id("wave-like-current")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_like_current(cx)
                                                        })),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .justify_center()
                                                .gap_4()
                                                .child(
                                                    wave_circle_control(IconName::SkipBack, 44.0, false)
                                                        .id("wave-prev-main")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.previous_track(cx)
                                                        })),
                                                )
                                                .child(
                                                    div()
                                                        .id("wave-play-main")
                                                        .w(px(if short_layout { 58.0 } else { 70.0 }))
                                                        .h(px(if short_layout { 58.0 } else { 70.0 }))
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
                                                            .size_8()
                                                            .text_color(ON_YELLOW),
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_play(cx)
                                                        })),
                                                )
                                                .child(
                                                    wave_circle_control(IconName::SkipForward, 44.0, false)
                                                        .id("wave-next-main")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.next_track(true, cx)
                                                        })),
                                                ),
                                        )
                                        .when_some(
                                            next_wave_track.clone().filter(|_| !short_layout),
                                            |this, next| {
                                                this.child(
                                                    div()
                                                        .id("wave-next-preview")
                                                        .h_flex()
                                                        .w(px((transport_width * 0.62).clamp(260.0, 480.0)))
                                                        .items_center()
                                                        .gap_2()
                                                        .px_3()
                                                        .py_2()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(color_black().opacity(0.22))
                                                        .border_1()
                                                        .border_color(color_fg().opacity(0.08))
                                                        .child(cover(next.cover_url("100x100"), 26.0, false))
                                                        .child(
                                                            div()
                                                                .v_flex()
                                                                .min_w_0()
                                                                .flex_1()
                                                                .child(
                                                                    div()
                                                                        .text_size(px(10.5))
                                                                        .font_semibold()
                                                                        .text_color(color_yellow().opacity(0.82))
                                                                        .child(self.tr("Дальше в Волне", "Next in Vibe")),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .truncate()
                                                                        .text_xs()
                                                                        .text_color(color_fg().opacity(0.78))
                                                                        .child(format!(
                                                                            "{} — {}",
                                                                            next.artist_line(),
                                                                            next.title
                                                                        )),
                                                                ),
                                                        )
                                                        .child(
                                                            Icon::new(IconName::ListMusic)
                                                                .small()
                                                                .text_color(color_fg().opacity(0.52)),
                                                        )
                                                        .hover(|this| this.bg(color_fg().opacity(0.08)))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.open_main_page(Page::Queue, cx)
                                                        })),
                                                )
                                            },
                                        ),
                                )
                            })
                            .when(current.is_none(), |this| {
                                this.child(
                                    div()
                                        .text_center()
                                        .font_bold()
                                        .text_size(px(if compact_width { 52.0 } else { 76.0 }))
                                        .line_height(px(if compact_width { 54.0 } else { 78.0 }))
                                        .text_color(color_fg())
                                        .child(wave_heading),
                                )
                                .child(
                                    div()
                                        .max_w(px(540.))
                                        .text_center()
                                        .text_sm()
                                        .line_height(px(22.))
                                        .text_color(color_fg().opacity(0.74))
                                        .child(
                                            "Выбери настроение — бесконечное персональное радио подстроится под лайки, пропуски и завершённые прослушивания.",
                                        ),
                                )
                                .child(
                                    Button::new("start-wave")
                                        .primary()
                                        .large()
                                        .icon(IconName::Play)
                                        .label(if self.wave_loading {
                                            "Подбираю…"
                                        } else {
                                            "Запустить Волну"
                                        })
                                        .loading(self.wave_loading)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.load_wave(true, cx)
                                        })),
                                )
                            }),
                    ),
            )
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
                    .bg(color_panel().opacity(0.82))
                    .border_1()
                    .border_color(color_border())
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
                    .bg(color_panel2().opacity(0.42))
                    .border_1()
                    .border_color(color_yellow().opacity(0.82))
                    .text_sm()
                    .font_semibold()
                    .text_color(color_fg())
                    .child(self.tr("Все", "All")),
            )
    }

    fn render_detail(&mut self, cx: &mut Context<Self>) -> Div {
        if self.detail_loading {
            return div()
                .v_flex()
                .p_6()
                .child(skeleton_page("Загружаю содержимое…", true));
        }
        let Some(detail) = self.detail.clone() else {
            return div().v_flex().p_6().child("Нет данных");
        };
        let detail_content_width = self.content_width_estimate();
        let detail_cover_size = if detail_content_width < 420.0 {
            96.0
        } else if detail_content_width < 700.0 {
            144.0
        } else {
            224.0
        } - if self.viewport_height < 620.0 {
            20.0
        } else {
            0.0
        };
        let detail_title_size = if detail_content_width < 420.0 {
            28.0
        } else if detail_content_width < 700.0 {
            34.0
        } else {
            42.0
        };
        match detail {
            DetailData::Album { album, tracks } => {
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
                    .max_w(px(1760.))
                    .gap_6()
                    .p_6()
                    .child(
                        div()
                            .h_flex()
                            .gap_5()
                            .items_end()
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
                                    .gap_2()
                                    .child(div().text_xs().text_color(color_muted()).child(
                                        album_content_label(&album.content_type).to_uppercase(),
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(detail_title_size))
                                            .line_height(px(detail_title_size))
                                            .whitespace_normal()
                                            .line_clamp(2)
                                            .font_bold()
                                            .text_color(color_fg())
                                            .child(album.title.clone()),
                                    )
                                    .child(muted(format!(
                                        "{} · {} · {}",
                                        album.artists.join(", "),
                                        album.year,
                                        fmt_collection_item_count(
                                            &album.content_type,
                                            tracks.len()
                                        )
                                    )))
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
                                            .gap_2()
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
                                                    .ghost()
                                                    .icon(Icon::new(IconName::Heart).text_color(
                                                        if liked { color_accent_text() } else { color_muted() },
                                                    ))
                                                    .label(if liked {
                                                        "В избранном"
                                                    } else {
                                                        "В избранное"
                                                    })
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
                                            }),
                                    ),
                            ),
                    )
                    .child(self.render_detail_filter())
                    .child(if visible_tracks.is_empty() {
                        empty_state(
                            if tracks.is_empty() {
                                "Здесь пока нет треков"
                            } else {
                                "Ничего не найдено в этом списке"
                            },
                            "Измените или очистите фильтр над списком.",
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
                    .max_w(px(1760.))
                    .gap_6()
                    .p_6()
                    .child(
                        div()
                            .h_flex()
                            .gap_5()
                            .items_end()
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
                                    .gap_2()
                                    .child(
                                        div().text_xs().text_color(color_muted()).child("АРТИСТ"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(detail_title_size))
                                            .line_height(px(detail_title_size))
                                            .whitespace_normal()
                                            .line_clamp(2)
                                            .font_bold()
                                            .text_color(color_fg())
                                            .child(artist.name.clone()),
                                    )
                                    .child(muted(format_genres(&artist.genres)))
                                    .child(
                                        div()
                                            .h_flex()
                                            .flex_wrap()
                                            .gap_2()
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
                                                    .ghost()
                                                    .icon(Icon::new(IconName::Heart).text_color(
                                                        if liked {
                                                            color_accent_text()
                                                        } else {
                                                            color_muted()
                                                        },
                                                    ))
                                                    .label(if liked {
                                                        "В избранном"
                                                    } else {
                                                        "В избранное"
                                                    })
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
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_3()
                            .child(section_title("Популярные треки"))
                            .child(self.render_detail_filter())
                            .child(if visible_tracks.is_empty() {
                                empty_state(
                                    if tracks.is_empty() {
                                        "Здесь пока нет треков"
                                    } else {
                                        "Ничего не найдено в этом списке"
                                    },
                                    "Измените или очистите фильтр над списком.",
                                )
                            } else {
                                self.track_list(&visible_tracks, cx)
                            }),
                    )
                    .when(!albums.is_empty(), |this| {
                        this.child(
                            div()
                                .v_flex()
                                .gap_3()
                                .child(section_title(self.tr("Альбомы", "Albums")))
                                .child(div().h_flex().gap_4().flex_wrap().children(cards)),
                        )
                    })
                    .when(!similar_cards.is_empty(), |this| {
                        this.child(
                            div()
                                .v_flex()
                                .gap_3()
                                .child(section_title("Похожие артисты"))
                                .child(div().h_flex().gap_4().flex_wrap().children(similar_cards)),
                        )
                    })
            }
            DetailData::Playlist { playlist, tracks } => {
                let visible_tracks = self.filtered_detail_tracks(&tracks, cx);
                div()
                    .v_flex()
                    .w_full()
                    .max_w(px(1760.))
                    .gap_6()
                    .p_6()
                    .child(
                        div()
                            .h_flex()
                            .gap_5()
                            .items_end()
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
                                    .gap_2()
                                    .child(
                                        div().text_xs().text_color(color_muted()).child("ПЛЕЙЛИСТ"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(detail_title_size))
                                            .line_height(px(detail_title_size))
                                            .whitespace_normal()
                                            .line_clamp(2)
                                            .font_bold()
                                            .text_color(color_fg())
                                            .child(playlist.title.clone()),
                                    )
                                    .child(muted(format!(
                                        "{} · {}",
                                        playlist.owner,
                                        fmt_track_count(tracks.len())
                                    )))
                                    .when(!playlist.description.is_empty(), |this| {
                                        this.child(muted(playlist.description.clone()))
                                    })
                                    .child(
                                        div()
                                            .h_flex()
                                            .flex_wrap()
                                            .gap_2()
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
                                                        Input::new(&self.playlist_input)
                                                            .w(px(170.))
                                                            .rounded_xl(),
                                                    )
                                                    .child(
                                                        Button::new("rename-playlist")
                                                            .ghost()
                                                            .label("Переименовать")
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
                                                    .label("Экспорт метаданных")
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
                                                    .ghost()
                                                    .icon(IconName::BadgeCheck)
                                                    .label(if pinned {
                                                        "Закреплён"
                                                    } else {
                                                        "Закрепить"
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
                                                    .ghost()
                                                    .icon(Icon::new(IconName::Heart).text_color(
                                                        if liked {
                                                            color_accent_text()
                                                        } else {
                                                            color_muted()
                                                        },
                                                    ))
                                                    .label(if liked {
                                                        "В избранном"
                                                    } else {
                                                        "В избранное"
                                                    })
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
                                                            .label("Добавить играющий")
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
                                                            .label("Удалить")
                                                            .on_click(cx.listener({
                                                                let kind = playlist.kind;
                                                                move |this, _, _, cx| {
                                                                    this.delete_playlist(kind, cx)
                                                                }
                                                            })),
                                                    )
                                                },
                                            ),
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
                                                .label("Убрать выбранные")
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
                                                .label("Снять выбор")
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
                                "Здесь пока нет треков"
                            } else {
                                "Ничего не найдено в этом списке"
                            },
                            "Измените или очистите фильтр над списком.",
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
                .filter(|(_, line)| line.time <= self.position + 0.15)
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
                div()
                    .py_1()
                    .text_lg()
                    .line_height(px(28.))
                    .font_weight(if is_active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active {
                        color_accent_text()
                    } else if synced {
                        color_dim()
                    } else {
                        color_muted()
                    })
                    .child(line.text.clone())
                    .into_any_element()
            })
            .collect();

        let accent = self.cover_palette.unwrap_or(color_yellow());
        let scene_colors = wave_scene_colors(accent, [accent; 6], true);
        let compact_now_playing = self.viewport_width < 1280.0;
        let short_now_playing = self.viewport_height < 560.0;
        let cover_size = if short_now_playing {
            112.0
        } else if compact_now_playing {
            210.0
        } else {
            320.0
        };
        let root = if compact_now_playing {
            div().v_flex().w_full()
        } else {
            div().h_flex().size_full()
        };
        root.relative()
            .overflow_hidden()
            .when(short_now_playing, |this| this.gap_4().p_4())
            .when(!short_now_playing, |this| this.gap_8().p_8())
            .bg(color_black())
            .child(
                img(wave_scene_texture(&scene_colors, self.animation_style))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .opacity(0.24),
            )
            .child(div().absolute().inset_0().bg(linear_gradient(
                135.,
                linear_color_stop(accent.opacity(0.12), 0.),
                linear_color_stop(color_black().opacity(0.48), 0.72),
            )))
            .child(
                div()
                    .v_flex()
                    .when(!compact_now_playing, |this| this.flex_1())
                    .when(compact_now_playing, |this| this.w_full())
                    .min_w_0()
                    .items_center()
                    .when(short_now_playing, |this| this.gap_1())
                    .when(!short_now_playing, |this| this.gap_3().pt_6())
                    .child(cover(track.cover_url("400x400"), cover_size, false).shadow_lg())
                    .when(!short_now_playing, |this| {
                        this.child(visualizer(
                            "now-playing-visualizer",
                            self.paused,
                            self.effective_animation_quality(),
                        ))
                    })
                    .child(
                        div()
                            .when(short_now_playing, |this| this.text_xl())
                            .when(!short_now_playing, |this| this.text_3xl())
                            .font_bold()
                            .text_color(color_fg())
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .when(short_now_playing, |this| this.text_sm())
                            .when(!short_now_playing, |this| this.text_xl())
                            .text_color(color_muted())
                            .child(track.artist_line()),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_center()
                            .gap_3()
                            .child(
                                Button::new("now-playing-prev")
                                    .ghost()
                                    .icon(IconName::SkipBack)
                                    .accessibility_label("Предыдущий трек")
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.previous_track(cx)),
                                    ),
                            )
                            .child(
                                Button::new("now-playing-play")
                                    .primary()
                                    .large()
                                    .accessibility_label("Пауза или воспроизведение")
                                    .icon(if self.paused || self.player_empty {
                                        IconName::Play
                                    } else {
                                        IconName::Pause
                                    })
                                    .loading(self.audio_loading)
                                    .on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx))),
                            )
                            .child(
                                Button::new("now-playing-next")
                                    .ghost()
                                    .icon(IconName::SkipForward)
                                    .accessibility_label("Следующий трек")
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.next_track(true, cx)),
                                    ),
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
                                                .label("−15 сек")
                                                .on_click(
                                                    cx.listener(|this, _, _, _| {
                                                        this.seek_by(-15.0)
                                                    }),
                                                ),
                                        )
                                        .child(
                                            Button::new("bookmark-add")
                                                .primary()
                                                .label("+ закладка")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.add_bookmark_here(cx)
                                                })),
                                        )
                                        .child(
                                            Button::new("seek-forward-15-book")
                                                .ghost()
                                                .label("+15 сек")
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
                    })
                    .when(!short_now_playing, |this| {
                        this.child(
                            div()
                                .h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_full()
                                        .bg(color_yellow().opacity(0.13))
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(if light_theme() {
                                            color_fg().opacity(0.76)
                                        } else {
                                            color_accent_text()
                                        })
                                        .child(self.status.clone()),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_full()
                                        .bg(color_panel2())
                                        .text_xs()
                                        .text_color(color_muted())
                                        .child(format!(
                                            "{} / {}",
                                            fmt_secs(self.position),
                                            fmt_secs(self.duration)
                                        )),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .v_flex()
                    .when(!compact_now_playing, |this| this.w(px(430.)).h_full())
                    .when(compact_now_playing, |this| this.w_full().max_h(px(560.)))
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .flex_shrink_0()
                    .gap_4()
                    .p_6()
                    .rounded_3xl()
                    .bg(color_panel().opacity(0.76))
                    .border_1()
                    .border_color(color_border())
                    .shadow_lg()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(section_title(self.tr("Текст", "Lyrics")))
                            .child(
                                Button::new("now-playing-close")
                                    .ghost()
                                    .label(self.tr("Закрыть", "Close"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.page = this.return_page;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(self.similar_tracks_loading, |this| {
                        this.child(div().pt_3().child(muted("Ищу похожие треки…")))
                    })
                    .when(!self.similar_tracks.is_empty(), |this| {
                        this.child(
                            div()
                                .v_flex()
                                .pt_3()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(color_fg())
                                        .child("Похожие треки"),
                                )
                                .children(self.similar_tracks.iter().take(5).enumerate().map(
                                    |(index, similar)| {
                                        let track = similar.clone();
                                        div()
                                            .id(format!("similar-track-{}-{}", similar.id, index))
                                            .h_flex()
                                            .items_center()
                                            .gap_2()
                                            .min_w_0()
                                            .cursor_pointer()
                                            .rounded_lg()
                                            .px_2()
                                            .py_1()
                                            .hover(|this| this.bg(color_fg().opacity(0.06)))
                                            .child(cover(similar.cover_url("100x100"), 34.0, false))
                                            .child(
                                                div()
                                                    .v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .text_sm()
                                                            .text_color(color_fg())
                                                            .child(similar.title.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .text_xs()
                                                            .text_color(color_muted())
                                                            .child(similar.artist_line()),
                                                    ),
                                            )
                                            .child(
                                                Icon::new(IconName::Play)
                                                    .small()
                                                    .text_color(color_accent_text()),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.play_tracks(vec![track.clone()], 0, cx)
                                            }))
                                    },
                                )),
                        )
                    })
                    .when(self.lyrics_loading, |this| {
                        this.child(muted("Загружаю синхронный текст…"))
                    })
                    .when(!self.lyrics_loading && lyric_rows.is_empty(), |this| {
                        this.child(muted("Для этого трека текст не найден"))
                    })
                    .when(!lyric_rows.is_empty(), |this| {
                        this.child(div().v_flex().gap_1().children(lyric_rows))
                    }),
            )
    }

    fn render_queue(&mut self, cx: &mut Context<Self>) -> Div {
        let queue = self.queue.clone();
        let dense_height = self.viewport_height < 620.0;
        div()
            .v_flex()
            .w_full()
            .when(dense_height, |this| this.gap_3().p_4())
            .when(!dense_height, |this| this.gap_4().p_6())
            .child(section_title(self.tr("Очередь", "Queue")))
            .when(!queue.is_empty(), |this| {
                this.child(muted(format!(
                    "{} · Ctrl/Cmd-click — выбрать, Shift-click — диапазон, ⋮⋮ — перетащить",
                    fmt_track_count(queue.len())
                )))
            })
            .when(!queue.is_empty(), |this| {
                this.child(
                    div()
                        .h(px(32.))
                        .when(!self.queue_selected.is_empty(), |this| {
                            this.child(
                                div()
                                    .h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(muted(format!("Выбрано: {}", self.queue_selected.len())))
                                    .child(
                                        Button::new("queue-remove-selected")
                                            .danger()
                                            .ghost()
                                            .icon(IconName::Trash)
                                            .label("Убрать выбранные")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.remove_selected_queue_tracks(cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("queue-clear-selected")
                                            .ghost()
                                            .label("Снять выбор")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clear_queue_selection_deferred(cx)
                                            })),
                                    ),
                            )
                        }),
                )
            })
            .when(queue.is_empty(), |this| {
                this.child(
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
                )
            })
            .when(!queue.is_empty(), |this| {
                this.child(self.queue_track_list(&queue, self.queue_is_wave, cx))
            })
    }

    fn render_lyrics(&mut self, _cx: &mut Context<Self>) -> Div {
        let track = self.current_track.clone();
        div()
            .v_flex()
            .w_full()
            .gap_4()
            .p_6()
            .child(section_title(self.tr("Текст песни", "Lyrics")))
            .when_some(track, |this, track| {
                this.child(muted(format!("{} — {}", track.artist_line(), track.title)))
            })
            .when(self.lyrics_loading, |this| this.child("Загружаю текст…"))
            .when_some(
                self.lyrics.clone().filter(|lyrics| !lyrics.is_empty()),
                |this, lyrics| {
                    let synced = lyrics.first().is_some_and(|line| line.time < 999_999.0);
                    let active = if synced {
                        lyrics
                            .iter()
                            .enumerate()
                            .filter(|(_, line)| line.time <= self.position + 0.15)
                            .map(|(index, _)| index)
                            .next_back()
                    } else {
                        None
                    };
                    let karaoke = synced
                        .then(|| wave_lyric_window(&lyrics, self.position))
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
                                .border_color(color_yellow().opacity(0.18))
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
                                        .text_size(px(34.))
                                        .line_height(px(40.))
                                        .font_bold()
                                        .text_color(color_accent_text())
                                        .child(window.current),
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
                                div()
                                    .text_base()
                                    .line_height(px(24.))
                                    .text_color(if is_active {
                                        color_accent_text()
                                    } else if synced && line.time > self.position {
                                        color_dim()
                                    } else {
                                        color_fg()
                                    })
                                    .font_weight(if is_active {
                                        gpui_kit::FontWeight::SEMIBOLD
                                    } else {
                                        gpui_kit::FontWeight::NORMAL
                                    })
                                    .child(if line.text.is_empty() {
                                        " ".to_string()
                                    } else {
                                        line.text.clone()
                                    })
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
        let effective_animation = match self.effective_animation_quality() {
            AnimationQuality::Full => "полные",
            AnimationQuality::Balanced => "сбалансированные",
            AnimationQuality::Eco => "экономные",
            AnimationQuality::Auto => "авто",
        };
        let dense_height = self.viewport_height < 620.0;
        div()
            .v_flex()
            .w_full()
            .when(dense_height, |this| this.gap_3().p_4())
            .when(!dense_height, |this| this.gap_5().p_6())
            .child(section_title(self.tr("Настройки", "Settings")))
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child(self.tr("Язык интерфейса", "Interface language")))
                    .child(muted(self.tr("Основная навигация, команды и onboarding переведены; часть серверных сообщений остаётся на русском.", "Main navigation, commands and onboarding are translated; some server-facing messages remain in Russian.")))
                    .child(
                        div().h_flex().gap_2()
                            .child({
                                let button = Button::new("lang-ru").label("Русский").on_click(cx.listener(|this, _, _, cx| {
                                    this.english_ui = false;
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if !self.english_ui { button.primary() } else { button.ghost() }
                            })
                            .child({
                                let button = Button::new("lang-en").label("English").on_click(cx.listener(|this, _, _, cx| {
                                    this.english_ui = true;
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.english_ui { button.primary() } else { button.ghost() }
                            }),
                    )
            )
            .child(
                div()
                    .v_flex()
                    .gap_3()
                    .p_5()
                    .rounded_xl()
                    .bg(color_panel())
                    .child(div().font_semibold().child("Порядок боковой панели"))
                    .child(muted("Стрелки меняют порядок основных разделов; настройка сохраняется локально."))
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .children(normalized_sidebar_order(&self.sidebar_order).into_iter().enumerate().map(|(index, key)| {
                                let label: String = match key.as_str() {
                                    "search" => "Поиск".into(),
                                    "wave" => "Моя Волна".into(),
                                    "stations" => "Станции".into(),
                                    "home" => "Для вас".into(),
                                    "library" => "Моя коллекция".into(),
                                    "chart" => "Чарт".into(),
                                    "settings" => "Настройки".into(),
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
                                            .accessibility_label("Раздел выше")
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
                                            .accessibility_label("Раздел ниже")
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
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child(self.tr("Интерфейс", "Interface")))
                    .child(muted(self.tr("Компактные режимы убирают лишние обложки и вторую строку, чтобы в окне помещалось больше музыки.", "Compact modes remove extra covers and secondary lines so more music fits on screen.")))
                    .child(
                        div().h_flex().gap_2().flex_wrap()
                            .child({
                                let button = Button::new("light-theme-toggle").label(self.tr("Светлая тема", "Light theme")).on_click(cx.listener(|this, _, window, cx| {
                                    this.light_theme = !this.light_theme;
                                    LIGHT_THEME.store(this.light_theme, Ordering::Relaxed);
                                    Self::apply_component_theme(window, cx, this.light_theme);
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.light_theme { button.primary() } else { button.ghost() }
                            })
                            .child({
                                let button = Button::new("compact-sidebar-toggle").label(self.tr("Компактная панель", "Compact sidebar")).on_click(cx.listener(|this, _, _, cx| {
                                    this.compact_sidebar = !this.compact_sidebar;
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.compact_sidebar { button.primary() } else { button.ghost() }
                            })
                            .child({
                                let button = Button::new("compact-tracklist-toggle").label(self.tr("Компактные треки", "Compact tracks")).on_click(cx.listener(|this, _, _, cx| {
                                    this.compact_tracklist = !this.compact_tracklist;
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.compact_tracklist { button.primary() } else { button.ghost() }
                            })
                            .child({
                                let button = Button::new("shortcut-hints-toggle").label(self.tr("Подсказки клавиш", "Shortcut hints")).on_click(cx.listener(|this, _, _, cx| {
                                    this.shortcut_hints = !this.shortcut_hints;
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.shortcut_hints { button.primary() } else { button.ghost() }
                            })
                            .child({
                                let button = Button::new("player-waveform-toggle").label(self.tr("Волна в плеере", "Player waveform")).on_click(cx.listener(|this, _, _, cx| {
                                    this.player_bar_visual = match this.player_bar_visual {
                                        PlayerBarVisual::Waveform => PlayerBarVisual::Off,
                                        PlayerBarVisual::Off => PlayerBarVisual::Waveform,
                                    };
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.player_bar_visual == PlayerBarVisual::Waveform { button.primary() } else { button.ghost() }
                            }),
                    )
            )
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child(self.tr("Качество потока", "Stream quality")))
                    .child(muted("HQ MP3 стартует быстрее; Lossless использует FLAC/FLAC-MP4, когда Яндекс его отдаёт."))
                    .child(
                        div().h_flex().gap_2()
                            .child({
                                let button = Button::new("quality-hq").label(self.tr("HQ / быстро", "HQ / fast")).on_click(cx.listener(|this, _, _, cx| { this.lossless = false; this.persist_settings(); cx.notify(); }));
                                if !self.lossless { button.primary() } else { button.ghost() }
                            })
                            .child({
                                let button = Button::new("quality-lossless").label("Lossless").on_click(cx.listener(|this, _, _, cx| { this.lossless = true; this.persist_settings(); cx.notify(); }));
                                if self.lossless { button.primary() } else { button.ghost() }
                            })
                    )
            )
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child(self.tr("Анимации", "Animations")))
                    .child(muted(format!("Авто выбирает живую сцену на GPU и экономичный статичный фон при программном рендеринге. Сейчас: {effective_animation}.")))
                    .child(
                        div().h_flex().gap_2().children(
                            [
                                (AnimationQuality::Auto, "anim-auto", self.tr("Авто", "Auto")),
                                (AnimationQuality::Full, "anim-full", self.tr("Полные", "Full")),
                                (AnimationQuality::Balanced, "anim-balanced", self.tr("Баланс", "Balanced")),
                                (AnimationQuality::Eco, "anim-eco", self.tr("Эконом", "Eco")),
                            ]
                            .into_iter()
                            .map(|(quality, id, label)| {
                                let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_animation_quality(quality, cx);
                                }));
                                if self.animation_quality == quality { button.primary() } else { button.ghost() }
                            }),
                        )
                    )
                    .child(muted("Характер Волны: Nebula — туманность, Aurora — широкие цветные потоки, Comet — компактные облака и больше частиц."))
                    .child(
                        div().h_flex().gap_2().children(
                            [
                                (AnimationStyle::Nebula, "style-nebula", "Nebula"),
                                (AnimationStyle::Aurora, "style-aurora", "Aurora"),
                                (AnimationStyle::Comet, "style-comet", "Comet"),
                            ]
                            .into_iter()
                            .map(|(style, id, label)| {
                                let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                    this.animation_style = style;
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.animation_style == style { button.primary() } else { button.ghost() }
                            }),
                        )
                    )
            )
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child(self.tr("Воспроизведение", "Playback")))
                    .child(muted(format!("Скорость: {:.2}x · {}", self.playback_speed, self.sleep_timer_label())))
                    .child(
                        div().h_flex().gap_2().flex_wrap().children(
                            [(0.75, "speed-075", "0.75x"), (1.0, "speed-100", "1x"), (1.25, "speed-125", "1.25x"), (1.5, "speed-150", "1.5x"), (2.0, "speed-200", "2x")]
                                .into_iter()
                                .map(|(speed, id, label)| {
                                    let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| this.set_playback_speed(speed, cx)));
                                    if (self.playback_speed - speed).abs() < 0.01 { button.primary() } else { button.ghost() }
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
                                    [
                                        (EqPreset::Flat, "eq-flat", self.tr("Ровный", "Flat")),
                                        (EqPreset::Bass, "eq-bass", self.tr("Бас", "Bass")),
                                        (EqPreset::Vocal, "eq-vocal", self.tr("Вокал", "Vocal")),
                                        (EqPreset::Treble, "eq-treble", self.tr("Верх", "Treble")),
                                    ]
                                    .into_iter()
                                    .map(|(preset, id, label)| {
                                        let button = Button::new(id).label(label).on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_eq_preset(preset, cx)
                                        }));
                                        if self.eq_preset == preset { button.primary() } else { button.ghost() }
                                    }),
                                )
                            )
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .items_center()
                            .child({
                                let button = Button::new("crossfade-toggle")
                                    .label(self.tr("Плавный переход", "Crossfade"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let enabled = !this.crossfade_enabled;
                                        this.set_crossfade_enabled(enabled, cx)
                                    }));
                                if self.crossfade_enabled { button.primary() } else { button.ghost() }
                            })
                            .child(muted(self.tr("короткое overlap-смешивание при смене треков", "short overlap when tracks change"))),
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
                                    if (self.crossfade_seconds - seconds).abs() < 0.05 && self.crossfade_enabled { button.primary() } else { button.ghost() }
                                }),
                            )
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .flex_wrap()
                            .items_center()
                            .child(div().text_sm().text_color(color_dim()).child(self.tr("Prefetch следующего трека", "Next-track prefetch")))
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
                                    if self.prefetch_mode == mode { button.primary() } else { button.ghost() }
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
                                    if (self.background_intensity - intensity).abs() < 0.04 { button.primary() } else { button.ghost() }
                                }),
                            )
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
                                        if self.output_device.is_none() { button.primary() } else { button.ghost() }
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
                                        if selected { button.primary() } else { button.ghost() }
                                    })),
                            )
                            .child(muted("При выборе текущий трек перезапускается с той же позиции, поэтому устройство переключается сразу с короткой паузой.")),
                    )
                    .child(
                        div().h_flex().gap_2().flex_wrap()
                            .child(Button::new("sleep-off").label(self.tr("Без таймера", "No timer")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(None, cx))))
                            .child(Button::new("sleep-15").label(self.tr("15 мин", "15 min")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(Some(15), cx))))
                            .child(Button::new("sleep-30").label(self.tr("30 мин", "30 min")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(Some(30), cx))))
                            .child(Button::new("sleep-60").label(self.tr("60 мин", "60 min")).on_click(cx.listener(|this, _, _, cx| this.set_sleep_timer(Some(60), cx))))
                            .child(Button::new("sleep-track").label(self.tr("После трека", "After track")).on_click(cx.listener(|this, _, _, cx| {
                                this.sleep_timer = Some(SleepTimer::EndOfTrack);
                                cx.notify();
                            })))
                    )
            )
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child(self.tr("Хранение и приватность", "Storage and privacy")))
                    .child(muted(format!(
                        "Обложки {:.1} МиБ · Волна {:.1} МиБ · аудио не сохраняется на диск",
                        directory_size_mb(&cache_dir().join("covers")),
                        directory_size_mb(&cache_dir().join("wave"))
                    )))
                    .child(
                        div().h_flex().gap_2().flex_wrap()
                            .child(Button::new("open-cache-folder").ghost().label("Открыть папку кеша").on_click(cx.listener(|_, _, _, _| {
                                let _ = open::that(cache_dir());
                            })))
                            .child(Button::new("clear-visual-cache").ghost().label("Очистить обложки").on_click(cx.listener(|this, _, _, cx| this.clear_visual_cache(cx))))
                            .child(Button::new("clear-local-activity").danger().label("Очистить историю").on_click(cx.listener(|this, _, _, cx| this.clear_local_activity(cx)))),
                    )
                    .child(muted(self.tr("Очистка не трогает токен, настройки, закладки и прогресс глав; аудиофайлы не удаляются, потому что клиент их не сохраняет.", "Clearing does not touch the token, settings, bookmarks or chapter progress; no audio files are removed because the client never saves them.")))
            )
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child("Обновления"))
                    .child(muted(self.update_status_text()))
                    .child(
                        div().h_flex().gap_2()
                            .child(Button::new("check-updates").ghost().label("Проверить").on_click(cx.listener(|this, _, _, cx| this.start_update_check(cx))))
                            .child({
                                let button = Button::new("auto-update-toggle").label("Автообновление").on_click(cx.listener(|this, _, _, cx| {
                                    this.auto_update = !this.auto_update;
                                    this.persist_settings();
                                    if this.auto_update {
                                        this.start_update_check(cx);
                                    } else {
                                        cx.notify();
                                    }
                                }));
                                if self.auto_update { button.primary() } else { button.ghost() }
                            })
                            .when(matches!(&self.update_status, UpdateEvent::Installed { .. }), |this| {
                                this.child(Button::new("restart-after-update").primary().label("Перезапустить").on_click(cx.listener(|this, _, _, cx| this.restart_after_update(cx))))
                            })
                    )
                    .child(muted("При включённом автообновлении приложение само проверяет GitHub Releases, скачивает сборку для текущей платформы, проверяет SHA-256 и устанавливает обновление."))
            )
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child("Что нового и диагностика"))
                    .child(muted(format!("Установленная линия релизов: {} · кеш хранится в {}", latest_changelog().0, cache_dir().display())))
                    .child(
                        div().h_flex().gap_2().flex_wrap()
                            .child(Button::new("open-changelog").ghost().label("Что нового").on_click(cx.listener(|this, _, _, cx| {
                                this.changelog_visible = true;
                                cx.notify();
                            })))
                            .child(Button::new("copy-diagnostics").ghost().label("Скопировать диагностику").on_click(cx.listener(|this, _, _, cx| this.copy_diagnostics_report(cx))))
                            .child(Button::new("issue-draft").ghost().label("Сообщить о проблеме").on_click(cx.listener(|this, _, _, cx| this.open_issue_draft(cx))))
                            .child({
                                let button = Button::new("toggle-debug-overlay").label(if self.debug_overlay { "Отладочная панель: вкл" } else { "Отладочная панель" }).on_click(cx.listener(|this, _, _, cx| {
                                    this.debug_overlay = !this.debug_overlay;
                                    this.debug_frame_count = 0;
                                    this.debug_measured_at = Instant::now();
                                    this.persist_settings();
                                    cx.notify();
                                }));
                                if self.debug_overlay { button.primary() } else { button.ghost() }
                            })
                    )
                    .child(muted("Отчёт содержит только версию, ОС, аудио-backend, размер кеша и состояние обновлений — токен и личные данные в него не попадают."))
            )
            .child(
                div().v_flex().gap_3().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child("Авторизация"))
                    .child(muted("Токен хранится локально в ~/.config/yandexfast/token с правами 600."))
                    .child(
                        div().h_flex().gap_2()
                            .child(Button::new("logout").danger().label("Выйти").on_click(cx.listener(|this, _, _, cx| this.logout(cx))))
                            .child(Button::new("device-login-settings").label("Войти через устройство").on_click(cx.listener(|this, _, _, cx| this.start_device_login(cx))))
                    )
            )
            .child({
                let nav_modifier = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
                div().v_flex().gap_2().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child("Горячие клавиши"))
                    .child(muted("Ctrl+Space — пауза/плей · Ctrl+←/→ — трек · Ctrl+Shift+←/→ — ±15 секунд"))
                    .child(muted("Ctrl+↑/↓ — громкость · Ctrl+M — без звука · Ctrl+Shift+S/R — перемешать/повтор"))
                    .child(muted(format!("{nav_modifier}+1…6 — разделы · {nav_modifier}+F — поиск · {nav_modifier}+K — команды · {nav_modifier}+L — лайк · {nav_modifier}+T — радио")))
                    .child(muted("Ctrl+Q — очередь · Ctrl+B — закладка · Ctrl+Tab — фильтр поиска · Ctrl+[ / ] — скорость"))
            })
            .child(
                div().v_flex().gap_2().p_5().rounded_xl().bg(color_panel())
                    .child(div().font_semibold().child("О приложении"))
                    .child(muted(format!("YandexFast {} · Неофициальный клиент · Rust + GPUI Kit · без Chromium", env!("CARGO_PKG_VERSION"))))
                    .child(muted("Публичная open-source сборка для энтузиастов. Не является продуктом Яндекса, не аффилирована с ним и не одобрена им."))
                    .child(muted("Сервис, товарные знаки и контент принадлежат их правообладателям. Приложение распространяется as-is по MIT."))
                    .child(muted("Вопросы и ошибки: владелец проекта через GitHub Issues."))
                    .child(
                        Button::new("open-github-issues")
                            .ghost()
                            .label("Открыть GitHub Issues")
                            .on_click(cx.listener(|_, _, _, _| {
                                let _ = open::that("https://github.com/yakushevhk/YandexMusic/issues");
                            })),
                    )
                    .child(muted(self.status.clone()))
            )
    }

    fn render_auth(&mut self, cx: &mut Context<Self>) -> Div {
        div().v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(app_background())
            .child(
                div().v_flex()
                    .w(px(460.))
                    .gap_5()
                    .p_6()
                    .rounded_xl()
                    .bg(color_panel())
                    .border_1()
                    .border_color(color_border())
                    .child(
                        div().h_flex().items_center().gap_3()
                            .child(div().size_10().rounded_full().bg(color_yellow()).flex().items_center().justify_center().child(div().font_bold().text_xl().text_color(ON_YELLOW).child("Я")))
                            .child(div().v_flex().child(div().text_xl().font_bold().child("YandexFast")).child(div().text_xs().text_color(color_muted()).child("Яндекс Музыка без Chromium")))
                    )
                    .child(muted("Войдите через официальный OAuth Device Flow или вставьте готовый OAuth token."))
                    .child(muted("Независимая open-source сборка для энтузиастов; не аффилирована с Яндексом."))
                    .child(Input::new(&self.token_input).content_type(InputContentType::Password).mask_toggle().cleanable(true))
                    .child(
                        div().h_flex().gap_2()
                            .child(Button::new("connect").primary().label("Подключить").loading(self.connecting).on_click(cx.listener(|this, _, _, cx| this.connect_input(cx))))
                            .child(Button::new("device-login").label("Войти через ya.ru/device").on_click(cx.listener(|this, _, _, cx| this.start_device_login(cx))))
                    )
                    .when_some(self.device_code.clone(), |this, code| {
                        this.child(
                            div().v_flex().gap_2().p_4().rounded_xl().bg(color_panel2())
                                .child(div().text_xs().text_color(color_muted()).child("Код подтверждения"))
                                .child(div().text_2xl().font_bold().text_color(color_accent_text()).child(code.user_code))
                                .child(div().text_sm().text_color(color_muted()).child(code.verification_url))
                                .child(div().text_xs().text_color(color_muted()).child(format!("Код действует около {} мин. Если не успели — запросите новый.", code.expires_in.div_ceil(60))))
                        )
                    })
                    .when_some(self.error.clone(), |this, error| {
                        this.child(div().text_sm().text_color(gpui_kit::red()).child(error))
                    })
            )
    }

    fn render_player(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let viewport_width: f32 = window.viewport_size().width.into();
        let viewport_height: f32 = window.viewport_size().height.into();
        let compact_player = viewport_width < 1450.0;
        let tiny_player = viewport_width < 1080.0;
        let micro_player = viewport_width < 900.0;
        let compact_seek_controls = viewport_width < 1040.0;
        let nano_player = viewport_width < 640.0;
        let left_width = if nano_player {
            44.0
        } else if micro_player {
            140.0
        } else if tiny_player {
            150.0
        } else if compact_player {
            190.0
        } else {
            (viewport_width * 0.17).clamp(310.0, 400.0)
        };
        let right_width = if micro_player {
            104.0
        } else if tiny_player {
            112.0
        } else if compact_player {
            172.0
        } else {
            320.0
        };
        let cover_size = if micro_player {
            32.0
        } else if tiny_player {
            40.0
        } else if compact_player {
            44.0
        } else {
            58.0
        };
        let player_gap = if tiny_player { 8.0 } else { 16.0 };
        let track = self.current_track.clone();
        let player_quality_label = (!self.stream_quality_label.is_empty()).then(|| {
            let label = self.stream_quality_label.to_lowercase();
            if label.contains("lossless") || label.contains("flac") {
                "Lossless"
            } else {
                "HQ"
            }
        });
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
        let mini_lyric = self
            .lyrics
            .as_ref()
            .and_then(|lines| wave_lyric_window(lines, self.position))
            .map(|window| window.current);
        if !self.seek_dragging && (current_slider_value - seek_value).abs() > 1.0 {
            self.seek_slider
                .update(cx, |state, cx| state.set_value(seek_value, window, cx));
        }
        div()
            .h_flex()
            .h(px(84.))
            .w_full()
            .flex_shrink_0()
            .items_center()
            .gap(px(player_gap))
            .px(if tiny_player { px(12.) } else { px(20.) })
            .rounded_2xl()
            .bg(color_panel2().opacity(0.97))
            .border_1()
            .border_color(color_border())
            .shadow_lg()
            .child(
                div()
                    .id("player-current-track")
                    .h_flex()
                    .w(px(left_width))
                    .gap_3()
                    .items_center()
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
                        this.child(cover(track.cover_url("120x120"), cover_size, false))
                            .child(
                                div()
                                    .v_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .font_medium()
                                            .text_color(color_fg())
                                            .child(track.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .h_flex()
                                            .min_w_0()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(color_muted())
                                                    .child(track.artist_line()),
                                            )
                                            .when_some(
                                                track_content_label(&track.content_type)
                                                    .filter(|_| !compact_player),
                                                |this, label| {
                                                    this.child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .text_xs()
                                                            .px_1()
                                                            .rounded(px(3.))
                                                            .bg(color_yellow().opacity(0.16))
                                                            .text_color(color_accent_text())
                                                            .child(label),
                                                    )
                                                },
                                            )
                                            .when_some(
                                                player_quality_label.filter(|_| !compact_player),
                                                |this, label| {
                                                    this.child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .text_xs()
                                                            .px_1()
                                                            .rounded(px(3.))
                                                            .bg(color_fg().opacity(0.08))
                                                            .text_color(color_muted())
                                                            .child(label),
                                                    )
                                                },
                                            ),
                                    )
                                    .when_some(
                                        mini_lyric.filter(|_| !compact_player),
                                        |this, lyric| {
                                            this.child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .font_medium()
                                                    .text_color(color_accent_text().opacity(0.9))
                                                    .child(lyric),
                                            )
                                        },
                                    ),
                            )
                    })
                    .when(track.is_none(), |this| {
                        this.child(
                            div()
                                .h_flex()
                                .w_full()
                                .min_w_0()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .size(px(cover_size))
                                        .rounded_xl()
                                        .bg(color_fg().opacity(0.045))
                                        .border_1()
                                        .border_color(color_fg().opacity(0.06))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            Icon::new(IconName::Music)
                                                .small()
                                                .text_color(color_muted()),
                                        ),
                                )
                                .child(
                                    div()
                                        .v_flex()
                                        .min_w_0()
                                        .flex_1()
                                        .gap_1()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_sm()
                                                .font_medium()
                                                .text_color(color_fg().opacity(0.68))
                                                .child(
                                                    self.tr("Ничего не играет", "Nothing playing"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .text_color(color_muted())
                                                .child(self.tr(
                                                    "Выбери трек, станцию или Волну",
                                                    "Pick a track, station, or Wave",
                                                )),
                                        ),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .gap_1()
                    .items_center()
                    .opacity(if self.current_track.is_none() {
                        0.46
                    } else {
                        1.0
                    })
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .when(!tiny_player, |this| {
                                this.child(visualizer(
                                    "player-visualizer",
                                    self.paused || self.current_track.is_none(),
                                    self.effective_animation_quality(),
                                ))
                            })
                            .when(!micro_player, |this| {
                                this.child(
                                    div()
                                        .relative()
                                        .child(
                                            Button::new("shuffle")
                                                .ghost()
                                                .xsmall()
                                                .icon(IconName::Shuffle)
                                                .accessibility_label("Перемешать")
                                                .selected(self.shuffle)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.shuffle = !this.shuffle;
                                                    cx.notify();
                                                })),
                                        )
                                        .when(self.playback_hints_visible(), |this| {
                                            this.child(overlay_shortcut_badge("⇧S"))
                                        }),
                                )
                            })
                            .child(
                                div()
                                    .relative()
                                    .child(
                                        Button::new("prev")
                                            .ghost()
                                            .icon(IconName::SkipBack)
                                            .accessibility_label("Предыдущий трек")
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
                                        Button::new("play")
                                            .primary()
                                            .large()
                                            .accessibility_label("Пауза или воспроизведение")
                                            .icon(
                                                if self.paused
                                                    || self.player_empty
                                                    || self.current_track.is_none()
                                                {
                                                    IconName::Play
                                                } else {
                                                    IconName::Pause
                                                },
                                            )
                                            .loading(self.audio_loading)
                                            .disabled(self.current_track.is_none())
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.toggle_play(cx)),
                                            ),
                                    )
                                    .when(self.playback_hints_visible(), |this| {
                                        this.child(overlay_shortcut_badge("Space"))
                                    }),
                            )
                            .child(
                                div()
                                    .relative()
                                    .child(
                                        Button::new("next")
                                            .ghost()
                                            .icon(IconName::SkipForward)
                                            .accessibility_label("Следующий трек")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.next_track(true, cx)
                                            })),
                                    )
                                    .when(self.playback_hints_visible(), |this| {
                                        this.child(overlay_shortcut_badge("→"))
                                    }),
                            )
                            .when(!micro_player, |this| {
                                this.child(
                                    div()
                                        .relative()
                                        .child(
                                            Button::new("repeat")
                                                .ghost()
                                                .xsmall()
                                                .icon(IconName::Repeat)
                                                .accessibility_label("Повтор")
                                                .selected(self.repeat != RepeatMode::Off)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.repeat = match this.repeat {
                                                        RepeatMode::Off => RepeatMode::All,
                                                        RepeatMode::All => RepeatMode::One,
                                                        RepeatMode::One => RepeatMode::Off,
                                                    };
                                                    cx.notify();
                                                })),
                                        )
                                        .when(self.playback_hints_visible(), |this| {
                                            this.child(overlay_shortcut_badge("⇧R"))
                                        })
                                        .when(self.repeat == RepeatMode::One, |this| {
                                            this.child(
                                                div()
                                                    .absolute()
                                                    .right(px(-2.))
                                                    .bottom(px(-2.))
                                                    .w(px(12.))
                                                    .h(px(12.))
                                                    .rounded_full()
                                                    .bg(color_yellow())
                                                    .text_color(ON_YELLOW)
                                                    .text_size(px(8.))
                                                    .line_height(px(12.))
                                                    .text_center()
                                                    .child("1"),
                                            )
                                        }),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .max_w(px(680.))
                            .h(px(3.))
                            .rounded_full()
                            .bg(if buffer_visible {
                                color_fg().opacity(0.065)
                            } else {
                                color_fg().opacity(0.0)
                            })
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(buffer_progress))
                                    .rounded_full()
                                    .bg(if buffer_visible {
                                        color_fg().opacity(0.3)
                                    } else {
                                        color_fg().opacity(0.0)
                                    }),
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
                        |this, waveform| this.child(waveform),
                    )
                    .child(
                        div()
                            .h_flex()
                            .w_full()
                            .max_w(px(680.))
                            .items_center()
                            .gap_2()
                            .when(!micro_player, |this| {
                                this.child(
                                    div()
                                        .w_10()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(color_muted())
                                        .child(fmt_secs(self.position)),
                                )
                            })
                            .when(!compact_seek_controls, |this| {
                                this.child(
                                    div()
                                        .relative()
                                        .child(
                                            Button::new("back10")
                                                .ghost()
                                                .small()
                                                .icon(IconName::Rewind)
                                                .accessibility_label("Назад на 15 секунд")
                                                .disabled(self.current_track.is_none())
                                                .on_click(
                                                    cx.listener(|this, _, _, _| {
                                                        this.seek_by(-15.0)
                                                    }),
                                                ),
                                        )
                                        .when(self.playback_hints_visible(), |this| {
                                            this.child(overlay_shortcut_badge("⇧←"))
                                        }),
                                )
                            })
                            .child(div().flex_1().child(Slider::new(&self.seek_slider)))
                            .when(!compact_seek_controls, |this| {
                                this.child(
                                    div()
                                        .relative()
                                        .child(
                                            Button::new("fwd10")
                                                .ghost()
                                                .small()
                                                .icon(IconName::FastForward)
                                                .accessibility_label("Вперёд на 15 секунд")
                                                .disabled(self.current_track.is_none())
                                                .on_click(
                                                    cx.listener(|this, _, _, _| this.seek_by(15.0)),
                                                ),
                                        )
                                        .when(self.playback_hints_visible(), |this| {
                                            this.child(overlay_shortcut_badge("⇧→"))
                                        }),
                                )
                            })
                            .when(!micro_player, |this| {
                                this.child(
                                    div()
                                        .w_10()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(color_muted())
                                        .child(fmt_secs(self.duration)),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .w(px(right_width))
                    .justify_end()
                    .items_center()
                    .gap_2()
                    .when(!tiny_player, |this| {
                        this.child(
                            div()
                                .relative()
                                .child(
                                    Button::new("mini-player-open")
                                        .ghost()
                                        .icon(IconName::Minimize)
                                        .accessibility_label(self.tr("Мини-плеер", "Mini player"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_mini_player(window, cx)
                                        })),
                                )
                                .when(self.playback_hints_visible(), |this| {
                                    this.child(overlay_shortcut_badge("⇧M"))
                                }),
                        )
                        .child(
                            Button::new("now-playing-open")
                                .ghost()
                                .icon(IconName::Maximize)
                                .accessibility_label("Развернуть сейчас играет")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.page == Page::NowPlaying {
                                        this.close_overlay(cx);
                                    } else {
                                        this.open_now_playing(cx);
                                    }
                                })),
                        )
                    })
                    .when(compact_player, |this| {
                        this.child(
                            Button::new("player-overflow")
                                .ghost()
                                .icon(IconName::EllipsisVertical)
                                .accessibility_label("Дополнительные кнопки плеера")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_context_menu(
                                        ContextMenuTarget::PlayerOverflow { micro: tiny_player },
                                        point(
                                            px(viewport_width - 150.0),
                                            px(viewport_height - 112.0),
                                        ),
                                        cx,
                                    );
                                })),
                        )
                    })
                    .child(
                        div()
                            .relative()
                            .child(
                                Button::new("queue-open")
                                    .ghost()
                                    .icon(IconName::ListMusic)
                                    .accessibility_label(self.tr("Очередь", "Queue"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.show_queue_focus_current_window(window, cx)
                                    })),
                            )
                            .when(self.playback_hints_visible(), |this| {
                                this.child(overlay_shortcut_badge("Q"))
                            }),
                    )
                    .when(!compact_player, |this| {
                        this.child(
                            div()
                                .relative()
                                .child(
                                    Button::new("track-radio-current")
                                        .ghost()
                                        .icon(IconName::Radio)
                                        .accessibility_label("Радио по текущему треку")
                                        .disabled(self.current_track.is_none())
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.load_track_radio(cx)),
                                        ),
                                )
                                .when(self.playback_hints_visible(), |this| {
                                    this.child(overlay_shortcut_badge("T"))
                                }),
                        )
                        .child(
                            Button::new("lyrics-open")
                                .ghost()
                                .icon(IconName::MicVocal)
                                .accessibility_label(self.tr("Текст песни", "Lyrics"))
                                .on_click(cx.listener(|this, _, _, cx| this.open_lyrics(cx))),
                        )
                        .child(
                            Button::new("dislike-current")
                                .ghost()
                                .disabled(self.current_track.is_none())
                                .icon(Icon::new(IconName::ThumbsDown).text_color(if disliked {
                                    color_accent_text()
                                } else {
                                    color_muted()
                                }))
                                .accessibility_label(if disliked {
                                    "Убрать дизлайк"
                                } else {
                                    "Не нравится"
                                })
                                .on_click(cx.listener(|this, _, _, cx| this.dislike_current(cx))),
                        )
                    })
                    .child(
                        div()
                            .relative()
                            .child(
                                Button::new("like-current")
                                    .ghost()
                                    .accessibility_label("Лайк текущего трека")
                                    .icon(Icon::new(IconName::Heart).text_color(if liked {
                                        color_accent_text()
                                    } else {
                                        color_muted()
                                    }))
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.toggle_like_current(cx)),
                                    ),
                            )
                            .when(self.playback_hints_visible(), |this| {
                                this.child(overlay_shortcut_badge("L"))
                            }),
                    )
                    .when(!compact_player, |this| {
                        this.child(
                            Icon::new(IconName::Volume2)
                                .small()
                                .text_color(color_muted()),
                        )
                        .child(div().w(px(96.)).child(Slider::new(&self.volume_slider)))
                    }),
            )
    }

    fn content_scroll_id(&self) -> String {
        match self.page {
            Page::Home => "home".into(),
            Page::Search => format!("search-{}", self.query),
            Page::Library => match self.library_tab {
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

    fn render_content(&mut self, cx: &mut Context<Self>, viewport: Size<Pixels>) -> Div {
        self.viewport_width = viewport.width.into();
        self.viewport_height = viewport.height.into();
        match self.page {
            Page::Home => self.render_home(cx),
            Page::Search => self.render_search(cx),
            Page::Library => self.render_library(cx),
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

impl Render for YandexFast {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.debug_frame_count = self.debug_frame_count.saturating_add(1);
        let title_bar = TitleBar::new()
            .bg(color_black())
            .border_color(color_black())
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
        let root_viewport = window.viewport_size();
        let root_viewport_width: f32 = root_viewport.width.into();
        let root_viewport_height: f32 = root_viewport.height.into();
        self.viewport_width = root_viewport_width;
        let banner_width = (root_viewport_width - 330.0).clamp(300.0, 520.0);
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
        let wave_beat_ms = self
            .audio_envelope
            .as_ref()
            .and_then(|envelope| envelope.beat_ms);
        let wave_animation_quality = self.effective_animation_quality();
        let wave_background_active = wave_immersive && !self.paused;
        let has_error = error_banner.is_some();
        let error_estimated_lines = error_banner.as_ref().map_or(1, |error| {
            ((error.chars().count() as f32 * 7.0) / (banner_width - 58.0).max(160.0))
                .ceil()
                .max(1.0) as usize
        });
        let notice_top = if has_error {
            72.0 + 16.0 + error_estimated_lines as f32 * 20.0 + 8.0
        } else {
            72.0
        };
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
                directory_size_mb(&cache_dir().join("covers")),
                directory_size_mb(&cache_dir().join("wave")),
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
                            wave_beat_ms,
                            self.wave_audio_bands(),
                            self.background_intensity,
                            self.wave_seed.as_deref(),
                        ))
                    })
                    .when(!(wave_immersive && self.wave_focus_mode), |this| {
                        this.child(self.render_sidebar(cx))
                    })
                    .child(
                        div()
                            .v_flex()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .when(
                                matches!(
                                    self.page,
                                    Page::Search
                                        | Page::AlbumDetail
                                        | Page::ArtistDetail
                                        | Page::PlaylistDetail
                                ) || !self.nav_history.is_empty()
                                    || !self.nav_forward.is_empty(),
                                |this| this.child(self.render_topbar(cx)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .when(!wave_immersive, |this| this.p_3())
                                    .child(
                                        div()
                                            .size_full()
                                            .when(!wave_immersive, |this| {
                                                this.rounded_3xl()
                                                    .bg(color_panel2())
                                                    .overflow_hidden()
                                            })
                                            .child({
                                                let virtual_library_tracks = self.page
                                                    == Page::Library
                                                    && self.library_tab == LibraryTab::Tracks;
                                                div()
                                                    .id(self.content_scroll_id())
                                                    .size_full()
                                                    .when(!virtual_library_tracks, |this| {
                                                        this.overflow_y_scroll()
                                                    })
                                                    .child(
                                                        self.render_content(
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
                            .when(!wave_immersive, |this| {
                                this.child(
                                    div()
                                        .w_full()
                                        .flex_shrink_0()
                                        .px_4()
                                        .pb_3()
                                        .child(self.render_player(window, cx)),
                                )
                            })
                            .when_some(error_banner, |this, error| {
                                this.child(
                                    div()
                                        .absolute()
                                        .top(px(72.))
                                        .left(relative(0.5))
                                        .ml(-px(banner_width / 2.0))
                                        .w(px(banner_width))
                                        .h_flex()
                                        .px_4()
                                        .py_2()
                                        .rounded_xl()
                                        .bg(color_black().opacity(0.94))
                                        .border_1()
                                        .border_color(gpui_kit::red().opacity(0.35))
                                        .shadow_lg()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Icon::new(IconName::CircleAlert)
                                                .small()
                                                .text_color(gpui_kit::red()),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .whitespace_normal()
                                                .text_sm()
                                                .text_color(gpui_kit::red())
                                                .child(error),
                                        ),
                                )
                            })
                            .when_some(notice_banner, |this, notice| {
                                this.child(
                                    div()
                                        .absolute()
                                        .top(px(notice_top))
                                        .left(relative(0.5))
                                        .ml(-px(banner_width / 2.0))
                                        .w(px(banner_width))
                                        .h_flex()
                                        .px_4()
                                        .py_2()
                                        .rounded_xl()
                                        .bg(color_black().opacity(0.94))
                                        .border_1()
                                        .border_color(color_yellow().opacity(0.32))
                                        .shadow_lg()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Icon::new(IconName::CircleCheck)
                                                .small()
                                                .text_color(color_accent_text()),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .whitespace_normal()
                                                .text_sm()
                                                .text_color(color_accent_text())
                                                .child(notice),
                                        ),
                                )
                            }),
                    ),
            )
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
                        .border_color(color_yellow().opacity(0.28))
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
        820.0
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
            KeyBinding::new("ctrl-shift-m", MiniPlayerAction, Some("YandexFast")),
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
            KeyBinding::new("up", ListUpAction, Some("YandexFast")),
            KeyBinding::new("down", ListDownAction, Some("YandexFast")),
            KeyBinding::new("enter", ListActivateAction, Some("YandexFast")),
            KeyBinding::new("escape", CloseOverlayAction, Some("YandexFast")),
        ]);
        #[cfg(target_os = "macos")]
        configure_macos_menus(cx);
        open_main_window(cx);
    });
}
