//! Клиент неофициального HTTP API Яндекс Музыки и локальное хранение OAuth-токена.
//!
//! Этот код — часть независимого open-source клиента энтузиастов. Он не аффилирован
//! с Яндексом, не поддержан Яндексом и не предоставляет никаких прав на контент сервиса.

use anyhow::{anyhow, Context as _, Result};
use atomic_write_file::{AtomicWriteFile, OpenOptions};
use base64::Engine;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;
use std::{
    fs,
    io::{self, Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

const API_BASE: &str = "https://api.music.yandex.net";
const MAX_JSON_BYTES: usize = 16 * 1024 * 1024;
const MAX_LYRICS_BYTES: usize = 8 * 1024 * 1024;
const MAX_AUDIO_MEMORY_BYTES: usize = 256 * 1024 * 1024;
const MAX_PLAYLIST_COVER_BYTES: usize = 16 * 1024 * 1024;

#[cfg(test)]
static TEST_API_BASE: Mutex<Option<String>> = Mutex::new(None);

#[cfg(test)]
pub fn set_test_api_base(base: Option<String>) {
    *TEST_API_BASE.lock().unwrap_or_else(|err| err.into_inner()) = base;
}

#[cfg(test)]
pub fn test_api_base_lock() -> std::sync::MutexGuard<'static, ()> {
    static TEST_API_BASE_LOCK: Mutex<()> = Mutex::new(());
    TEST_API_BASE_LOCK
        .lock()
        .unwrap_or_else(|err| err.into_inner())
}

fn validated_loopback_api_base(
    queue_fixture_configured: bool,
    value: Option<&str>,
) -> Option<String> {
    if !queue_fixture_configured {
        return None;
    }
    let base = value?.trim().trim_end_matches('/');
    let url = url::Url::parse(base).ok()?;
    let host = url.host_str()?;
    (url.scheme() == "http"
        && matches!(host, "127.0.0.1" | "localhost")
        && url.port().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(url.path(), "" | "/"))
    .then(|| base.to_string())
}

fn configured_loopback_api_base() -> Option<String> {
    validated_loopback_api_base(
        std::env::var_os("YANDEXFAST_TEST_QUEUE_FIXTURE").is_some(),
        std::env::var("YANDEXFAST_TEST_API_BASE").ok().as_deref(),
    )
}

pub(crate) fn test_loopback_api_base_override_active() -> bool {
    configured_loopback_api_base().is_some()
}

fn api_base() -> String {
    #[cfg(test)]
    if let Some(base) = TEST_API_BASE
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone()
    {
        return base;
    }
    // The UI audit harness can inject a loopback metadata service only together
    // with its explicit local playback fixture. A normal user launch never reads
    // this override, so the deterministic test transport cannot leak into the real path.
    if let Some(base) = configured_loopback_api_base() {
        return base;
    }
    API_BASE.to_string()
}
static NETWORK_REQUESTS: AtomicU64 = AtomicU64::new(0);
static NETWORK_ERRORS: AtomicU64 = AtomicU64::new(0);
static NETWORK_RESPONSE_BYTES: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default)]
pub struct NetworkStats {
    pub requests: u64,
    pub errors: u64,
    pub response_bytes: u64,
}

pub fn network_stats() -> NetworkStats {
    NetworkStats {
        requests: NETWORK_REQUESTS.load(Ordering::Relaxed),
        errors: NETWORK_ERRORS.load(Ordering::Relaxed),
        response_bytes: NETWORK_RESPONSE_BYTES.load(Ordering::Relaxed),
    }
}

fn network_request() {
    NETWORK_REQUESTS.fetch_add(1, Ordering::Relaxed);
}

fn network_error() {
    NETWORK_ERRORS.fetch_add(1, Ordering::Relaxed);
}

fn network_response_len(len: usize) {
    NETWORK_RESPONSE_BYTES.fetch_add(len as u64, Ordering::Relaxed);
}

fn is_network_failure(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<reqwest::Error>()
            .is_some_and(|err| err.is_connect() || err.is_timeout() || err.is_request())
    })
}

fn read_limited_bytes<R: Read>(
    mut reader: R,
    declared_len: Option<u64>,
    max: usize,
) -> std::result::Result<Vec<u8>, String> {
    if let Some(len) = declared_len {
        if len > max as u64 {
            return Err(format!(
                "response exceeds safety limit ({len} > {max} bytes)"
            ));
        }
    }
    let mut bytes = Vec::with_capacity(declared_len.unwrap_or(0).min(64 * 1024) as usize);
    reader
        .by_ref()
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("reading response: {err}"))?;
    if bytes.len() > max {
        return Err(format!("response exceeds safety limit ({max} bytes)"));
    }
    Ok(bytes)
}

fn read_limited_local_file(path: &std::path::Path, max: usize) -> Result<Vec<u8>> {
    let metadata = fs::metadata(path).context("reading local file metadata")?;
    if !metadata.is_file() {
        anyhow::bail!("local path is not a regular file");
    }
    if metadata.len() > max as u64 {
        anyhow::bail!(
            "local file exceeds safety limit ({} > {max} bytes)",
            metadata.len()
        );
    }
    let file = fs::File::open(path).context("opening local file")?;
    let mut bytes = Vec::with_capacity(metadata.len().min(64 * 1024) as usize);
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .context("reading local file")?;
    if bytes.len() > max {
        anyhow::bail!("local file exceeds safety limit ({max} bytes)");
    }
    Ok(bytes)
}

fn fixture_mode_enabled() -> bool {
    std::env::var_os("YANDEXFAST_TEST_QUEUE_FIXTURE").is_some()
}

fn validated_loopback_lrclib_base(value: Option<&str>) -> Option<String> {
    if !fixture_mode_enabled() {
        return None;
    }
    let base = value?.trim().trim_end_matches('/').to_string();
    if base.is_empty() {
        return None;
    }
    let url = url::Url::parse(&base).ok()?;
    let host = url.host_str()?;
    (url.scheme() == "http"
        && matches!(host, "127.0.0.1" | "localhost")
        && url.port().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(url.path(), "" | "/" | "/lrclib"))
    .then_some(base)
}

fn read_limited_response_text(
    resp: reqwest::blocking::Response,
    max: usize,
) -> std::result::Result<String, String> {
    let declared = resp.content_length();
    let bytes = read_limited_bytes(resp, declared, max)?;
    String::from_utf8(bytes).map_err(|_| "response is not valid UTF-8".to_string())
}

fn response_json(
    response: std::result::Result<reqwest::blocking::Response, reqwest::Error>,
) -> Result<Value> {
    let resp = match response {
        Ok(resp) => resp,
        Err(err) => {
            network_error();
            return Err(err).context("network request failed");
        }
    };
    let status = resp.status();
    let text = match read_limited_response_text(resp, MAX_JSON_BYTES) {
        Ok(text) => text,
        Err(err) => {
            network_error();
            return Err(anyhow!("{err}"));
        }
    };
    network_response_len(text.len());
    if !status.is_success() {
        network_error();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
            return Err(anyhow!(
                "HTTP {}: {}",
                status.as_u16(),
                text.chars().take(240).collect::<String>()
            ));
        }
        return Err(http_error(status, &text));
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn is_retryable_http_error(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    text.contains("HTTP 429") || text.contains("HTTP 5")
}

fn api_url(path: &str) -> Result<reqwest::Url> {
    let base = reqwest::Url::parse(&api_base()).context("invalid API base URL")?;
    if !path.starts_with('/') || path.starts_with("//") {
        return Err(anyhow!("API path must be an absolute relative path"));
    }
    let url = base.join(path).context("invalid API path")?;
    if url.origin() != base.origin() || !url.username().is_empty() || url.password().is_some() {
        return Err(anyhow!("API path escapes the configured API origin"));
    }
    Ok(url)
}

pub(crate) fn validate_remote_url(value: &str) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(value).context("invalid remote URL")?;
    let host = url.host_str().unwrap_or_default();
    let loopback_http = url.scheme() == "http" && matches!(host, "127.0.0.1" | "localhost");
    if url.scheme() != "https" && !loopback_http {
        return Err(anyhow!("only HTTPS remote URLs are allowed"));
    }
    Ok(url)
}
const DESKTOP_SIGN_KEY: &str = "kzqU4XhfCaY6B6JTHODeq5";
const DESKTOP_CLIENT: &str = "YandexMusicDesktopAppWindows/5.95.0";
pub const OAUTH_CLIENT_ID: &str = "23cabbbdc6cd418abb4b39c32c41195d";
pub const OAUTH_CLIENT_SECRET: &str = "53bc75238f0c4d08a118e51fe9203300";

fn http_error(status: reqwest::StatusCode, text: &str) -> anyhow::Error {
    if let Ok(json) = serde_json::from_str::<Value>(text) {
        if let Some(err) = json.get("error") {
            let name = err
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("ошибка API");
            let message = err.get("message").and_then(|v| v.as_str()).unwrap_or("");
            if message.is_empty() {
                return anyhow!("Яндекс API: {}", name);
            }
            return anyhow!("Яндекс API: {} — {}", name, message);
        }
    }
    anyhow!(
        "HTTP {}: {}",
        status.as_u16(),
        text.chars().take(240).collect::<String>()
    )
}

#[derive(Clone)]
pub struct YandexClient {
    token: String,
    language: String,
    http: reqwest::blocking::Client,
}

impl std::fmt::Debug for YandexClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("YandexClient")
            .field("token", &"<redacted>")
            .field("language", &self.language)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Account {
    pub uid: u64,
    pub login: String,
    pub display_name: String,
    pub plus: bool,
    pub region: String,
    #[serde(default)]
    pub avatar_url: String,
    #[serde(default)]
    pub full_name: String,
    #[serde(default)]
    pub registered_at: String,
    #[serde(default)]
    pub subscription_product: String,
    #[serde(default)]
    pub subscription_expires: String,
    #[serde(default)]
    pub subscription_price: String,
    #[serde(default)]
    pub subscription_vendor: String,
    #[serde(default)]
    pub subscription_is_fallback: bool,
    #[serde(default)]
    pub permissions: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub artist_ids: Vec<String>,
    pub album_id: String,
    pub album_title: String,
    pub duration_ms: u64,
    pub cover_uri: String,
    pub available: bool,
    pub lyrics_available: bool,
    pub explicit: bool,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub remember_position: bool,
    #[serde(default)]
    pub stream_position_sec: Option<f64>,
    #[serde(default)]
    pub stream_finished: bool,
    #[serde(default)]
    pub pub_date: String,
}

impl Track {
    pub fn artist_line(&self) -> String {
        if self.artists.is_empty() {
            "Неизвестный исполнитель".into()
        } else {
            self.artists.join(", ")
        }
    }
    pub fn cover_url(&self, size: &str) -> String {
        cover_url(&self.cover_uri, size)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub year: String,
    pub cover_uri: String,
    #[serde(default)]
    pub average_color: String,
    pub track_count: u32,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub chart_position: u32,
    #[serde(default)]
    pub chart_progress: String,
    #[serde(default)]
    pub likes_count: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub cover_uri: String,
    #[serde(default)]
    pub average_color: String,
    pub genres: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Playlist {
    pub uid: u64,
    pub kind: u64,
    pub title: String,
    pub owner: String,
    pub track_count: u32,
    pub cover_uri: String,
    #[serde(default)]
    pub average_color: String,
    pub description: String,
    pub generated_type: String,
    pub revision: u64,
    #[serde(default)]
    pub visibility: String,
    #[serde(default)]
    pub likes_count: u64,
}

impl Playlist {
    pub fn cover_url(&self, size: &str) -> String {
        cover_url(&self.cover_uri, size)
    }
}

#[derive(Clone, Debug, Default)]
pub struct WaveBatch {
    pub session_id: String,
    pub batch_id: String,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default)]
pub struct StationInfo {
    pub seed: String,
    pub kind: String,
    pub name: String,
    pub description: String,
    pub image_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct WaveContextItem {
    pub title: String,
    pub seed: String,
    pub image_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct WaveRestrictionValue {
    pub value: String,
    pub title: String,
    pub seed: String,
    pub image_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct WaveRestrictionGroup {
    pub title: String,
    pub values: Vec<WaveRestrictionValue>,
}

#[derive(Clone, Debug, Default)]
pub struct WaveSettingsData {
    pub context_items: Vec<WaveContextItem>,
    pub diversity: Option<WaveRestrictionGroup>,
    pub mood_energy: Option<WaveRestrictionGroup>,
    pub language: Option<WaveRestrictionGroup>,
}

#[derive(Clone, Debug)]
pub enum HomeLandingEntity {
    Playlist(Playlist),
    Album(Album),
}

#[derive(Clone, Debug, Default)]
pub struct HomeNeuroItem {
    pub station_id: String,
    pub title: String,
    pub background_color: String,
    pub title_color: String,
}

#[derive(Clone, Debug, Default)]
pub struct HomeConcert {
    pub id: String,
    pub title: String,
    pub city: String,
    pub place: String,
    pub datetime: String,
    pub cover_uri: String,
    pub content_rating: String,
    pub event_type: String,
}

#[derive(Clone, Debug, Default)]
pub struct ConcertDetails {
    pub concert: HomeConcert,
    pub description: String,
    pub min_price_value: u64,
    pub currency_symbol: String,
    pub lead_artist_id: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ConcertPlace {
    pub place: String,
    pub city: String,
    pub address: String,
    pub map_image_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct HomeLandingBlock {
    pub id: String,
    pub block_type: String,
    pub title: String,
    pub description: String,
    pub view_all_link: String,
    pub source_uri: String,
    pub source_count_web: u64,
    pub show_policy: String,
    pub loaded: bool,
    pub entities: Vec<HomeLandingEntity>,
    pub playlist: Option<Playlist>,
    pub tracks: Vec<Track>,
    pub neuromusic: Vec<HomeNeuroItem>,
    pub concerts: Vec<HomeConcert>,
}

#[derive(Clone, Debug, Default)]
pub struct HomeLandingTab {
    pub title: String,
    pub subtitle: String,
    pub covers: Vec<String>,
    pub blocks: Vec<HomeLandingBlock>,
}

#[derive(Clone, Debug, Default)]
pub struct HomeLanding {
    pub selected_tab_index: usize,
    pub tabs: Vec<HomeLandingTab>,
}

#[derive(Clone, Debug, Default)]
pub struct HomeData {
    pub personal_playlists: Vec<Playlist>,
    pub new_albums: Vec<Album>,
    pub new_playlists: Vec<Playlist>,
    pub chart: Vec<Track>,
    pub landing: Option<HomeLanding>,
}

#[derive(Clone, Debug, Default)]
pub struct NonMusicPromotion {
    pub title: String,
    pub subtitle: String,
    pub image_url: String,
    pub album_id: String,
    pub weblink: String,
}

#[derive(Clone, Debug, Default)]
pub struct NonMusicMix {
    pub id: String,
    pub title: String,
    pub weblink: String,
    pub cover_uri: String,
    pub cover_uris: Vec<String>,
    pub color: String,
    pub images_layout_type: String,
}

#[derive(Clone, Debug, Default)]
pub struct ContinueListenCover {
    pub uri: String,
    pub color: String,
}

#[derive(Clone, Debug, Default)]
pub struct ContinueListenBaseItem {
    pub title: String,
    pub covers: Vec<ContinueListenCover>,
    pub book_count: u64,
    pub podcast_count: u64,
    pub track_count: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ContinueListenLastPlayed {
    pub kind: String,
    pub track: Track,
    pub album: Option<Album>,
    pub playlist: Option<Playlist>,
    pub album_duration_sec: f64,
    pub album_duration_left_sec: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ContinueListenData {
    pub last_played: Option<ContinueListenLastPlayed>,
    pub bookshelf: ContinueListenBaseItem,
    pub new_episodes: ContinueListenBaseItem,
}

#[derive(Clone, Debug, Default)]
pub struct NonMusicBlock {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub description: String,
    pub view_all_link: String,
    pub source_uri: String,
    pub loaded: bool,
    pub albums: Vec<Album>,
    pub promotions: Vec<NonMusicPromotion>,
    pub playlist: Option<Playlist>,
    pub tracks: Vec<Track>,
    pub mixes: Vec<NonMusicMix>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}

#[derive(Clone, Debug, Default)]
pub struct NonMusicTab {
    pub id: String,
    pub title: String,
    pub blocks: Vec<NonMusicBlock>,
}

#[derive(Clone, Debug, Default)]
pub struct NonMusicLanding {
    pub title: String,
    pub tabs: Vec<NonMusicTab>,
    pub selected_tab_index: usize,
    pub continue_listen: Option<ContinueListenData>,
}

#[derive(Clone, Debug, Default)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
    pub podcast_episodes: Vec<Track>,
    pub podcasts: Vec<Album>,
}

#[derive(Clone, Debug, Default)]
pub struct LibraryData {
    pub liked_tracks: Vec<Track>,
    // Полный список id нужен для сердечек и ленивой подгрузки: у больших коллекций
    // нет смысла скачивать метаданные тысяч треков до того, как пользователь их открыл.
    pub liked_track_ids: Vec<String>,
    pub liked_tracks_cursor: usize,
    pub playlists: Vec<Playlist>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub podcasts: Vec<Album>,
}

#[derive(Clone, Debug)]
pub struct StreamInfo {
    pub url: String,
    pub codec: String,
    pub quality: String,
    pub bitrate: u32,
}

#[derive(Clone)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub interval: u64,
    pub expires_in: u64,
}

impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCode")
            .field("device_code", &"<redacted>")
            .field("user_code", &"<redacted>")
            .field("verification_url", &self.verification_url)
            .field("interval", &self.interval)
            .field("expires_in", &self.expires_in)
            .finish()
    }
}

fn unix_ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn hmac_sha256(key: &str, msg: &str) -> Vec<u8> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key.as_bytes()).expect("hmac key");
    mac.update(msg.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn file_info_sign(
    track_id: &str,
    quality: &str,
    codecs: &[&str],
    transport: &str,
) -> (u64, String) {
    let ts = unix_ts();
    let msg = format!(
        "{}{}{}{}{}",
        ts,
        track_id,
        quality,
        codecs.concat(),
        transport
    );
    let sign =
        base64::engine::general_purpose::STANDARD.encode(hmac_sha256(DESKTOP_SIGN_KEY, &msg));
    (ts, sign.trim_end_matches('=').to_string())
}

fn lyrics_sign(track_id: &str) -> (u64, String) {
    let ts = unix_ts();
    let msg = format!("{}{}", track_id, ts);
    (
        ts,
        base64::engine::general_purpose::STANDARD.encode(hmac_sha256(DESKTOP_SIGN_KEY, &msg)),
    )
}

fn decode_html_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after_amp = &rest[start + 1..];
        let Some(end) = after_amp.find(';') else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        if end > 32 {
            out.push('&');
            rest = after_amp;
            continue;
        }
        let entity = &after_amp[..end];
        let decoded = match entity.to_ascii_lowercase().as_str() {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            "mdash" => Some('—'),
            "ndash" => Some('–'),
            "hellip" => Some('…'),
            "laquo" => Some('«'),
            "raquo" => Some('»'),
            _ => {
                let numeric = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| {
                        entity
                            .strip_prefix('#')
                            .and_then(|decimal| decimal.parse::<u32>().ok())
                    });
                numeric.and_then(char::from_u32)
            }
        };
        if let Some(decoded) = decoded {
            out.push(decoded);
            rest = &after_amp[end + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

fn val_string(v: &Value) -> String {
    match v {
        Value::String(s) => decode_html_entities(s),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn get_string(v: &Value, key: &str) -> String {
    v.get(key).map(val_string).unwrap_or_default()
}

fn get_u64(v: &Value, key: &str) -> u64 {
    v.get(key)
        .and_then(|x| {
            x.as_u64()
                .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0)
}

fn get_bool(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

pub fn cover_url(uri: &str, size: &str) -> String {
    if uri.is_empty() {
        return String::new();
    }
    if uri.starts_with("http") {
        return uri.replace("%%", size);
    }
    format!("https://{}", uri.replace("%%", size))
}

fn artist_names(v: &Value) -> Vec<String> {
    v.get("artists")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|x| get_string(x, "name"))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn artist_ids(v: &Value) -> Vec<String> {
    v.get("artists")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|x| get_string(x, "id"))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn parse_home_concert(item: &Value) -> HomeConcert {
    let cover = item.get("cover").cloned().unwrap_or(Value::Null);
    HomeConcert {
        id: get_string(item, "id"),
        title: get_string(item, "concertTitle"),
        city: get_string(item, "city"),
        place: get_string(item, "place"),
        datetime: get_string(item, "datetime"),
        cover_uri: get_string(&cover, "uri"),
        content_rating: get_string(item, "contentRating"),
        event_type: item
            .get("eventInfo")
            .map(|info| get_string(info, "type"))
            .unwrap_or_default(),
    }
}

fn parse_track(v: &Value) -> Track {
    let album = v
        .get("albums")
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .cloned()
        .unwrap_or(Value::Null);
    Track {
        id: get_string(v, "id"),
        title: get_string(v, "title"),
        artists: artist_names(v),
        artist_ids: artist_ids(v),
        album_id: get_string(&album, "id"),
        album_title: get_string(&album, "title"),
        duration_ms: get_u64(v, "durationMs"),
        cover_uri: get_string(v, "coverUri")
            .or_if_empty(|| get_string(v, "ogImage"))
            .or_if_empty(|| {
                get_string(&album, "coverUri").or_if_empty(|| get_string(&album, "ogImage"))
            }),
        available: get_bool(v, "available"),
        lyrics_available: get_bool(v, "lyricsAvailable")
            || v.get("lyricsInfo").is_some_and(|info| {
                get_bool(info, "hasAvailableSyncLyrics") || get_bool(info, "hasAvailableTextLyrics")
            }),
        explicit: get_bool(v, "explicit") || get_string(v, "contentWarning").contains("explicit"),
        content_type: normalize_track_type(&get_string(v, "type")),
        remember_position: get_bool(v, "rememberPosition"),
        stream_position_sec: v
            .get("streamProgress")
            .and_then(|progress| progress.get("endPositionSec"))
            .and_then(|position| position.as_f64()),
        stream_finished: v
            .get("streamProgress")
            .and_then(|progress| progress.get("everFinished"))
            .and_then(|finished| finished.as_bool())
            .unwrap_or(false),
        pub_date: get_string(v, "pubDate"),
    }
}

// У музыкальных треков `type` нестабилен или отсутствует, поэтому сохраняем только
// non-music типы, которые реально влияют на подписи и поведение UI.
fn normalize_track_type(raw: &str) -> String {
    match raw {
        "audiobook" => "audiobook".into(),
        "podcast-episode" => "podcast".into(),
        _ => String::new(),
    }
}

fn parse_album(v: &Value) -> Album {
    let nested_cover_uri = v
        .get("cover")
        .and_then(|cover| cover.get("uri"))
        .map(val_string)
        .unwrap_or_default();
    let nested_average_color = v
        .get("cover")
        .and_then(|cover| cover.get("derivedColors"))
        .and_then(|colors| colors.get("average"))
        .map(val_string)
        .or_else(|| {
            v.get("cover")
                .and_then(|cover| cover.get("color"))
                .map(val_string)
        })
        .unwrap_or_default();
    Album {
        id: get_string(v, "id"),
        title: get_string(v, "title"),
        artists: artist_names(v),
        year: get_string(v, "year")
            .or_if_empty(|| get_string(v, "releaseDate").chars().take(4).collect()),
        cover_uri: get_string(v, "coverUri")
            .or_if_empty(|| get_string(v, "ogImage"))
            .or_if_empty(|| nested_cover_uri),
        average_color: get_string(v, "averageColor").or_if_empty(|| nested_average_color),
        track_count: get_u64(v, "trackCount") as u32,
        content_type: get_string(v, "type").or_if_empty(|| get_string(v, "albumType")),
        chart_position: 0,
        chart_progress: String::new(),
        likes_count: 0,
    }
}

fn parse_continue_listen_cover(value: &Value) -> ContinueListenCover {
    ContinueListenCover {
        uri: get_string(value, "uri"),
        color: get_string(value, "color"),
    }
}

fn parse_continue_listen_base(value: &Value) -> ContinueListenBaseItem {
    ContinueListenBaseItem {
        title: get_string(value, "title"),
        covers: value
            .get("covers")
            .and_then(|covers| covers.as_array())
            .map(|covers| {
                covers
                    .iter()
                    .take(2)
                    .map(parse_continue_listen_cover)
                    .collect()
            })
            .unwrap_or_default(),
        book_count: get_u64(value, "bookCount"),
        podcast_count: get_u64(value, "podcastCount"),
        track_count: get_u64(value, "trackCount"),
    }
}

fn parse_continue_listen(payload: &Value) -> Option<ContinueListenData> {
    let bookshelf = payload.get("bookshelf")?;
    let new_episodes = payload.get("newEpisodes")?;
    let last_played = payload.get("lastPlayed").and_then(|item| {
        let data = item.get("data")?;
        let kind = get_string(item, "type");
        let track = parse_track(data.get("track")?);
        if track.id.is_empty() {
            return None;
        }
        let album = data
            .get("album")
            .map(parse_album)
            .filter(|album| !album.id.is_empty());
        let playlist = data
            .get("playlist")
            .map(parse_playlist)
            .filter(|playlist| playlist.uid != 0 && playlist.kind != 0);
        Some(ContinueListenLastPlayed {
            kind,
            track,
            album,
            playlist,
            album_duration_sec: data
                .get("durationTotal")
                .and_then(|duration| duration.as_f64())
                .unwrap_or_default(),
            album_duration_left_sec: data
                .get("durationLeft")
                .and_then(|duration| duration.as_f64())
                .unwrap_or_default(),
        })
    });
    let data = ContinueListenData {
        last_played,
        bookshelf: parse_continue_listen_base(bookshelf),
        new_episodes: parse_continue_listen_base(new_episodes),
    };
    (!data.bookshelf.title.is_empty() || !data.new_episodes.title.is_empty()).then_some(data)
}

fn fill_nonmusic_block(block: &mut NonMusicBlock, payload: &Value) {
    if let Some(items) = payload.get("items").and_then(|x| x.as_array()) {
        block.albums = items
            .iter()
            .filter_map(|item| item.get("data"))
            .filter_map(|data| {
                let mut album = parse_album(data.get("album")?);
                if album.id.is_empty() {
                    return None;
                }
                if let Some(chart) = data.get("chart") {
                    album.chart_position = get_u64(chart, "position") as u32;
                    album.chart_progress = get_string(chart, "progress");
                }
                album.likes_count = get_u64(data, "likesCount");
                Some(album)
            })
            .take(100)
            .collect();
    }
    if let Some(items) = payload.get("items").and_then(|x| x.as_array()) {
        block.mixes = items
            .iter()
            .filter_map(|item| {
                let data = item.get("data").unwrap_or(item);
                let covers = data.get("covers").and_then(|covers| covers.as_array())?;
                let cover_uris: Vec<String> = covers
                    .iter()
                    .filter_map(|cover| {
                        cover.as_str().map(str::to_string).or_else(|| {
                            let uri = get_string(cover, "uri")
                                .or_if_empty(|| get_string(cover, "coverUri"))
                                .or_if_empty(|| get_string(cover, "ogImage"));
                            (!uri.is_empty()).then_some(uri)
                        })
                    })
                    .collect();
                let cover_uri = cover_uris.first().cloned()?;
                let first_cover = covers.first()?;
                let title = get_string(data, "title");
                if title.is_empty() {
                    return None;
                }
                Some(NonMusicMix {
                    id: get_string(data, "id").or_if_empty(|| get_string(item, "id")),
                    title,
                    weblink: get_string(data, "weblink")
                        .or_if_empty(|| get_string(data, "url"))
                        .or_if_empty(|| {
                            data.get("action")
                                .map(|action| get_string(action, "weblink"))
                                .unwrap_or_default()
                        }),
                    cover_uri,
                    cover_uris,
                    color: get_string(first_cover, "color"),
                    images_layout_type: data
                        .get("style")
                        .map(|style| get_string(style, "imagesLayoutType"))
                        .unwrap_or_default(),
                })
            })
            .take(100)
            .collect();
    }
    if let Some(items) = payload.get("items").and_then(|x| x.as_array()) {
        block.artists = items
            .iter()
            .filter_map(|item| {
                let data = item.get("data")?;
                let artist = data.get("artist")?;
                let artist = parse_artist(artist);
                (!artist.id.is_empty()).then_some(artist)
            })
            .take(100)
            .collect();
        block.playlists = items
            .iter()
            .filter_map(|item| {
                let data = item.get("data")?;
                let playlist_value = data.get("playlist")?;
                let mut playlist = parse_playlist(playlist_value);
                if playlist.uid == 0 || playlist.kind == 0 {
                    return None;
                }
                if playlist.track_count == 0 {
                    playlist.track_count = get_u64(data, "trackCount") as u32;
                }
                if playlist.likes_count == 0 {
                    playlist.likes_count = get_u64(data, "likesCount");
                }
                Some(playlist)
            })
            .take(100)
            .collect();
    }
    if let Some(promotions) = payload.get("promotions").and_then(|x| x.as_array()) {
        block.promotions = promotions
            .iter()
            .map(|promotion| {
                let weblink = promotion
                    .get("action")
                    .map(|action| {
                        get_string(action, "weblink").or_if_empty(|| get_string(action, "deeplink"))
                    })
                    .unwrap_or_default();
                NonMusicPromotion {
                    title: get_string(promotion, "title"),
                    subtitle: get_string(promotion, "subtitle"),
                    image_url: get_string(promotion, "imageUrl"),
                    album_id: weblink
                        .strip_prefix("/album/")
                        .unwrap_or_default()
                        .to_string(),
                    weblink,
                }
            })
            .filter(|promotion| !promotion.title.is_empty())
            .take(8)
            .collect();
    }
    if let Some(playlist) = payload.get("playlist") {
        let playlist = parse_playlist(playlist);
        if playlist.kind != 0 {
            block.playlist = Some(playlist);
        }
    }
    if let Some(tracks) = payload.get("tracks").and_then(|x| x.as_array()) {
        block.tracks = tracks
            .iter()
            .map(parse_track)
            .filter(|track| !track.id.is_empty())
            .take(12)
            .collect();
    }
}

fn parse_artist(v: &Value) -> Artist {
    let cover_uri = v
        .get("cover")
        .and_then(|c| c.get("uri"))
        .map(val_string)
        .unwrap_or_else(|| get_string(v, "ogImage"));
    Artist {
        id: get_string(v, "id"),
        name: get_string(v, "name"),
        cover_uri,
        average_color: get_string(v, "averageColor"),
        genres: v
            .get("genres")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn parse_playlist(v: &Value) -> Playlist {
    let data = if v
        .get("data")
        .is_some_and(|d| d.get("uid").is_some() || d.get("kind").is_some())
    {
        v.get("data").unwrap()
    } else {
        v
    };
    let cover_uri = data
        .get("cover")
        .and_then(|c| c.get("uri"))
        .map(val_string)
        .or_else(|| {
            data.get("cover")
                .and_then(|c| c.get("itemsUri"))
                .and_then(|a| a.as_array())
                .and_then(|a| a.first())
                .map(val_string)
        })
        .unwrap_or_else(|| get_string(data, "ogImage"));
    Playlist {
        uid: get_u64(data, "uid"),
        kind: get_u64(data, "kind"),
        title: get_string(data, "title"),
        owner: data
            .get("owner")
            .map(|o| get_string(o, "name"))
            .unwrap_or_default(),
        track_count: get_u64(data, "trackCount") as u32,
        cover_uri,
        average_color: get_string(data, "averageColor"),
        description: get_string(data, "descriptionFormatted")
            .or_if_empty(|| get_string(data, "description")),
        generated_type: get_string(data, "generatedPlaylistType")
            .or_if_empty(|| get_string(data, "type")),
        revision: get_u64(data, "revision"),
        visibility: get_string(data, "visibility").or_if_empty(|| "private".into()),
        likes_count: get_u64(data, "likesCount"),
    }
}

// Небольшой аналог Option::or_else для пустых строк. Отдельное имя выбрано
// специально, чтобы в парсерах не путать fallback строки с fallback Option.
trait StringOrEmpty {
    fn or_if_empty<F: FnOnce() -> String>(self, f: F) -> String;
}
impl StringOrEmpty for String {
    fn or_if_empty<F: FnOnce() -> String>(self, f: F) -> String {
        if self.is_empty() {
            f()
        } else {
            self
        }
    }
}

fn shared_http_client() -> reqwest::blocking::Client {
    static SHARED_HTTP: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
    SHARED_HTTP
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .user_agent(DESKTOP_CLIENT)
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_else(|_| reqwest::blocking::Client::new())
        })
        .clone()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidatedContentRange {
    pub length: u64,
    pub total: Option<u64>,
}

pub fn parse_validated_content_range(
    value: Option<&str>,
    requested_start: u64,
) -> Result<ValidatedContentRange> {
    let value = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow!("HTTP 206 без Content-Range"))?;
    let range = value
        .strip_prefix("bytes ")
        .ok_or_else(|| anyhow!("неподдерживаемый Content-Range: {value}"))?;
    let (span, total) = range
        .split_once('/')
        .ok_or_else(|| anyhow!("некорректный Content-Range: {value}"))?;
    let (start, end) = span
        .split_once('-')
        .ok_or_else(|| anyhow!("некорректный Content-Range: {value}"))?;
    let start = start
        .parse::<u64>()
        .map_err(|_| anyhow!("некорректный Content-Range start: {value}"))?;
    let end = end
        .parse::<u64>()
        .map_err(|_| anyhow!("некорректный Content-Range end: {value}"))?;
    if start != requested_start || end < start {
        return Err(anyhow!(
            "HTTP Range mismatch: requested bytes={requested_start}-, got {value}"
        ));
    }
    let total = if total == "*" {
        None
    } else {
        let total = total
            .parse::<u64>()
            .map_err(|_| anyhow!("некорректный Content-Range total: {value}"))?;
        if end >= total {
            return Err(anyhow!("некорректный Content-Range length: {value}"));
        }
        Some(total)
    };
    let length = end
        .checked_sub(start)
        .and_then(|distance| distance.checked_add(1))
        .ok_or_else(|| anyhow!("переполнение Content-Range length: {value}"))?;
    Ok(ValidatedContentRange { length, total })
}

struct ExactLengthRead<R> {
    inner: R,
    remaining: u64,
}

impl<R: Read> ExactLengthRead<R> {
    fn new(inner: R, length: u64) -> Self {
        Self {
            inner,
            remaining: length,
        }
    }
}

impl<R: Read> Read for ExactLengthRead<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 || buf.is_empty() {
            return Ok(0);
        }
        let wanted = buf
            .len()
            .min(self.remaining.min(usize::MAX as u64) as usize);
        let read = self.inner.read(&mut buf[..wanted])?;
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!(
                    "HTTP Range body ended early: {} bytes missing",
                    self.remaining
                ),
            ));
        }
        self.remaining = self.remaining.saturating_sub(read as u64);
        Ok(read)
    }
}

impl YandexClient {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            language: String::new(),
            // reqwest Client is an Arc around a connection pool. Sharing it keeps
            // API/CDN TLS connections warm across screens, stream-info lookups and
            // progressive audio starts instead of paying a fresh handshake per track.
            http: shared_http_client(),
        }
    }

    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = language.into();
        self
    }

    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let url = api_url(path)?;
        let mut last_error = None;
        for attempt in 0..3 {
            network_request();
            let mut request = self
                .http
                .get(url.clone())
                .header("Authorization", format!("OAuth {}", self.token))
                .header("Yandex-Music-Client", DESKTOP_CLIENT);
            if !self.language.is_empty() {
                request = request.header("Accept-Language", &self.language);
            }
            let resp = request.query(query).send();
            match response_json(resp) {
                Ok(value) => return Ok(value),
                Err(err)
                    if attempt < 2
                        && (is_network_failure(&err) || is_retryable_http_error(&err)) =>
                {
                    let backoff_ms = 250_u64 << attempt;
                    let jitter = rand::random::<u64>() % 120;
                    std::thread::sleep(std::time::Duration::from_millis(backoff_ms + jitter));
                    last_error = Some(err);
                }
                Err(err) => return Err(err),
            }
        }
        Err(last_error.unwrap_or_else(|| anyhow!("network request failed")))
    }

    fn post_form(&self, path: &str, form: &[(&str, String)]) -> Result<Value> {
        let url = api_url(path)?;
        network_request();
        let resp = self
            .http
            .post(url)
            .header("Authorization", format!("OAuth {}", self.token))
            .header("Yandex-Music-Client", DESKTOP_CLIENT)
            .form(form)
            .send();
        response_json(resp)
    }

    fn post_empty(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let url = api_url(path)?;
        network_request();
        let resp = self
            .http
            .post(url)
            .header("Authorization", format!("OAuth {}", self.token))
            .header("Yandex-Music-Client", DESKTOP_CLIENT)
            .query(query)
            .send();
        response_json(resp)
    }

    fn post_json(&self, path: &str, body: Value) -> Result<Value> {
        let url = api_url(path)?;
        network_request();
        let resp = self
            .http
            .post(url)
            .header("Authorization", format!("OAuth {}", self.token))
            .header("Yandex-Music-Client", DESKTOP_CLIENT)
            .json(&body)
            .send();
        response_json(resp)
    }

    fn yandex_id_avatar_url(&self) -> Option<String> {
        network_request();
        let response = self
            .http
            .get("https://login.yandex.ru/info?format=json")
            .header("Authorization", format!("OAuth {}", self.token))
            .send();
        let json = response_json(response).ok()?;
        let empty = json
            .get("is_avatar_empty")
            .and_then(|value| value.as_bool())
            .unwrap_or(true);
        let avatar_id = json.get("default_avatar_id")?.as_str()?;
        (!empty && !avatar_id.is_empty())
            .then(|| format!("https://avatars.yandex.net/get-yapic/{avatar_id}/islands-200"))
    }

    pub fn account(&self) -> Result<Account> {
        let json = self.get("/account/status", &[])?;
        let r = json.get("result").cloned().unwrap_or(Value::Null);
        let a = r.get("account").cloned().unwrap_or(Value::Null);
        let uid = get_u64(&a, "uid");
        if uid == 0 {
            return Err(anyhow!("токен не принят: аккаунт не вернулся"));
        }
        let avatar_url = self.yandex_id_avatar_url().unwrap_or_default();
        let plus = r
            .get("plus")
            .and_then(|p| p.get("hasPlus"))
            .and_then(|x| x.as_bool())
            .unwrap_or(false)
            || r.get("permissions")
                .and_then(|p| p.get("values"))
                .and_then(|x| x.as_array())
                .is_some_and(|vals| vals.iter().any(|x| x.as_str() == Some("play-full-tracks")));
        let permissions: Vec<String> = r
            .get("permissions")
            .and_then(|p| p.get("values"))
            .and_then(|x| x.as_array())
            .map(|vals| {
                vals.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let subscription = r
            .get("subscription")
            .and_then(|subscription| subscription.get("autoRenewable"))
            .and_then(|auto| {
                if auto.is_array() {
                    auto.as_array().and_then(|items| items.first()).cloned()
                } else if auto.is_object() {
                    Some(auto.clone())
                } else {
                    None
                }
            })
            .unwrap_or(Value::Null);
        let product = subscription.get("product").cloned().unwrap_or(Value::Null);
        let price = product.get("price").cloned().unwrap_or(Value::Null);
        let subscription_is_fallback = get_string(&product, "productId") == "falllback_id"
            || (get_u64(&subscription, "orderId") == 0
                && get_string(&price, "currency") == "no-information");
        let price_label = match (
            price.get("amount").and_then(|x| {
                x.as_f64()
                    .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
            }),
            price.get("currency").and_then(|x| x.as_str()),
        ) {
            (Some(amount), Some(currency)) if amount > 0.0 => {
                format!("{amount:.0} {currency}")
            }
            _ => String::new(),
        };
        Ok(Account {
            uid,
            login: get_string(&a, "login"),
            display_name: get_string(&a, "displayName").or_if_empty(|| get_string(&a, "login")),
            plus,
            region: get_string(&a, "regionCode"),
            avatar_url,
            full_name: get_string(&a, "fullName"),
            registered_at: get_string(&a, "registeredAt"),
            subscription_product: get_string(&product, "type"),
            subscription_expires: get_string(&subscription, "expires"),
            subscription_price: price_label,
            subscription_vendor: get_string(&subscription, "vendor"),
            subscription_is_fallback,
            permissions,
        })
    }

    pub fn track(&self, track_id: &str) -> Result<Track> {
        let json = self.get(&format!("/tracks/{track_id}"), &[])?;
        json.get("result")
            .and_then(|result| result.as_array())
            .and_then(|tracks| tracks.first())
            .map(parse_track)
            .filter(|track| !track.id.is_empty())
            .ok_or_else(|| anyhow!("трек не найден"))
    }

    pub fn search(&self, text: &str) -> Result<SearchResults> {
        let json = self.get(
            "/search",
            &[
                ("text", text.into()),
                ("nocorrect", "False".into()),
                ("type", "all".into()),
                ("page", "0".into()),
                ("playlist-in-best", "True".into()),
            ],
        )?;
        let r = json.get("result").cloned().unwrap_or(Value::Null);
        let section = |name: &str| {
            r.get(name)
                .and_then(|x| x.get("results"))
                .and_then(|x| x.as_array())
                .cloned()
                .unwrap_or_default()
        };
        Ok(SearchResults {
            tracks: section("tracks")
                .iter()
                .map(parse_track)
                .filter(|t| !t.id.is_empty())
                .collect(),
            albums: section("albums")
                .iter()
                .map(parse_album)
                .filter(|x| !x.id.is_empty())
                .collect(),
            artists: section("artists")
                .iter()
                .map(parse_artist)
                .filter(|x| !x.id.is_empty())
                .collect(),
            playlists: section("playlists")
                .iter()
                .map(parse_playlist)
                .filter(|x| x.kind != 0)
                .collect(),
            // Аудиокниги и подкасты приходят отдельными search-секциями, но по форме почти
            // совпадают с треками/альбомами — это позволяет переиспользовать playback и detail pipeline.
            podcast_episodes: section("podcast_episodes")
                .iter()
                .map(parse_track)
                .filter(|t| !t.id.is_empty())
                .collect(),
            podcasts: section("podcasts")
                .iter()
                .map(parse_album)
                .filter(|x| !x.id.is_empty())
                .collect(),
        })
    }

    pub fn search_suggestions(&self, text: &str) -> Result<Vec<String>> {
        let json = self.get("/search/suggest", &[("part", text.into())])?;
        Ok(json
            .get("result")
            .and_then(|result| result.get("suggestions"))
            .and_then(|items| items.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .filter(|item| !item.trim().is_empty())
                    .take(8)
                    .collect()
            })
            .unwrap_or_default())
    }

    pub fn tracks(&self, ids: &[String]) -> Result<Vec<Track>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let chunks: Vec<Vec<String>> = ids.chunks(100).map(|chunk| chunk.to_vec()).collect();
        let mut all = Vec::new();
        for group in chunks.chunks(6) {
            let mut results = std::thread::scope(|scope| {
                let handles: Vec<_> = group
                    .iter()
                    .enumerate()
                    .map(|(index, chunk)| {
                        scope.spawn(move || {
                            let result = self.post_form(
                                "/tracks",
                                &[
                                    ("track-ids", chunk.join(",")),
                                    ("with-positions", "True".into()),
                                ],
                            );
                            (index, result)
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| handle.join().expect("track metadata worker"))
                    .collect::<Vec<_>>()
            });
            results.sort_by_key(|(index, _)| *index);
            for (_, result) in results {
                let json = result?;
                if let Some(arr) = json.get("result").and_then(|x| x.as_array()) {
                    all.extend(arr.iter().map(parse_track).filter(|t| !t.id.is_empty()));
                }
            }
        }
        Ok(all)
    }

    pub fn album_tracks(&self, album_id: &str) -> Result<(Album, Vec<Track>)> {
        let json = self.get(&format!("/albums/{}/with-tracks", album_id), &[])?;
        let r = json.get("result").cloned().unwrap_or(Value::Null);
        let album = parse_album(&r);
        let tracks = r
            .get("volumes")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .flat_map(|vol| vol.as_array().cloned().unwrap_or_default())
            .map(|x| parse_track(&x))
            .filter(|t| !t.id.is_empty())
            .collect();
        Ok((album, tracks))
    }

    pub fn artist_info(&self, artist_id: &str) -> Result<Artist> {
        let json = self.get(&format!("/artists/{}", artist_id), &[])?;
        let artist = json
            .get("result")
            .and_then(|r| r.get("artist"))
            .map(parse_artist)
            .unwrap_or_default();
        if artist.id.is_empty() {
            Err(anyhow!("Яндекс не вернул артиста"))
        } else {
            Ok(artist)
        }
    }

    pub fn artist_tracks(&self, artist_id: &str) -> Result<Vec<Track>> {
        let json = self.get(
            &format!("/artists/{}/tracks", artist_id),
            &[("page", "0".into()), ("page-size", "50".into())],
        )?;
        let arr = json
            .get("result")
            .and_then(|r| r.get("tracks"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(arr
            .iter()
            .map(parse_track)
            .filter(|t| !t.id.is_empty())
            .collect())
    }

    pub fn similar_artists(&self, artist_id: &str) -> Result<Vec<Artist>> {
        let json = self.get(&format!("/artists/{}/similar", artist_id), &[])?;
        Ok(json
            .get("result")
            .and_then(|result| result.get("similarArtists"))
            .and_then(|artists| artists.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(parse_artist)
            .filter(|artist| !artist.id.is_empty() && artist.name != "unknown")
            .collect())
    }

    pub fn similar_tracks(&self, track_id: &str) -> Result<Vec<Track>> {
        let json = self.get(&format!("/tracks/{}/similar", track_id), &[])?;
        Ok(json
            .get("result")
            .and_then(|result| result.get("similarTracks"))
            .and_then(|tracks| tracks.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(parse_track)
            .filter(|track| !track.id.is_empty())
            .collect())
    }

    pub fn artist_albums(&self, artist_id: &str) -> Result<Vec<Album>> {
        let json = self.get(
            &format!("/artists/{}/direct-albums", artist_id),
            &[
                ("page", "0".into()),
                ("page-size", "30".into()),
                ("sort-by", "year".into()),
            ],
        )?;
        let arr = json
            .get("result")
            .and_then(|r| r.get("albums"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(arr
            .iter()
            .map(parse_album)
            .filter(|x| !x.id.is_empty())
            .collect())
    }

    pub fn playlist_tracks(&self, uid: u64, kind: u64) -> Result<(Playlist, Vec<Track>)> {
        let json = self.get(&format!("/users/{}/playlists/{}", uid, kind), &[])?;
        let r = json.get("result").cloned().unwrap_or(Value::Null);
        let playlist = parse_playlist(&r);
        let mut tracks = Vec::new();
        if let Some(arr) = r.get("tracks").and_then(|x| x.as_array()) {
            for item in arr {
                if let Some(t) = item.get("track") {
                    let track = parse_track(t);
                    if !track.id.is_empty() {
                        tracks.push(track);
                    }
                }
            }
        }
        if tracks.is_empty() {
            let ids: Vec<String> = r
                .get("tracks")
                .and_then(|x| x.as_array())
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|x| get_string(x, "id"))
                .filter(|s| !s.is_empty())
                .collect();
            tracks = self.tracks(&ids)?;
        }
        Ok((playlist, tracks))
    }

    pub fn generated_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>> {
        let json = self.get(&format!("/playlists/personal/{}", playlist_id), &[])?;
        let arr = json
            .get("result")
            .and_then(|r| r.get("tracks"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        let mut tracks = Vec::new();
        for item in arr {
            if let Some(t) = item.get("track") {
                let track = parse_track(t);
                if !track.id.is_empty() {
                    tracks.push(track);
                }
            }
        }
        Ok(tracks)
    }

    fn home_block_from_skeleton(value: &Value) -> HomeLandingBlock {
        let data = value.get("data").cloned().unwrap_or(Value::Null);
        let source = data.get("source").cloned().unwrap_or(Value::Null);
        let view_all = data.get("viewAllAction").cloned().unwrap_or(Value::Null);
        HomeLandingBlock {
            id: get_string(value, "id"),
            block_type: get_string(value, "type"),
            title: get_string(&data, "title"),
            description: get_string(&data, "description"),
            view_all_link: get_string(&view_all, "weblink"),
            source_uri: get_string(&source, "uri"),
            source_count_web: get_u64(&source, "countWeb"),
            show_policy: get_string(&data, "showPolicy"),
            loaded: false,
            entities: Vec::new(),
            playlist: None,
            tracks: Vec::new(),
            neuromusic: Vec::new(),
            concerts: Vec::new(),
        }
    }

    fn fill_home_block(block: &mut HomeLandingBlock, payload: &Value) {
        block.loaded = true;
        match block.block_type.as_str() {
            "EDITORIAL_COMPILATION"
            | "RECOMMENDED_PLAYLISTS"
            | "NEW_PLAYLISTS"
            | "PERSONAL_PLAYLISTS" => {
                for item in payload
                    .get("items")
                    .and_then(|items| items.as_array())
                    .cloned()
                    .unwrap_or_default()
                {
                    let item_type = get_string(&item, "type");
                    let data = item.get("data").cloned().unwrap_or(Value::Null);
                    if item_type.contains("album") {
                        let mut album =
                            parse_album(&data.get("album").cloned().unwrap_or(data.clone()));
                        if album.artists.is_empty() {
                            album.artists = data
                                .get("artists")
                                .and_then(|artists| artists.as_array())
                                .map(|artists| {
                                    artists
                                        .iter()
                                        .map(|artist| get_string(artist, "name"))
                                        .filter(|name| !name.is_empty())
                                        .collect()
                                })
                                .unwrap_or_default();
                        }
                        if !album.id.is_empty() {
                            block.entities.push(HomeLandingEntity::Album(album));
                        }
                    } else {
                        let mut playlist =
                            parse_playlist(&data.get("playlist").cloned().unwrap_or(data.clone()));
                        if playlist.likes_count == 0 {
                            playlist.likes_count = get_u64(&data, "likesCount");
                        }
                        if playlist.kind != 0 || !playlist.title.is_empty() {
                            block.entities.push(HomeLandingEntity::Playlist(playlist));
                        }
                    }
                }
            }
            "OPEN_PLAYLIST" | "SMART_OPEN_PLAYLIST" => {
                let playlist =
                    parse_playlist(&payload.get("playlist").cloned().unwrap_or(Value::Null));
                if playlist.kind != 0 || !playlist.title.is_empty() {
                    block.playlist = Some(playlist);
                }
                block.tracks = payload
                    .get("tracks")
                    .and_then(|tracks| tracks.as_array())
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(parse_track)
                    .filter(|track| !track.id.is_empty())
                    .collect();
            }
            "CHART_TRACKS" => {
                let chart = payload.get("chart").cloned().unwrap_or(Value::Null);
                let playlist = parse_playlist(&chart);
                if playlist.kind != 0 || !playlist.title.is_empty() {
                    block.playlist = Some(playlist);
                }
                block.tracks = chart
                    .get("tracks")
                    .and_then(|tracks| tracks.as_array())
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|item| parse_track(&item.get("track").cloned().unwrap_or(item.clone())))
                    .filter(|track| !track.id.is_empty())
                    .collect();
            }
            "CONCERTS_PERSONAL" | "CONCERTS_TOP" | "EDITORIAL_CONCERTS" | "VIEWED_CONCERTS" => {
                block.concerts = payload
                    .get("concerts")
                    .and_then(|items| items.as_array())
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(parse_home_concert)
                    .filter(|item| !item.id.is_empty())
                    .collect();
            }
            "NEUROMUSIC" => {
                block.neuromusic = payload
                    .get("items")
                    .and_then(|items| items.as_array())
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|item| {
                        let style = item.get("style").cloned().unwrap_or(Value::Null);
                        HomeNeuroItem {
                            station_id: get_string(item, "stationId"),
                            title: get_string(item, "title"),
                            background_color: get_string(&style, "backgroundColor"),
                            title_color: get_string(&style, "titleColor"),
                        }
                    })
                    .filter(|item| !item.station_id.is_empty())
                    .collect();
            }
            "MIXES_MUSIC" | "MIXES" | "MIXES_GRID" => {
                for item in payload
                    .get("items")
                    .and_then(|items| items.as_array())
                    .cloned()
                    .unwrap_or_default()
                {
                    let data = item.get("data").cloned().unwrap_or(item);
                    let playlist = parse_playlist(&data.get("playlist").cloned().unwrap_or(data));
                    if playlist.kind != 0 || !playlist.title.is_empty() {
                        block.entities.push(HomeLandingEntity::Playlist(playlist));
                    }
                }
            }
            _ => {}
        }
    }

    pub fn concert_details(&self, concert_id: &str) -> Result<ConcertDetails> {
        let payload = self.get(&format!("/concerts/{concert_id}/info"), &[])?;
        let concert_value = payload.get("concert").cloned().unwrap_or(Value::Null);
        let description = payload.get("description").cloned().unwrap_or(Value::Null);
        let min_price = payload.get("minPrice").cloned().unwrap_or(Value::Null);
        Ok(ConcertDetails {
            concert: parse_home_concert(&concert_value),
            description: get_string(&description, "text"),
            min_price_value: get_u64(&min_price, "value"),
            currency_symbol: get_string(&min_price, "currencySymbol"),
            lead_artist_id: get_u64(&payload, "leadArtistId"),
        })
    }

    pub fn concert_place(&self, concert_id: &str) -> Result<ConcertPlace> {
        let payload = self.get(&format!("/concerts/{concert_id}/blocks/place"), &[])?;
        let map = payload.get("map").cloned().unwrap_or(Value::Null);
        Ok(ConcertPlace {
            place: get_string(&payload, "place"),
            city: get_string(&payload, "city"),
            address: get_string(&payload, "address"),
            map_image_url: get_string(&map, "imageUrl"),
        })
    }

    pub fn artist_concerts(&self, artist_id: u64) -> Result<Vec<HomeConcert>> {
        let payload = self.get(&format!("/artists/{artist_id}/blocks/artist-concerts"), &[])?;
        Ok(payload
            .get("concerts")
            .and_then(|items| items.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|item| parse_home_concert(item.get("concert").unwrap_or(item)))
            .filter(|item| !item.id.is_empty())
            .collect())
    }

    fn canonical_home_landing(&self) -> Result<HomeLanding> {
        let skeleton = self.get("/landing/skeleton/main", &[])?;
        let tabs_block = skeleton
            .get("blocks")
            .and_then(|blocks| blocks.as_array())
            .and_then(|blocks| blocks.first())
            .cloned()
            .unwrap_or(Value::Null);
        let tabs_data = tabs_block.get("data").cloned().unwrap_or(Value::Null);
        let mut landing = HomeLanding {
            selected_tab_index: get_u64(&tabs_data, "selectedTabIndex") as usize,
            tabs: Vec::new(),
        };
        let metadata = self
            .get("/landing/skeleton/main/tabs", &[])
            .unwrap_or(Value::Null);
        let metadata_tabs = metadata
            .get("tabs")
            .and_then(|tabs| tabs.as_array())
            .cloned()
            .unwrap_or_default();
        for (tab_index, tab_value) in tabs_data
            .get("tabs")
            .and_then(|tabs| tabs.as_array())
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
        {
            let mut tab = HomeLandingTab {
                title: get_string(&tab_value, "title"),
                subtitle: String::new(),
                covers: Vec::new(),
                blocks: tab_value
                    .get("blocks")
                    .and_then(|blocks| blocks.as_array())
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(Self::home_block_from_skeleton)
                    .collect(),
            };
            if let Some(meta) = metadata_tabs.get(tab_index) {
                tab.subtitle = get_string(meta, "subtitle");
                tab.covers = meta
                    .get("covers")
                    .and_then(|covers| covers.as_array())
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(val_string)
                    .filter(|cover| !cover.is_empty())
                    .collect();
                if tab.title.is_empty() {
                    tab.title = get_string(meta, "title");
                }
            }
            landing.tabs.push(tab);
        }
        if landing.tabs.is_empty() {
            return Err(anyhow!("Яндекс API: empty main landing skeleton"));
        }
        if landing.selected_tab_index >= landing.tabs.len() {
            landing.selected_tab_index = 0;
        }
        Ok(landing)
    }

    pub fn load_home_block(&self, block: &mut HomeLandingBlock) -> Result<()> {
        let result = (|| {
            if block.source_uri.is_empty() {
                return Ok(());
            }
            let payload = if block.source_count_web > 0 {
                let key = if block.block_type == "CHART_TRACKS" {
                    "limit"
                } else {
                    "count"
                };
                self.get(
                    &block.source_uri,
                    &[(key, block.source_count_web.to_string())],
                )?
            } else {
                self.get(&block.source_uri, &[])?
            };
            Self::fill_home_block(block, &payload);
            Ok(())
        })();
        block.loaded = true;
        result
    }

    pub fn home(&self) -> Result<HomeData> {
        if let Ok(landing) = self.canonical_home_landing() {
            let chart = self.chart().unwrap_or_default();
            return Ok(HomeData {
                landing: Some(landing),
                chart,
                ..HomeData::default()
            });
        }
        let (landing_result, chart_result) = std::thread::scope(|scope| {
            let landing_handle = scope.spawn(|| {
                self.get(
                    "/landing3",
                    &[
                        (
                            "blocks",
                            "personalplaylists,new-releases,new-playlists".into(),
                        ),
                        ("eitherUserId", "10254713668400548221".into()),
                    ],
                )
            });
            let chart_handle = scope.spawn(|| self.chart());
            (
                landing_handle.join().expect("landing worker"),
                chart_handle.join().expect("chart worker"),
            )
        });
        let json = landing_result?;
        let blocks = json
            .get("result")
            .and_then(|r| r.get("blocks"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        let mut home = HomeData::default();
        for block in blocks {
            let typ = get_string(&block, "type");
            let entities = block
                .get("entities")
                .and_then(|x| x.as_array())
                .cloned()
                .unwrap_or_default();
            if typ.contains("personal") {
                for e in entities {
                    let d = e.get("data").cloned().unwrap_or(Value::Null);
                    let mut p = parse_playlist(&d);
                    if p.kind != 0 {
                        if p.generated_type.is_empty() {
                            p.generated_type = get_string(&d, "type");
                        }
                        home.personal_playlists.push(p);
                    }
                }
            } else if typ == "new-releases" {
                for e in entities {
                    let d = e.get("data").cloned().unwrap_or(Value::Null);
                    let a = parse_album(&d);
                    if !a.id.is_empty() {
                        home.new_albums.push(a);
                    }
                }
            } else if typ == "new-playlists" {
                for e in entities {
                    let d = e.get("data").cloned().unwrap_or(Value::Null);
                    let p = parse_playlist(&d);
                    if p.kind != 0 {
                        home.new_playlists.push(p);
                    }
                }
            }
        }
        home.chart = chart_result?;
        Ok(home)
    }

    pub fn chart(&self) -> Result<Vec<Track>> {
        let json = self.get("/landing3/chart", &[])?;
        let arr = json
            .get("result")
            .and_then(|r| r.get("chart"))
            .and_then(|c| c.get("tracks"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(arr
            .iter()
            .filter_map(|x| x.get("track"))
            .map(parse_track)
            .filter(|t| !t.id.is_empty())
            .collect())
    }

    pub fn podcasts_landing(&self) -> Result<Vec<Album>> {
        let json = self.get("/landing3/podcasts", &[])?;
        let ids: Vec<String> = json
            .get("result")
            .and_then(|result| result.get("podcasts"))
            .and_then(|podcasts| podcasts.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .take(24)
            .filter_map(|id| id.as_u64().map(|value| value.to_string()))
            .collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let albums_json = self.get("/albums", &[("album-ids", ids.join(","))])?;
        Ok(albums_json
            .get("result")
            .and_then(|albums| albums.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(parse_album)
            .filter(|album| !album.id.is_empty())
            .collect())
    }

    pub fn load_nonmusic_block(&self, block: &mut NonMusicBlock) -> Result<()> {
        let result = (|| {
            if block.source_uri.is_empty() {
                return Ok(());
            }
            let payload = self.get(&block.source_uri, &[])?;
            let payload = payload.get("result").unwrap_or(&payload);
            fill_nonmusic_block(block, payload);
            Ok(())
        })();
        block.loaded = true;
        result
    }

    pub fn mixes_page(&self) -> Result<NonMusicBlock> {
        let payload = self.get("/landing/block/mixes", &[("fullList", "true".into())])?;
        let payload = payload.get("result").unwrap_or(&payload);
        let mut block = NonMusicBlock {
            id: "mixes".into(),
            kind: "MIXES_PAGE".into(),
            loaded: true,
            ..NonMusicBlock::default()
        };
        fill_nonmusic_block(&mut block, payload);
        if block.mixes.is_empty() {
            return Err(anyhow!("Яндекс API: empty mixes page"));
        }
        Ok(block)
    }

    pub fn nonmusic_editorial_playlist_catalogue(
        &self,
        category_id: &str,
    ) -> Result<(String, NonMusicBlock)> {
        let payload = self.get(&format!("/non-music/editorial/playlist/{category_id}"), &[])?;
        let payload = payload.get("result").unwrap_or(&payload);
        let title = get_string(payload, "title");
        let ids: Vec<(u64, u64)> = payload
            .get("entities")
            .and_then(|items| items.as_array())
            .into_iter()
            .flatten()
            .map(|item| (get_u64(item, "uid"), get_u64(item, "kind")))
            .filter(|(uid, kind)| *uid != 0 && *kind != 0)
            .collect();
        if ids.is_empty() {
            return Err(anyhow!("Яндекс API: empty editorial playlist catalogue"));
        }

        let mut playlists = Vec::new();
        let mut batch_error = None;
        for chunk in ids.chunks(20) {
            let mut query = vec![("resumeStream", "false".to_string())];
            for (uid, kind) in chunk {
                query.push(("playlistIds", format!("{uid}:{kind}")));
            }
            match self.get("/playlists", &query) {
                Ok(payload) => {
                    let result = payload.get("result").unwrap_or(&payload);
                    let values = result
                        .get("playlists")
                        .and_then(|items| items.as_array())
                        .or_else(|| result.as_array());
                    if let Some(values) = values {
                        playlists.extend(
                            values
                                .iter()
                                .map(parse_playlist)
                                .filter(|playlist| playlist.uid != 0 && playlist.kind != 0),
                        );
                    }
                }
                Err(err) => {
                    batch_error = Some(err);
                    break;
                }
            }
        }
        if playlists.is_empty() {
            if batch_error.is_some() {
                return self.nonmusic_block_entities(category_id);
            }
            return Err(anyhow!("Яндекс API: empty editorial playlist batch"));
        }

        Ok((
            title,
            NonMusicBlock {
                id: category_id.into(),
                kind: "EDITORIAL_PLAYLIST_CATALOGUE".into(),
                loaded: true,
                playlists,
                ..NonMusicBlock::default()
            },
        ))
    }

    pub fn nonmusic_block_entities(&self, block_id: &str) -> Result<(String, NonMusicBlock)> {
        let payload = self.get(
            &format!("/landing/block/{block_id}/entities"),
            &[("page", "0".into()), ("pageSize", "100".into())],
        )?;
        let payload = payload.get("result").unwrap_or(&payload);
        let mut block = NonMusicBlock {
            id: block_id.into(),
            kind: "EDITORIAL_COMPILATION".into(),
            loaded: true,
            ..NonMusicBlock::default()
        };
        fill_nonmusic_block(&mut block, payload);
        let title = get_string(payload, "title");
        if title.is_empty()
            && block.albums.is_empty()
            && block.mixes.is_empty()
            && block.promotions.is_empty()
            && block.tracks.is_empty()
            && block.artists.is_empty()
            && block.playlists.is_empty()
        {
            return Err(anyhow!("Яндекс API: empty landing block entities"));
        }
        Ok((title, block))
    }

    pub fn nonmusic_landing(&self, preload_blocks: usize) -> Result<NonMusicLanding> {
        let json = self.get("/landing/skeleton/non_music", &[])?;
        let root = json.get("result").unwrap_or(&json);
        let mut landing = NonMusicLanding {
            title: get_string(root, "title"),
            ..NonMusicLanding::default()
        };
        let Some(root_blocks) = root.get("blocks").and_then(|x| x.as_array()) else {
            return Err(anyhow!("Яндекс API: empty non-music landing"));
        };
        let mut requests = Vec::new();
        for root_block in root_blocks {
            if get_string(root_block, "type") == "CONTINUE_LISTEN" {
                let uri = root_block
                    .get("data")
                    .and_then(|data| data.get("source"))
                    .map(|source| get_string(source, "uri"))
                    .unwrap_or_default();
                if !uri.is_empty() {
                    if let Ok(payload) = self.get(&uri, &[]) {
                        let payload = payload.get("result").unwrap_or(&payload);
                        landing.continue_listen = parse_continue_listen(payload);
                    }
                }
            }
            if get_string(root_block, "type") != "TABS" {
                continue;
            }
            let Some(data) = root_block.get("data") else {
                continue;
            };
            landing.selected_tab_index = get_u64(data, "selectedTabIndex") as usize;
            let Some(tabs) = data.get("tabs").and_then(|x| x.as_array()) else {
                continue;
            };
            for tab in tabs {
                let mut out_tab = NonMusicTab {
                    id: get_string(tab, "id"),
                    title: get_string(tab, "title"),
                    blocks: Vec::new(),
                };
                if let Some(blocks) = tab.get("blocks").and_then(|x| x.as_array()) {
                    // The desktop client preloads only the first landing blocks and fetches the
                    // rest lazily during scroll. Keep the same bounded shape, but resolve those
                    // small independent editorial payloads concurrently rather than hiding the
                    // page behind ten sequential round-trips.
                    for (block_index, raw_block) in blocks.iter().enumerate() {
                        let uri = raw_block
                            .get("data")
                            .and_then(|data| data.get("source"))
                            .map(|source| get_string(source, "uri"))
                            .unwrap_or_default();
                        let block = NonMusicBlock {
                            id: get_string(raw_block, "id"),
                            kind: get_string(raw_block, "type"),
                            title: raw_block
                                .get("data")
                                .map(|data| get_string(data, "title"))
                                .unwrap_or_default(),
                            description: raw_block
                                .get("data")
                                .map(|data| get_string(data, "description"))
                                .unwrap_or_default(),
                            view_all_link: raw_block
                                .get("data")
                                .and_then(|data| data.get("viewAllAction"))
                                .map(|action| {
                                    get_string(action, "weblink")
                                        .or_if_empty(|| get_string(action, "deeplink"))
                                })
                                .unwrap_or_default(),
                            loaded: uri.is_empty(),
                            source_uri: uri.clone(),
                            ..NonMusicBlock::default()
                        };
                        if block_index < preload_blocks && !uri.is_empty() {
                            requests.push((landing.tabs.len(), block_index, uri));
                        }
                        out_tab.blocks.push(block);
                    }
                }
                if !out_tab.id.is_empty() {
                    landing.tabs.push(out_tab);
                }
            }
        }
        for chunk in requests.chunks(12) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|(tab_index, block_index, uri)| {
                        let client = YandexClient::clone(self);
                        scope.spawn(move || (*tab_index, *block_index, client.get(uri, &[])))
                    })
                    .collect();
                for handle in handles {
                    let (tab_index, block_index, result) = handle.join().expect("nonmusic worker");
                    if let Some(block) = landing
                        .tabs
                        .get_mut(tab_index)
                        .and_then(|tab| tab.blocks.get_mut(block_index))
                    {
                        if let Ok(payload) = result {
                            let payload = payload.get("result").unwrap_or(&payload);
                            fill_nonmusic_block(block, payload);
                        }
                        block.loaded = true;
                    }
                }
            });
        }
        for tab in &mut landing.tabs {
            tab.blocks.retain(|block| {
                !block.loaded
                    || !block.albums.is_empty()
                    || !block.promotions.is_empty()
                    || !block.tracks.is_empty()
                    || !block.mixes.is_empty()
            });
        }
        if landing.tabs.is_empty() {
            return Err(anyhow!("Яндекс API: empty non-music tabs"));
        }
        if landing.selected_tab_index >= landing.tabs.len() {
            landing.selected_tab_index = 0;
        }
        Ok(landing)
    }

    pub fn user_playlists(&self, uid: u64) -> Result<Vec<Playlist>> {
        let json = self.get(&format!("/users/{}/playlists/list", uid), &[])?;
        Ok(json
            .get("result")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(parse_playlist)
            .filter(|p| p.kind != 0)
            .collect())
    }

    pub fn library(&self, uid: u64) -> Result<LibraryData> {
        let likes_json = self.get(
            &format!("/users/{}/likes/tracks", uid),
            &[("if-modified-since-revision", "0".into())],
        )?;
        let ids: Vec<String> = likes_json
            .get("result")
            .and_then(|r| r.get("library"))
            .and_then(|l| l.get("tracks"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|x| get_string(x, "id"))
            .filter(|x| !x.is_empty())
            .collect();
        let initial_ids: Vec<String> = ids.iter().take(120).cloned().collect();
        // Секции библиотеки независимы, поэтому запрашиваем их параллельно.
        // До ленивой подгрузки эти round-trip'ы складывались в несколько секунд
        // даже до того, как sidebar получал первый плейлист.
        let (
            liked_tracks_result,
            playlists_json_result,
            albums_json_result,
            artists_json_result,
            liked_playlists_json_result,
            podcasts_result,
        ) = std::thread::scope(|scope| {
            let tracks_handle = scope.spawn(|| self.tracks(&initial_ids));
            let playlists_handle =
                scope.spawn(|| self.get(&format!("/users/{}/playlists/list", uid), &[]));
            let albums_handle = scope.spawn(|| {
                self.get(
                    &format!("/users/{}/likes/albums", uid),
                    &[("rich", "True".into())],
                )
            });
            let artists_handle = scope.spawn(|| {
                self.get(
                    &format!("/users/{}/likes/artists", uid),
                    &[("rich", "True".into())],
                )
            });
            let liked_playlists_handle = scope.spawn(|| {
                self.get(
                    &format!("/users/{}/likes/playlists", uid),
                    &[("rich", "True".into())],
                )
            });
            let podcasts_handle = scope.spawn(|| self.podcasts_landing());
            (
                tracks_handle.join().expect("liked tracks worker"),
                playlists_handle.join().expect("playlists worker"),
                albums_handle.join().expect("albums worker"),
                artists_handle.join().expect("artists worker"),
                liked_playlists_handle
                    .join()
                    .expect("liked playlists worker"),
                podcasts_handle.join().expect("podcasts worker"),
            )
        });
        let liked_tracks = liked_tracks_result?;
        let liked_tracks_cursor = initial_ids.len();
        let playlists_json = playlists_json_result?;
        let albums_json = albums_json_result?;
        let artists_json = artists_json_result?;
        let liked_playlists_json = liked_playlists_json_result?;
        let podcasts = podcasts_result.unwrap_or_default();

        let playlists: Vec<Playlist> = playlists_json
            .get("result")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(parse_playlist)
            .filter(|p| p.kind != 0)
            .collect();

        let albums = albums_json
            .get("result")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|like| like.get("album"))
            .map(parse_album)
            .filter(|x| !x.id.is_empty())
            .collect();

        let artists = artists_json
            .get("result")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|like| like.get("artist").unwrap_or(like))
            .map(parse_artist)
            .filter(|x| !x.id.is_empty())
            .collect();

        let liked_playlists: Vec<Playlist> = liked_playlists_json
            .get("result")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|like| like.get("playlist"))
            .map(parse_playlist)
            .filter(|x| x.kind != 0)
            .collect();
        let mut playlists = playlists;
        for playlist in liked_playlists {
            if !playlists
                .iter()
                .any(|item| item.uid == playlist.uid && item.kind == playlist.kind)
            {
                playlists.push(playlist);
            }
        }

        Ok(LibraryData {
            liked_tracks,
            liked_track_ids: ids,
            liked_tracks_cursor,
            playlists,
            albums,
            artists,
            podcasts,
        })
    }

    pub fn liked_playlist_keys(&self, uid: u64) -> Result<Vec<(u64, u64)>> {
        let json = self.get(
            &format!("/users/{}/likes/playlists", uid),
            &[("rich", "True".into())],
        )?;
        Ok(json
            .get("result")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|like| like.get("playlist"))
            .map(|playlist| (get_u64(playlist, "uid"), get_u64(playlist, "kind")))
            .filter(|(owner, kind)| *owner != 0 && *kind != 0)
            .collect())
    }

    pub fn like_track(&self, uid: u64, track_id: &str, like: bool) -> Result<()> {
        let action = if like { "add-multiple" } else { "remove" };
        self.post_form(
            &format!("/users/{}/likes/tracks/{}", uid, action),
            &[("track-ids", track_id.into())],
        )?;
        Ok(())
    }

    pub fn dislike_track(&self, uid: u64, track_id: &str) -> Result<()> {
        self.post_empty(
            &format!("/users/{}/dislikes/tracks/add", uid),
            &[("track-id", track_id.into())],
        )?;
        Ok(())
    }

    pub fn undislike_track(&self, uid: u64, track_id: &str) -> Result<()> {
        self.post_form(
            &format!("/users/{}/dislikes/tracks/remove", uid),
            &[("track-ids", track_id.into())],
        )?;
        Ok(())
    }

    pub fn disliked_track_ids(&self, uid: u64) -> Result<Vec<String>> {
        let json = self.get(&format!("/users/{}/dislikes/tracks", uid), &[])?;
        Ok(json
            .get("result")
            .and_then(|result| result.get("library"))
            .and_then(|library| library.get("tracks"))
            .and_then(|tracks| tracks.as_array())
            .map(|tracks| {
                tracks
                    .iter()
                    .map(|track| get_string(track, "id"))
                    .filter(|id| !id.is_empty())
                    .collect()
            })
            .unwrap_or_default())
    }

    pub fn like_album(&self, uid: u64, album_id: &str, like: bool) -> Result<()> {
        if like {
            self.post_empty(
                &format!("/users/{}/likes/albums/add", uid),
                &[("album-id", album_id.into())],
            )?;
        } else {
            self.post_empty(
                &format!("/users/{}/likes/albums/{}/remove", uid, album_id),
                &[],
            )?;
        }
        Ok(())
    }

    pub fn like_artist(&self, uid: u64, artist_id: &str, like: bool) -> Result<()> {
        if like {
            self.post_empty(
                &format!("/users/{}/likes/artists/add", uid),
                &[("artist-id", artist_id.into())],
            )?;
        } else {
            self.post_empty(
                &format!("/users/{}/likes/artists/{}/remove", uid, artist_id),
                &[],
            )?;
        }
        Ok(())
    }

    pub fn like_playlist(&self, uid: u64, owner_uid: u64, kind: u64, like: bool) -> Result<()> {
        let action = if like { "add-multiple" } else { "remove" };
        let json = self.post_form(
            &format!("/users/{}/likes/playlists/{}", uid, action),
            &[("playlist-ids", format!("{}:{}", owner_uid, kind))],
        )?;
        if json.get("result").and_then(|x| x.as_str()) == Some("ok") {
            Ok(())
        } else {
            Err(anyhow!(
                "Яндекс не подтвердил изменение избранного плейлиста"
            ))
        }
    }

    pub fn create_playlist(&self, uid: u64, title: &str, visibility: &str) -> Result<Playlist> {
        let visibility = if visibility == "public" {
            "public"
        } else {
            "private"
        };
        let json = self.post_empty(
            &format!("/users/{}/playlists/create", uid),
            [("title", title.into()), ("visibility", visibility.into())].as_slice(),
        )?;
        let playlist = parse_playlist(json.get("result").unwrap_or(&Value::Null));
        if playlist.kind == 0 {
            Err(anyhow!("Яндекс не вернул созданный плейлист"))
        } else {
            Ok(playlist)
        }
    }

    pub fn delete_playlist(&self, uid: u64, kind: u64) -> Result<()> {
        self.post_empty(&format!("/users/{}/playlists/{}/delete", uid, kind), &[])?;
        Ok(())
    }

    pub fn playlist_rename(&self, uid: u64, kind: u64, title: &str) -> Result<Playlist> {
        let json = self.post_form(
            &format!("/users/{}/playlists/{}/name", uid, kind),
            &[("value", title.into())],
        )?;
        let playlist = parse_playlist(json.get("result").unwrap_or(&Value::Null));
        if playlist.kind == 0 {
            Err(anyhow!("Яндекс не подтвердил переименование плейлиста"))
        } else {
            Ok(playlist)
        }
    }

    pub fn playlist_set_description(
        &self,
        uid: u64,
        kind: u64,
        description: &str,
    ) -> Result<Playlist> {
        let json = self.post_form(
            &format!("/users/{}/playlists/{}/description", uid, kind),
            &[("value", description.into())],
        )?;
        let playlist = parse_playlist(json.get("result").unwrap_or(&Value::Null));
        if playlist.kind == 0 {
            Err(anyhow!("Яндекс не подтвердил изменение описания плейлиста"))
        } else {
            Ok(playlist)
        }
    }

    pub fn playlist_set_visibility(
        &self,
        uid: u64,
        kind: u64,
        visibility: &str,
    ) -> Result<Playlist> {
        let visibility = if visibility == "public" {
            "public"
        } else {
            "private"
        };
        let json = self.post_form(
            &format!("/users/{}/playlists/{}/visibility", uid, kind),
            &[("value", visibility.into())],
        )?;
        let playlist = parse_playlist(json.get("result").unwrap_or(&Value::Null));
        if playlist.kind == 0 {
            Err(anyhow!(
                "Яндекс не подтвердил изменение видимости плейлиста"
            ))
        } else {
            Ok(playlist)
        }
    }

    pub fn playlist_upload_cover(&self, uid: u64, kind: u64, path: &std::path::Path) -> Result<()> {
        let bytes = read_limited_local_file(path, MAX_PLAYLIST_COVER_BYTES)
            .context("reading cover image")?;
        let format = image::guess_format(&bytes).context("обложка должна быть PNG или JPEG")?;
        let mime = match format {
            image::ImageFormat::Png => "image/png",
            image::ImageFormat::Jpeg => "image/jpeg",
            _ => return Err(anyhow!("обложка должна быть PNG или JPEG")),
        };
        let dimensions = image::ImageReader::new(std::io::Cursor::new(bytes.as_slice()))
            .with_guessed_format()
            .context("не удалось определить формат обложки")?
            .into_dimensions()
            .context("не удалось прочитать размеры обложки")?;
        if dimensions.0 < 100 || dimensions.1 < 100 {
            return Err(anyhow!(
                "обложка слишком маленькая: нужно минимум 100×100 пикселей"
            ));
        }
        let part = reqwest::blocking::multipart::Part::bytes(bytes)
            .file_name("cover")
            .mime_str(mime)
            .context("invalid cover mime")?;
        let form = reqwest::blocking::multipart::Form::new().part("image", part);
        network_request();
        let response = self
            .http
            .post(format!(
                "{}/users/{uid}/playlists/{kind}/cover/upload",
                api_base()
            ))
            .header("Authorization", format!("OAuth {}", self.token))
            .header("Yandex-Music-Client", DESKTOP_CLIENT)
            .multipart(form)
            .send();
        response_json(response)?;
        Ok(())
    }

    pub fn playlist_move_track(
        &self,
        uid: u64,
        kind: u64,
        revision: u64,
        from: usize,
        to: usize,
        track: &Track,
    ) -> Result<()> {
        let diff = serde_json::json!([
            {
                "op": "delete",
                "from": from,
                "to": from + 1
            },
            {
                "op": "insert",
                "at": to,
                "tracks": [{ "id": track.id, "albumId": track.album_id }]
            }
        ])
        .to_string();
        self.post_form(
            &format!("/users/{}/playlists/{}/change", uid, kind),
            &[
                ("kind", kind.to_string()),
                ("diff", diff),
                ("revision", revision.to_string()),
            ],
        )?;
        Ok(())
    }

    pub fn playlist_add_track(
        &self,
        uid: u64,
        kind: u64,
        revision: u64,
        track: &Track,
    ) -> Result<()> {
        let diff = serde_json::json!([{
            "op": "insert",
            "at": 0,
            "tracks": [{ "id": track.id, "albumId": track.album_id }]
        }])
        .to_string();
        self.post_form(
            &format!("/users/{}/playlists/{}/change-relative", uid, kind),
            &[("diff", diff), ("revision", revision.to_string())],
        )?;
        Ok(())
    }

    pub fn playlist_remove_track(
        &self,
        uid: u64,
        kind: u64,
        revision: u64,
        position: usize,
        track: &Track,
    ) -> Result<()> {
        let diff = serde_json::json!([{
            "op": "delete",
            "from": position,
            "to": position + 1,
            "tracks": [{ "id": track.id, "albumId": track.album_id }]
        }])
        .to_string();
        self.post_form(
            &format!("/users/{}/playlists/{}/change-relative", uid, kind),
            &[("diff", diff), ("revision", revision.to_string())],
        )?;
        Ok(())
    }

    pub fn stream_info(
        &self,
        track_id: &str,
        lossless: bool,
        efficient: bool,
    ) -> Result<StreamInfo> {
        let (quality, codecs): (&str, Vec<&str>) = if lossless {
            ("lossless", vec!["flac", "flac-mp4", "mp3"])
        } else if efficient {
            ("lq", vec!["mp3", "aac-mp4", "aac"])
        } else {
            ("nq", vec!["mp3", "aac-mp4", "aac"])
        };
        let (ts, sign) = file_info_sign(track_id, quality, &codecs, "raw");
        let query = [
            ("ts", ts.to_string()),
            ("trackId", track_id.into()),
            ("quality", quality.into()),
            ("codecs", codecs.join(",")),
            ("transports", "raw".into()),
            ("sign", sign),
        ];
        // CDN/API edge occasionally resets an otherwise valid TLS request. Stream
        // lookup is idempotent and runs off the UI thread, so one short retry is
        // cheaper than dropping a user-initiated track after a transient reset.
        let mut json = self.get("/get-file-info", &query);
        if json.as_ref().err().is_some_and(is_network_failure) {
            std::thread::sleep(std::time::Duration::from_millis(350));
            json = self.get("/get-file-info", &query);
        }
        let json = json?;
        let d = json
            .get("result")
            .and_then(|r| r.get("downloadInfo"))
            .cloned()
            .unwrap_or(Value::Null);
        let url = get_string(&d, "url").or_if_empty(|| {
            d.get("urls")
                .and_then(|a| a.as_array())
                .and_then(|a| a.first())
                .map(val_string)
                .unwrap_or_default()
        });
        if url.is_empty() {
            return Err(anyhow!("Яндекс не вернул URL потока"));
        }
        Ok(StreamInfo {
            url,
            codec: get_string(&d, "codec"),
            quality: get_string(&d, "quality"),
            bitrate: get_u64(&d, "bitrate") as u32,
        })
    }

    pub fn open_stream(&self, url: &str) -> Result<reqwest::blocking::Response> {
        let url = validate_remote_url(url)?;
        let resp = self.http.get(url).send().context("download failed")?;
        if !resp.status().is_success() {
            return Err(anyhow!("HTTP {}", resp.status()));
        }
        Ok(resp)
    }

    pub fn open_stream_range(
        &self,
        url: &str,
        start: u64,
        expected_total: Option<u64>,
    ) -> Result<Box<dyn Read + Send>> {
        let url = validate_remote_url(url)?;
        let resp = self
            .http
            .get(url)
            .header(reqwest::header::RANGE, format!("bytes={}-", start))
            .send()
            .context("range download failed")?;
        if resp.status() == reqwest::StatusCode::PARTIAL_CONTENT {
            let content_range = resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let validated = parse_validated_content_range(content_range.as_deref(), start)?;
            if let Some(expected_total) = expected_total {
                if validated.total != Some(expected_total) {
                    return Err(anyhow!(
                        "HTTP Range total mismatch: expected {expected_total}, got {}",
                        validated
                            .total
                            .map(|total| total.to_string())
                            .unwrap_or_else(|| "unknown".into())
                    ));
                }
            }
            if let Some(content_length) = resp.content_length() {
                if content_length != validated.length {
                    return Err(anyhow!(
                        "HTTP Range Content-Length mismatch: body {content_length}, range {}",
                        validated.length
                    ));
                }
            }
            return Ok(Box::new(ExactLengthRead::new(resp, validated.length)));
        }
        if resp.status().is_success() {
            return Err(anyhow!("сервер не поддержал HTTP Range seek"));
        }
        Err(anyhow!("HTTP {}", resp.status()))
    }

    pub fn fetch_stream_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self.open_stream(url)?;
        let declared = resp.content_length();
        read_limited_bytes(resp, declared, MAX_AUDIO_MEMORY_BYTES).map_err(|err| anyhow!("{err}"))
    }

    /// Получает открытый Lyricsfile с точными таймкодами слов из LRCLIB.
    /// Вызывается только при явно включённой пользовательской настройке: запрос
    /// содержит название трека, исполнителя, альбом и длительность.
    pub fn lrclib_lyricsfile(&self, track: &Track) -> Result<Option<String>> {
        network_request();
        let duration = (track.duration_ms as f64 / 1000.0).round() as u64;
        let artist = track
            .artists
            .first()
            .cloned()
            .unwrap_or_else(|| track.artist_line());
        let lrclib_base = validated_loopback_lrclib_base(
            std::env::var("YANDEXFAST_TEST_LRCLIB_BASE").ok().as_deref(),
        )
        .unwrap_or_else(|| "https://lrclib.net".to_string());
        let response = self
            .http
            .get(format!("{}/api/get", lrclib_base.trim_end_matches('/')))
            .header(
                reqwest::header::USER_AGENT,
                format!(
                    "YandexFast/{} (+https://github.com/yakushevhk/YandexMusic)",
                    env!("CARGO_PKG_VERSION")
                ),
            )
            .timeout(std::time::Duration::from_secs(8))
            .query(&[
                ("track_name", track.title.as_str()),
                ("artist_name", artist.as_str()),
                ("album_name", track.album_title.as_str()),
                ("duration", duration.to_string().as_str()),
            ])
            .send()
            .context("LRCLIB lyrics request failed")?;
        let status = response.status();
        let text = read_limited_response_text(response, MAX_LYRICS_BYTES)
            .map_err(|err| anyhow!("{err}"))
            .context("reading LRCLIB lyrics")?;
        network_response_len(text.len());
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            network_error();
            return Err(anyhow!("LRCLIB lyrics HTTP {}", status.as_u16()));
        }
        let json: Value = serde_json::from_str(&text).context("parsing LRCLIB lyrics")?;
        Ok(json
            .get("lyricsfile")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string))
    }

    pub fn lyrics(&self, track_id: &str) -> Result<String> {
        let (ts, sign) = lyrics_sign(track_id);
        let json = self.get(
            &format!("/tracks/{}/lyrics", track_id),
            &[
                ("format", "TEXT".into()),
                ("timeStamp", ts.to_string()),
                ("sign", sign),
            ],
        )?;
        if let Some(text) = json
            .get("result")
            .and_then(|r| r.get("lyrics"))
            .map(val_string)
            .filter(|s| !s.is_empty())
        {
            return Ok(text);
        }
        let download_url = json
            .get("result")
            .and_then(|r| r.get("downloadUrl"))
            .map(val_string)
            .unwrap_or_default();
        if download_url.is_empty() {
            return Err(anyhow!("текст не найден"));
        }
        let download_url = validate_remote_url(&download_url)?;
        let resp = self
            .http
            .get(download_url)
            .send()
            .context("lyrics download failed")?;
        if !resp.status().is_success() {
            return Err(anyhow!("lyrics download HTTP {}", resp.status().as_u16()));
        }
        let text = read_limited_response_text(resp, MAX_LYRICS_BYTES)
            .map_err(|err| anyhow!("{err}"))
            .context("reading lyrics")?;
        if text.trim().is_empty() {
            Err(anyhow!("текст не найден"))
        } else {
            Ok(text)
        }
    }

    pub fn synced_lyrics(&self, track_id: &str) -> Result<String> {
        let (ts, sign) = lyrics_sign(track_id);
        let json = self.get(
            &format!("/tracks/{}/lyrics", track_id),
            &[
                ("format", "LRC".into()),
                ("timeStamp", ts.to_string()),
                ("sign", sign),
            ],
        )?;
        let download_url = json
            .get("result")
            .and_then(|r| r.get("downloadUrl"))
            .map(val_string)
            .unwrap_or_default();
        if download_url.is_empty() {
            return Err(anyhow!("синхронизированный текст не найден"));
        }
        let download_url = validate_remote_url(&download_url)?;
        let resp = self
            .http
            .get(download_url)
            .send()
            .context("lyrics download failed")?;
        if !resp.status().is_success() {
            return Err(anyhow!("lyrics download HTTP {}", resp.status().as_u16()));
        }
        read_limited_response_text(resp, MAX_LYRICS_BYTES)
            .map_err(|err| anyhow!("{err}"))
            .context("reading lyrics")
    }

    fn parse_wave_batch(json: Value) -> WaveBatch {
        let result = json.get("result").cloned().unwrap_or(Value::Null);
        let arr = result
            .get("sequence")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        let mut tracks = Vec::new();
        for item in arr {
            if let Some(t) = item.get("track") {
                let track = parse_track(t);
                if !track.id.is_empty() {
                    tracks.push(track);
                }
            }
        }
        WaveBatch {
            session_id: get_string(&result, "radioSessionId"),
            batch_id: get_string(&result, "batchId"),
            tracks,
        }
    }

    pub fn wave_settings(&self, seed: Option<&str>) -> Result<WaveSettingsData> {
        let mut query = Vec::new();
        if let Some(seed) = seed.filter(|seed| !seed.is_empty()) {
            query.push(("seeds", seed.to_string()));
        }
        let json = self.get("/rotor/wave/settings", &query)?;
        let result = json.get("result").cloned().unwrap_or(Value::Null);
        let parse_group = |name: &str| -> Option<WaveRestrictionGroup> {
            let group = result.get("settingRestrictions")?.get(name)?;
            let values = group
                .get("possibleValues")
                .and_then(|items| items.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter(|item| {
                            !item
                                .get("unspecified")
                                .and_then(|value| value.as_bool())
                                .unwrap_or(false)
                        })
                        .map(|item| WaveRestrictionValue {
                            value: get_string(item, "value"),
                            title: get_string(item, "name"),
                            seed: get_string(item, "serializedSeed"),
                            image_url: get_string(item, "imageUrl"),
                        })
                        .filter(|item| !item.seed.is_empty() && !item.title.is_empty())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if values.is_empty() {
                None
            } else {
                Some(WaveRestrictionGroup {
                    title: get_string(group, "name"),
                    values,
                })
            }
        };
        let context_items = result
            .get("blocks")
            .and_then(|blocks| blocks.as_array())
            .into_iter()
            .flatten()
            .filter(|block| block.get("type").and_then(|kind| kind.as_str()) == Some("contexts"))
            .flat_map(|block| {
                block
                    .get("items")
                    .and_then(|items| items.as_array())
                    .cloned()
                    .unwrap_or_default()
            })
            .map(|item| {
                let id = item.get("id").cloned().unwrap_or(Value::Null);
                let kind = get_string(&id, "type");
                let tag = get_string(&id, "tag");
                WaveContextItem {
                    title: get_string(&item, "name"),
                    seed: if kind.is_empty() || tag.is_empty() {
                        String::new()
                    } else {
                        format!("{kind}:{tag}")
                    },
                    image_url: get_string(&item, "specialContextImage"),
                }
            })
            .filter(|item| !item.seed.is_empty() && !item.title.is_empty())
            .collect();
        Ok(WaveSettingsData {
            context_items,
            diversity: parse_group("diversity"),
            mood_energy: parse_group("moodEnergy"),
            language: parse_group("language"),
        })
    }

    pub fn rotor_stations(&self) -> Result<Vec<StationInfo>> {
        let json = self.get("/rotor/stations/list", &[])?;
        let rows = json
            .get("result")
            .and_then(|result| result.as_array())
            .cloned()
            .unwrap_or_default();
        let mut stations = Vec::new();
        for row in rows {
            let station = row.get("station").cloned().unwrap_or(Value::Null);
            let id = station.get("id").cloned().unwrap_or(Value::Null);
            let kind = get_string(&id, "type");
            let tag = get_string(&id, "tag");
            if !matches!(kind.as_str(), "mood" | "genre" | "activity") || tag.is_empty() {
                continue;
            }
            let name = get_string(&station, "name");
            if name.is_empty() {
                continue;
            }
            let image_url = get_string(&station, "fullImageUrl")
                .or_if_empty(|| {
                    station
                        .get("icon")
                        .map(|icon| get_string(icon, "imageUrl"))
                        .unwrap_or_default()
                })
                // Station icons are rendered at 58 logical px. Rotor assets do
                // not support every arbitrary size (notably 120x120 can be a
                // hard 404), while 200x200 is one of their stable resize buckets
                // and stays smaller than the old 300x300 decode path.
                .replace("%%", "200x200");
            stations.push(StationInfo {
                seed: format!("{kind}:{tag}"),
                kind,
                name,
                description: get_string(&row, "rupDescription")
                    .or_if_empty(|| get_string(&row, "rupTitle")),
                image_url: if image_url.is_empty() {
                    String::new()
                } else {
                    format!("https://{image_url}")
                },
            });
        }
        stations.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name.cmp(&b.name)));
        stations.dedup_by(|a, b| a.seed == b.seed);
        Ok(stations)
    }

    pub fn wave_session_new(&self, seed: Option<&str>) -> Result<WaveBatch> {
        let station = seed
            .map(str::to_string)
            .unwrap_or_else(|| "user:onyourwave".into());
        let json = self.post_json(
            "/rotor/session/new",
            serde_json::json!({
                "seeds": [station],
                "queue": [],
                "includeTracksInResponse": true,
            }),
        )?;
        Ok(Self::parse_wave_batch(json))
    }

    pub fn wave_session_tracks(&self, session_id: &str, queue: &[String]) -> Result<WaveBatch> {
        let json = self.post_json(
            &format!("/rotor/session/{}/tracks", session_id),
            serde_json::json!({ "queue": queue }),
        )?;
        Ok(Self::parse_wave_batch(json))
    }

    pub fn sync_stream_position(
        &self,
        track_id: &str,
        position_sec: f64,
        track_length_sec: f64,
        finished: bool,
    ) -> Result<()> {
        let timestamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        self.post_json(
            "/streams/progress/sync",
            serde_json::json!({
                "lastSyncTimestamp": timestamp,
                "trackStreams": [{
                    "trackId": track_id,
                    "positionSec": position_sec.floor(),
                    "trackLengthSec": track_length_sec.floor(),
                    "finished": finished,
                    "timestamp": timestamp,
                }],
            }),
        )?;
        Ok(())
    }

    pub fn wave_feedback(
        &self,
        session_id: &str,
        batch_id: Option<&str>,
        event_type: &str,
        track: Option<&Track>,
        total_played_seconds: Option<f64>,
        track_length_seconds: Option<f64>,
    ) -> Result<()> {
        let timestamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let mut event = serde_json::json!({
            "type": event_type,
            "timestamp": timestamp,
        });
        if let Some(track) = track {
            let track_id = if track.album_id.is_empty() {
                track.id.clone()
            } else {
                format!("{}:{}", track.id, track.album_id)
            };
            event["trackId"] = Value::String(track_id);
        }
        if let Some(seconds) = total_played_seconds {
            event["totalPlayedSeconds"] = serde_json::json!((seconds * 1000.0).round() / 1000.0);
        }
        if let Some(seconds) = track_length_seconds {
            event["trackLengthSeconds"] = serde_json::json!((seconds * 1000.0).round() / 1000.0);
        }
        let mut feedback = serde_json::json!({ "event": event });
        if let Some(batch_id) = batch_id.filter(|id| !id.is_empty()) {
            feedback["batchId"] = Value::String(batch_id.to_string());
        }
        self.post_json(
            &format!("/rotor/session/{}/feedback/", session_id),
            feedback,
        )?;
        Ok(())
    }
}

pub trait DeviceAuthTransport: Send {
    fn request_device_code(&mut self) -> Result<DeviceCode>;
    fn poll_device_token(&mut self, device_code: &str) -> Result<Option<String>>;
}

pub struct LiveDeviceAuthTransport;

impl DeviceAuthTransport for LiveDeviceAuthTransport {
    fn request_device_code(&mut self) -> Result<DeviceCode> {
        request_device_code()
    }

    fn poll_device_token(&mut self, device_code: &str) -> Result<Option<String>> {
        poll_device_token(device_code)
    }
}

struct ScriptedDeviceAuthTransport {
    request_calls: usize,
    poll_calls: usize,
    pending_polls: usize,
    fail_after_pending: bool,
}

impl ScriptedDeviceAuthTransport {
    fn new(mode: &str) -> Self {
        Self {
            request_calls: 0,
            poll_calls: 0,
            pending_polls: match mode {
                "fixture-success" => 5,
                "fixture-error" => 1,
                "fixture-expire" => usize::MAX,
                _ => 0,
            },
            fail_after_pending: mode == "fixture-error",
        }
    }
}

impl DeviceAuthTransport for ScriptedDeviceAuthTransport {
    fn request_device_code(&mut self) -> Result<DeviceCode> {
        self.request_calls += 1;
        Ok(DeviceCode {
            device_code: "local-device-fixture".into(),
            user_code: "LOCAL-TEST".into(),
            verification_url: "fixture://device-sign-in".into(),
            interval: 3,
            expires_in: 12,
        })
    }

    fn poll_device_token(&mut self, device_code: &str) -> Result<Option<String>> {
        if device_code != "local-device-fixture" {
            return Err(anyhow!("unexpected fixture device code"));
        }
        self.poll_calls += 1;
        if self.poll_calls <= self.pending_polls {
            return Ok(None);
        }
        if self.fail_after_pending {
            return Err(anyhow!("scripted local device-auth failure"));
        }
        Ok(Some("local-device-fixture-token".into()))
    }
}

pub fn device_auth_transport() -> Arc<Mutex<dyn DeviceAuthTransport>> {
    if fixture_mode_enabled() {
        if let Some(mode @ ("fixture-success" | "fixture-error" | "fixture-expire")) =
            std::env::var("YANDEXFAST_DEVICE_AUTH_TRANSPORT")
                .ok()
                .as_deref()
        {
            return Arc::new(Mutex::new(ScriptedDeviceAuthTransport::new(mode)));
        }
    }
    Arc::new(Mutex::new(LiveDeviceAuthTransport))
}

fn device_auth_http() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .context("device auth client build failed")
}

pub fn request_device_code() -> Result<DeviceCode> {
    let http = device_auth_http()?;
    let device_id = format!("yf{:08x}", rand::random::<u32>());
    let resp = http
        .post("https://oauth.yandex.ru/device/code")
        .form(&[
            ("client_id", OAUTH_CLIENT_ID),
            ("device_id", device_id.as_str()),
            ("device_name", "YandexFast"),
        ])
        .send()
        .context("device code request failed")?;
    let status = resp.status();
    let text = resp.text()?;
    let json: Value = serde_json::from_str(&text)?;
    if !status.is_success() {
        return Err(anyhow!(text));
    }
    Ok(DeviceCode {
        device_code: get_string(&json, "device_code"),
        user_code: get_string(&json, "user_code"),
        verification_url: get_string(&json, "verification_url")
            .or_if_empty(|| "https://ya.ru/device".into()),
        interval: get_u64(&json, "interval").max(3),
        expires_in: match get_u64(&json, "expires_in") {
            0 => 600,
            value => value,
        },
    })
}

pub fn poll_device_token(device_code: &str) -> Result<Option<String>> {
    let http = device_auth_http()?;
    let resp = http
        .post("https://oauth.yandex.ru/token")
        .form(&[
            ("grant_type", "device_code"),
            ("code", device_code),
            ("client_id", OAUTH_CLIENT_ID),
            ("client_secret", OAUTH_CLIENT_SECRET),
        ])
        .send()
        .context("token poll failed")?;
    let status = resp.status();
    let text = resp.text()?;
    let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status.is_success() {
        let token = get_string(&json, "access_token");
        return if token.is_empty() {
            Err(anyhow!("OAuth не вернул access_token"))
        } else {
            Ok(Some(token))
        };
    }
    let err = get_string(&json, "error");
    if err == "authorization_pending" || text.contains("authorization_pending") {
        Ok(None)
    } else if err == "slow_down" || text.contains("slow_down") {
        // RFC 8628: add five seconds to the polling interval.
        std::thread::sleep(std::time::Duration::from_secs(5));
        Ok(None)
    } else {
        Err(anyhow!("OAuth {}: {}", status, text))
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("yandexfast")
}

pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("yandexfast")
}

const MAX_TOKEN_BYTES: usize = 8 * 1024;

fn atomic_write_private(path: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    #[cfg(unix)]
    let options = {
        let mut options = OpenOptions::new();
        use atomic_write_file::unix::OpenOptionsExt as AtomicOpenOptionsExt;
        use std::os::unix::fs::OpenOptionsExt as StdOpenOptionsExt;
        AtomicOpenOptionsExt::preserve_mode(&mut options, false);
        StdOpenOptionsExt::mode(&mut options, 0o600);
        options
    };
    #[cfg(not(unix))]
    let options = OpenOptions::new();
    let mut file: AtomicWriteFile = options.open(path)?;
    file.write_all(bytes)?;
    file.flush()?;
    file.commit()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn load_token() -> Option<String> {
    if let Ok(t) = std::env::var("YANDEX_MUSIC_TOKEN") {
        if !t.trim().is_empty() {
            return Some(t.trim().to_string());
        }
    }
    let path = config_dir().join("token");
    let metadata = fs::symlink_metadata(&path).ok()?;
    if !metadata.file_type().is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return None;
        }
    }
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_TOKEN_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_TOKEN_BYTES {
        return None;
    }
    String::from_utf8(bytes)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn save_token(token: &str) -> Result<()> {
    let token = token.trim();
    if token.is_empty() {
        return Err(anyhow!("token is empty"));
    }
    if token.len() > MAX_TOKEN_BYTES {
        return Err(anyhow!(
            "token exceeds local storage safety limit ({len} > {MAX_TOKEN_BYTES} bytes)",
            len = token.len()
        ));
    }
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    }
    let path = dir.join("token");
    atomic_write_private(&path, token.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[cfg(unix)]
    #[test]
    fn token_atomic_write_starts_private_and_preserves_previous_on_drop() {
        let root =
            std::env::temp_dir().join(format!("yandexfast-token-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join("token");
        atomic_write_private(&path, b"stable").unwrap();
        {
            let mut file = AtomicWriteFile::open(&path).unwrap();
            file.write_all(b"partial").unwrap();
            file.flush().unwrap();
        }
        assert_eq!(fs::read(&path).unwrap(), b"stable");
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = fs::remove_dir_all(root);
    }

    struct FakeDeviceTransport {
        request_calls: usize,
        poll_calls: usize,
        pending_polls: usize,
    }

    impl DeviceAuthTransport for FakeDeviceTransport {
        fn request_device_code(&mut self) -> Result<DeviceCode> {
            self.request_calls += 1;
            Ok(DeviceCode {
                device_code: "local-device".into(),
                user_code: "LOCAL-1".into(),
                verification_url: "fixture://device".into(),
                interval: 3,
                expires_in: 30,
            })
        }

        fn poll_device_token(&mut self, device_code: &str) -> Result<Option<String>> {
            assert_eq!(device_code, "local-device");
            self.poll_calls += 1;
            if self.poll_calls <= self.pending_polls {
                Ok(None)
            } else {
                Ok(Some("local-fixture-token".into()))
            }
        }
    }

    #[test]
    fn injected_fake_device_transport_is_deterministic_and_local() {
        let mut fake = FakeDeviceTransport {
            request_calls: 0,
            poll_calls: 0,
            pending_polls: 2,
        };
        let code = fake.request_device_code().unwrap();
        assert_eq!(fake.request_calls, 1);
        assert_eq!(code.verification_url, "fixture://device");
        assert_eq!(fake.poll_device_token(&code.device_code).unwrap(), None);
        assert_eq!(fake.poll_device_token(&code.device_code).unwrap(), None);
        assert_eq!(
            fake.poll_device_token(&code.device_code).unwrap(),
            Some("local-fixture-token".into())
        );
        assert_eq!(fake.poll_calls, 3);
    }

    #[test]
    fn cover_url_expands_yandex_placeholder() {
        assert_eq!(
            cover_url("avatars.yandex.net/image/%%", "400x400"),
            "https://avatars.yandex.net/image/400x400"
        );
        assert_eq!(cover_url("", "400x400"), "");
    }

    #[test]
    fn wave_batch_parses_session_and_tracks() {
        let json = serde_json::json!({
            "result": {
                "radioSessionId": "session-1",
                "batchId": "batch-1",
                "sequence": [{
                    "track": {
                        "id": "42",
                        "realId": "42",
                        "title": "Song",
                        "durationMs": 123000,
                        "available": true,
                        "artists": [{"id": "7", "name": "Artist"}],
                        "albums": [{"id": "9", "title": "Album"}],
                        "coverUri": "avatars.yandex.net/image/%%"
                    }
                }]
            }
        });
        let batch = YandexClient::parse_wave_batch(json);
        assert_eq!(batch.session_id, "session-1");
        assert_eq!(batch.batch_id, "batch-1");
        assert_eq!(batch.tracks.len(), 1);
        assert_eq!(batch.tracks[0].id, "42");
        assert_eq!(batch.tracks[0].album_id, "9");
    }

    #[test]
    fn podcast_and_audiobook_types_are_preserved() {
        let episode = parse_track(&serde_json::json!({
            "id": "100",
            "title": "Chapter 1",
            "type": "audiobook",
            "rememberPosition": true,
            "durationMs": 1200000,
            "available": true,
            "albums": [{"id": "200", "title": "Book"}]
        }));
        assert_eq!(episode.content_type, "audiobook");
        assert!(episode.remember_position);

        let episode = parse_track(&serde_json::json!({
            "id": "101",
            "title": "Episode 1",
            "type": "podcast-episode"
        }));
        assert_eq!(episode.content_type, "podcast");

        let album = parse_album(&serde_json::json!({
            "id": "200",
            "title": "Book",
            "type": "audiobook",
            "trackCount": 12
        }));
        assert_eq!(album.content_type, "audiobook");
    }

    #[test]
    fn track_cover_falls_back_to_first_album_cover() {
        let track = parse_track(&serde_json::json!({
            "id": "42",
            "title": "Song",
            "albums": [{
                "id": "9",
                "title": "Album",
                "coverUri": "avatars.yandex.net/album/%%"
            }]
        }));
        assert_eq!(track.cover_uri, "avatars.yandex.net/album/%%");
    }

    #[test]
    fn lyrics_info_counts_as_available_even_when_legacy_flag_is_false() {
        let track = parse_track(&serde_json::json!({
            "id": "157620572",
            "title": "Song",
            "lyricsAvailable": false,
            "lyricsInfo": {
                "hasAvailableSyncLyrics": true,
                "hasAvailableTextLyrics": true
            }
        }));
        assert!(track.lyrics_available);
    }

    #[test]
    fn html_entities_decode_in_playlist_descriptions() {
        assert_eq!(
            decode_html_entities("Только новинки, подбор&#8212;ка &amp; важное"),
            "Только новинки, подбор—ка & важное"
        );
        assert_eq!(decode_html_entities("&#x2014; &mdash; &#8230;"), "— — …");
    }

    #[test]
    fn nonmusic_mixes_grid_parses_canonical_items() {
        let mut block = NonMusicBlock::default();
        fill_nonmusic_block(
            &mut block,
            &serde_json::json!({
                "items": [{
                    "data": {
                        "id": "humor",
                        "title": "Юмор",
                        "weblink": "/tag/humor",
                        "covers": [{
                            "uri": "avatars.yandex.net/mix/%%",
                            "color": "#123456"
                        }]
                    }
                }]
            }),
        );
        assert_eq!(block.mixes.len(), 1);
        assert_eq!(block.mixes[0].id, "humor");
        assert_eq!(block.mixes[0].title, "Юмор");
        assert_eq!(block.mixes[0].weblink, "/tag/humor");
        assert_eq!(block.mixes[0].cover_uri, "avatars.yandex.net/mix/%%");
        assert_eq!(block.mixes[0].color, "#123456");
    }

    #[test]
    fn mixes_page_parses_string_cover_collage() {
        let mut block = NonMusicBlock::default();
        fill_nonmusic_block(
            &mut block,
            &serde_json::json!({
                "items": [{
                    "type": "mix",
                    "data": {
                        "id": "activities",
                        "title": "Занятия",
                        "action": { "weblink": "/landing/music_activities" },
                        "style": { "imagesLayoutType": "STACK" },
                        "covers": [
                            "avatars.yandex.net/mix-one/%%",
                            "avatars.yandex.net/mix-two/%%",
                            "avatars.yandex.net/mix-three/%%"
                        ]
                    }
                }]
            }),
        );
        assert_eq!(block.mixes.len(), 1);
        assert_eq!(block.mixes[0].weblink, "/landing/music_activities");
        assert_eq!(block.mixes[0].cover_uris.len(), 3);
        assert_eq!(block.mixes[0].images_layout_type, "STACK");
    }

    #[test]
    fn nonmusic_entities_keep_full_official_page_size() {
        let items: Vec<_> = (0..50)
            .map(|index| {
                serde_json::json!({
                    "type": "non_music_album_item",
                    "data": {
                        "album": {
                            "id": index + 1,
                            "title": format!("Книга {index}"),
                            "type": "audiobook",
                            "coverUri": "avatars.yandex.net/album/%%"
                        }
                    }
                })
            })
            .collect();
        let mut block = NonMusicBlock::default();
        fill_nonmusic_block(&mut block, &serde_json::json!({ "items": items }));
        assert_eq!(block.albums.len(), 50);
    }

    #[test]
    fn nonmusic_entities_parse_liked_playlist_items() {
        let mut block = NonMusicBlock::default();
        fill_nonmusic_block(
            &mut block,
            &serde_json::json!({
                "items": [{
                    "type": "liked_playlist_item",
                    "data": {
                        "playlist": {
                            "uid": 970829816,
                            "kind": 1019,
                            "title": "Подкасты: громкие новинки",
                            "cover": {"uri": "avatars.yandex.net/playlist/%%"}
                        },
                        "likesCount": 29213,
                        "trackCount": 55
                    }
                }]
            }),
        );
        assert_eq!(block.playlists.len(), 1);
        assert_eq!(block.playlists[0].uid, 970829816);
        assert_eq!(block.playlists[0].kind, 1019);
        assert_eq!(block.playlists[0].track_count, 55);
        assert_eq!(block.playlists[0].likes_count, 29213);
    }

    #[test]
    fn continue_listen_parses_canonical_landing_payload() {
        let data = parse_continue_listen(&serde_json::json!({
            "bookshelf": {
                "title": "Полка",
                "bookCount": 3,
                "podcastCount": 2,
                "covers": [
                    {"uri": "avatars.yandex.net/book/%%", "color": "#111111"},
                    {"uri": "avatars.yandex.net/podcast/%%", "color": "#222222"}
                ]
            },
            "newEpisodes": {
                "title": "Новые эпизоды",
                "trackCount": 7,
                "covers": [{"uri": "avatars.yandex.net/new/%%", "color": "#333333"}]
            },
            "lastPlayed": {
                "type": "audiobook",
                "data": {
                    "durationTotal": 3600.0,
                    "durationLeft": 1200.0,
                    "track": {
                        "id": "10",
                        "title": "Глава 4",
                        "type": "audiobook",
                        "durationMs": 600000,
                        "coverUri": "avatars.yandex.net/track/%%",
                        "streamProgress": {"endPositionSec": 120.0, "everFinished": false},
                        "albums": [{"id": "20", "title": "Книга"}]
                    },
                    "album": {
                        "id": "20",
                        "title": "Книга",
                        "type": "audiobook",
                        "coverUri": "avatars.yandex.net/album/%%",
                        "averageColor": "#445566"
                    }
                }
            }
        }))
        .expect("continue listen payload");
        assert_eq!(data.bookshelf.title, "Полка");
        assert_eq!(data.bookshelf.covers.len(), 2);
        assert_eq!(data.new_episodes.track_count, 7);
        let last = data.last_played.expect("last played");
        assert_eq!(last.track.id, "10");
        assert_eq!(
            last.album.as_ref().map(|album| album.title.as_str()),
            Some("Книга")
        );
        assert_eq!(last.album_duration_sec, 3600.0);
        assert_eq!(last.album_duration_left_sec, 1200.0);
    }

    #[test]
    fn home_editorial_compilation_preserves_entity_order() {
        let mut block = HomeLandingBlock {
            block_type: "EDITORIAL_COMPILATION".into(),
            ..HomeLandingBlock::default()
        };
        YandexClient::home_block_from_skeleton(&serde_json::json!({
            "id": "x", "type": "EDITORIAL_COMPILATION", "data": {"source": {"uri": "/x"}}
        }));
        YandexClient::fill_home_block(
            &mut block,
            &serde_json::json!({
                "items": [
                    {"type": "liked_playlist_item", "data": {"playlist": {"uid": 1, "kind": 2, "title": "Плейлист"}}},
                    {"type": "album_item", "data": {"album": {"id": 3, "title": "Альбом"}}}
                ]
            }),
        );
        assert!(matches!(
            block.entities.first(),
            Some(HomeLandingEntity::Playlist(_))
        ));
        assert!(matches!(
            block.entities.get(1),
            Some(HomeLandingEntity::Album(_))
        ));
    }

    #[test]
    fn home_open_playlist_and_chart_payloads_parse_tracks() {
        let mut open = HomeLandingBlock {
            block_type: "OPEN_PLAYLIST".into(),
            ..HomeLandingBlock::default()
        };
        YandexClient::fill_home_block(
            &mut open,
            &serde_json::json!({
                "playlist": {"uid": 10, "kind": 20, "title": "Громкие новинки", "cover": {"uri": "avatars.yandex.net/p/%%"}},
                "tracks": [{"id": "1", "title": "Трек", "durationMs": 1000, "albums": [{"id": "2"}]}]
            }),
        );
        assert_eq!(
            open.playlist.as_ref().map(|playlist| playlist.kind),
            Some(20)
        );
        assert_eq!(open.tracks.len(), 1);

        let mut chart = HomeLandingBlock {
            block_type: "CHART_TRACKS".into(),
            ..HomeLandingBlock::default()
        };
        YandexClient::fill_home_block(
            &mut chart,
            &serde_json::json!({
                "chart": {
                    "uid": 10, "kind": 30, "title": "Чарт",
                    "tracks": [{"track": {"id": "1", "title": "Чартовый", "durationMs": 1000}}]
                }
            }),
        );
        assert_eq!(
            chart.playlist.as_ref().map(|playlist| playlist.kind),
            Some(30)
        );
        assert_eq!(chart.tracks[0].title, "Чартовый");
    }

    #[test]
    fn home_concerts_parse_poster_and_metadata() {
        let mut block = HomeLandingBlock {
            block_type: "CONCERTS_TOP".into(),
            ..HomeLandingBlock::default()
        };
        YandexClient::fill_home_block(
            &mut block,
            &serde_json::json!({
                "concerts": [{
                    "id": "c1", "concertTitle": "Macan", "city": "Москва",
                    "place": "Арена", "datetime": "2026-12-27T20:00:00+03:00",
                    "cover": {"uri": "https://avatars.mds.yandex.net/get-afishanew/1/x/orig", "color": "#222222"},
                    "contentRating": "16+", "rank": 1, "eventInfo": {"type": "concert"}
                }]
            }),
        );
        assert_eq!(block.concerts.len(), 1);
        assert!(block.concerts[0].cover_uri.ends_with("/orig"));
        assert_eq!(block.concerts[0].event_type, "concert");
    }

    #[test]
    fn file_info_signature_is_unpadded_base64() {
        let (ts, sign) = file_info_sign("123", "hq", &["mp3"], "raw");
        assert!(ts > 0);
        assert!(!sign.ends_with('='));
        assert!(sign.len() >= 43);
    }

    #[test]
    fn content_range_validation_requires_exact_requested_start() {
        assert_eq!(
            parse_validated_content_range(Some("bytes 100-199/1000"), 100)
                .unwrap()
                .length,
            100
        );
        assert!(parse_validated_content_range(Some("bytes 99-199/1000"), 100).is_err());
        assert!(parse_validated_content_range(None, 100).is_err());
        assert!(parse_validated_content_range(Some("bytes 100-99/1000"), 100).is_err());
        assert!(parse_validated_content_range(Some("bytes 100-1000/1000"), 100).is_err());
        assert!(parse_validated_content_range(Some("bytes 0-18446744073709551615/*"), 0).is_err());
    }

    fn serve_once_with_length(
        status_line: &'static str,
        headers: &'static str,
        body: &'static [u8],
        content_length: Option<usize>,
    ) -> String {
        use std::io::Write;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0_u8; 4096];
            let _ = std::io::Read::read(&mut stream, &mut buf);
            let length_header = content_length
                .map(|length| format!("content-length: {length}\r\n"))
                .unwrap_or_default();
            let response = format!(
                "HTTP/1.1 {status_line}\r\n{headers}{length_header}connection: close\r\n\r\n"
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        });
        base
    }

    fn serve_once(status_line: &'static str, headers: &'static str, body: &'static [u8]) -> String {
        serve_once_with_length(status_line, headers, body, Some(body.len()))
    }

    #[test]
    fn range_endpoint_rejects_wrong_206_200_and_416() {
        let wrong = serve_once(
            "206 Partial Content",
            "content-range: bytes 0-9/100\r\n",
            b"0123456789",
        );
        let client = YandexClient::new("synthetic");
        let err = client
            .open_stream_range(&wrong, 10, Some(100))
            .err()
            .expect("wrong content-range start must be rejected");
        assert!(
            err.to_string().contains("Range mismatch")
                || err.to_string().contains("HTTP Range mismatch")
        );

        let full = serve_once("200 OK", "", b"0123456789");
        assert!(client.open_stream_range(&full, 10, Some(100)).is_err());
        let unsatisfiable = serve_once("416 Range Not Satisfiable", "", b"");
        assert!(client
            .open_stream_range(&unsatisfiable, 10, Some(100))
            .is_err());
    }

    #[test]
    fn range_endpoint_validates_total_content_length_and_body_completeness() {
        let client = YandexClient::new("synthetic");

        let length_mismatch = serve_once_with_length(
            "206 Partial Content",
            "content-range: bytes 10-19/100\r\n",
            b"012345678",
            Some(9),
        );
        let err = client
            .open_stream_range(&length_mismatch, 10, Some(100))
            .err()
            .expect("Content-Length smaller than Content-Range must be rejected");
        assert!(err.to_string().contains("Content-Length mismatch"));

        let wrong_total = serve_once(
            "206 Partial Content",
            "content-range: bytes 10-19/99\r\n",
            b"0123456789",
        );
        let err = client
            .open_stream_range(&wrong_total, 10, Some(100))
            .err()
            .expect("known total mismatch must be rejected");
        assert!(err.to_string().contains("Range total mismatch"));

        let short_body = serve_once_with_length(
            "206 Partial Content",
            "content-range: bytes 10-19/100\r\n",
            b"012345678",
            None,
        );
        let mut response = client
            .open_stream_range(&short_body, 10, Some(100))
            .expect("headers alone describe a valid range");
        let mut body = Vec::new();
        let err = response
            .read_to_end(&mut body)
            .expect_err("short 206 body must become an explicit EOF error");
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);

        let exact = serve_once(
            "206 Partial Content",
            "content-range: bytes 10-19/100\r\n",
            b"0123456789",
        );
        let mut response = client
            .open_stream_range(&exact, 10, Some(100))
            .expect("exact synthetic range must be accepted");
        let mut body = Vec::new();
        response.read_to_end(&mut body).unwrap();
        assert_eq!(body, b"0123456789");
    }
    #[test]
    fn canonical_home_keeps_chart_tracks() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        let _serial = test_api_base_lock();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().take(3) {
                let mut stream = stream.unwrap();
                let mut buf = [0_u8; 8192];
                let read = stream.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..read]);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let body = if path.starts_with("/landing/skeleton/main/tabs") {
                    r#"{"tabs":[{"title":"Synthetic tab","subtitle":"","covers":[]}]}"#
                } else if path.starts_with("/landing/skeleton/main") {
                    r#"{"blocks":[{"type":"TABS","data":{"selectedTabIndex":0,"tabs":[{"title":"Synthetic tab","blocks":[]}]}}]}"#
                } else if path.starts_with("/landing3/chart") {
                    r#"{"result":{"chart":{"tracks":[{"track":{"id":"1","realId":"1","title":"Synthetic chart tone","durationMs":1000,"available":true,"artists":[],"albums":[]}}]}}}"#
                } else {
                    r#"{}"#
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(response.as_bytes()).unwrap();
            }
        });

        set_test_api_base(Some(base));
        let home = YandexClient::new("synthetic")
            .home()
            .expect("synthetic canonical home");
        set_test_api_base(None);
        assert!(home.landing.is_some());
        assert_eq!(home.chart.len(), 1);
        assert_eq!(home.chart[0].id, "1");
    }
    #[test]
    fn api_url_rejects_origin_escape_and_absolute_urls() {
        let _guard = test_api_base_lock();
        set_test_api_base(Some("https://api.example.test".into()));
        let url = api_url("/tracks/1?x=1").expect("relative path");
        assert_eq!(url.as_str(), "https://api.example.test/tracks/1?x=1");
        assert!(api_url("@evil.example/tracks/1").is_err());
        assert!(api_url("https://evil.example/tracks/1").is_err());
        assert!(api_url("//evil.example/tracks/1").is_err());
        set_test_api_base(None);
    }

    #[test]
    fn bounded_reader_and_remote_url_policy_reject_oversize_and_insecure() {
        let ok = read_limited_bytes(Cursor::new(vec![1_u8; 8]), Some(8), 8).unwrap();
        assert_eq!(ok.len(), 8);
        assert!(read_limited_bytes(Cursor::new(vec![1_u8; 9]), None, 8).is_err());
        assert!(read_limited_bytes(Cursor::new(vec![1_u8; 9]), Some(9), 8).is_err());
        assert!(validate_remote_url("https://avatars.yandex.net/x").is_ok());
        assert!(validate_remote_url("http://cdn.example/x").is_err());
        assert!(validate_remote_url("file:///etc/passwd").is_err());
        assert!(validate_remote_url("http://127.0.0.1:8080/x").is_ok());
    }

    #[test]
    fn loopback_api_override_requires_fixture_and_loopback_host() {
        assert_eq!(
            validated_loopback_api_base(true, Some("http://127.0.0.1:43210/")),
            Some("http://127.0.0.1:43210".to_string())
        );
        assert_eq!(
            validated_loopback_api_base(true, Some("http://localhost:43210")),
            Some("http://localhost:43210".to_string())
        );
        assert!(validated_loopback_api_base(false, Some("http://127.0.0.1:43210")).is_none());
        assert!(validated_loopback_api_base(true, Some("https://example.invalid")).is_none());
        assert!(
            validated_loopback_api_base(true, Some("http://localhost:80@evil.example")).is_none()
        );
        assert!(validated_loopback_api_base(true, None).is_none());
    }

    #[test]
    fn lrclib_override_requires_loopback_fixture_mode() {
        let _serial = test_api_base_lock();
        let base = "http://127.0.0.1:43210/lrclib";
        assert_eq!(
            validated_loopback_lrclib_base(Some(base)),
            None,
            "fixture override must be ignored outside fixture mode"
        );
        std::env::set_var("YANDEXFAST_TEST_QUEUE_FIXTURE", "fixture");
        assert_eq!(
            validated_loopback_lrclib_base(Some(base)),
            Some(base.to_string())
        );
        assert_eq!(
            validated_loopback_lrclib_base(Some("https://evil.example")),
            None
        );
        assert_eq!(
            validated_loopback_lrclib_base(Some("http://localhost@evil.example:80/lrclib")),
            None
        );
        assert_eq!(
            validated_loopback_lrclib_base(Some("http://127.0.0.1:43210/other")),
            None
        );
        std::env::remove_var("YANDEXFAST_TEST_QUEUE_FIXTURE");
    }

    #[test]
    fn local_cover_reader_rejects_oversized_or_non_file_paths() {
        let root = std::env::temp_dir().join(format!(
            "yandexfast-cover-limit-test-{}-{}",
            std::process::id(),
            unix_ts()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let file = root.join("big.bin");
        fs::write(&file, vec![b'x'; 64]).unwrap();
        assert!(read_limited_local_file(&file, 32).is_err());
        assert!(read_limited_local_file(&root, 1024).is_err());
        assert_eq!(read_limited_local_file(&file, 64).unwrap().len(), 64);
        let _ = fs::remove_dir_all(root);
    }
}
