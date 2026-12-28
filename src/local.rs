//! Локальные данные клиента: история прослушивания, статистика, закладки и недавние поиски.
//!
//! Это не попытка воспроизвести закрытую серверную статистику Яндекса: всё считается
//! только локально на устройстве и хранится в ~/.config/yandexfast.

use crate::api::{config_dir, Track};
use atomic_write_file::{AtomicWriteFile, OpenOptions};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use unicode_normalization::UnicodeNormalization;

const STORE_SCHEMA_VERSION: u32 = 1;
const MAX_STORE_BYTES: usize = 2 * 1024 * 1024;
const HISTORY_LIMIT: usize = 300;
const POSITIONS_LIMIT: usize = 500;
const BOOKMARK_TRACK_LIMIT: usize = 500;
const BOOKMARKS_PER_TRACK: usize = 12;
const RECENT_SEARCH_LIMIT: usize = 12;
const MAX_SEARCH_CHARS: usize = 200;
const MAX_POSITION_SECONDS: f64 = 14.0 * 24.0 * 60.0 * 60.0;
const STATS_MAP_LIMIT: usize = 2_000;
const STATS_DAY_LIMIT: usize = 1_096;
const LEGACY_MIGRATION_OWNER_FILE: &str = "legacy-account-migration.json";
const LEGACY_STORE_FILES: [&str; 5] = [
    "history.json",
    "stats.json",
    "recent-searches.json",
    "positions.json",
    "bookmarks.json",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub track: Track,
    pub played_at: u64,
    pub position: f64,
    pub completed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AccountActivity {
    pub history: Vec<HistoryEntry>,
    pub stats: ListeningStats,
    pub recent_searches: Vec<String>,
    pub playback_positions: HashMap<String, f64>,
    pub bookmarks: HashMap<String, Vec<f64>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LegacyAccountOwner {
    owner_uid: u64,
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
        if !seconds.is_finite() {
            return;
        }
        let seconds = seconds.clamp(0.0, MAX_POSITION_SECONDS).round() as u64;
        if seconds > 0 {
            self.total_seconds = self.total_seconds.saturating_add(seconds);
            let day = chrono::Local::now().format("%Y-%m-%d").to_string();
            let day_seconds = self.seconds_by_day.entry(day).or_default();
            *day_seconds = day_seconds.saturating_add(seconds);
            let track_seconds = self.seconds_by_track.entry(media_key(track)).or_default();
            *track_seconds = track_seconds.saturating_add(seconds);
            for artist in &track.artists {
                let artist_seconds = self.seconds_by_artist.entry(artist.clone()).or_default();
                *artist_seconds = artist_seconds.saturating_add(seconds);
            }
        }
        if completed {
            self.completed_plays = self.completed_plays.saturating_add(1);
            let plays = self.plays_by_track.entry(media_key(track)).or_default();
            *plays = plays.saturating_add(1);
        }
        if skipped {
            self.skips = self.skips.saturating_add(1);
        }
    }
}

#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    Serialize(String),
    Oversize {
        path: PathBuf,
        bytes: usize,
        max: usize,
    },
    UnsupportedSchema {
        path: PathBuf,
        schema: u32,
    },
    InvalidInput(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::Serialize(err) => write!(f, "JSON serialization failed: {err}"),
            Self::Oversize { path, bytes, max } => write!(
                f,
                "{} is too large for bounded local storage ({bytes} > {max} bytes)",
                path.display()
            ),
            Self::UnsupportedSchema { path, schema } => write!(
                f,
                "{} uses newer unsupported local storage schema {schema}",
                path.display()
            ),
            Self::InvalidInput(message) => write!(f, "invalid local storage input: {message}"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for StoreError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialize(value.to_string())
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

thread_local! {
    static LOAD_NOTICES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn record_load_notice(name: &str, message: String) {
    LOAD_NOTICES.with(|notices| notices.borrow_mut().push(format!("{name}: {message}")));
}

pub fn take_load_notices() -> Vec<String> {
    LOAD_NOTICES.with(|notices| std::mem::take(&mut *notices.borrow_mut()))
}

#[derive(Debug)]
struct LoadReport<T> {
    value: T,
    status: LoadStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadStatus {
    Missing,
    Loaded,
    MigratedLegacy,
    RecoveredInvalid,
    UnsupportedSchema,
}

#[derive(Serialize)]
struct StoreEnvelopeRef<'a, T: Serialize> {
    schema: u32,
    data: &'a T,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn data_path_in(root: &Path, name: &str) -> PathBuf {
    root.join(name)
}

fn ensure_private_dir(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub fn account_root(uid: u64) -> PathBuf {
    account_root_in(&config_dir(), uid)
}

fn account_root_in(root: &Path, uid: u64) -> PathBuf {
    root.join("accounts").join(format!("account-{uid}"))
}

fn read_legacy_owner_in(root: &Path) -> StoreResult<Option<u64>> {
    let path = data_path_in(root, LEGACY_MIGRATION_OWNER_FILE);
    match read_limited(&path, MAX_STORE_BYTES) {
        Ok(bytes) => {
            let (owner, _) = parse_store::<LegacyAccountOwner>(&path, &bytes)?;
            Ok(Some(owner.owner_uid))
        }
        Err(StoreError::Io(err)) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

fn ensure_legacy_owner_in(root: &Path, uid: u64) -> StoreResult<bool> {
    if let Some(owner) = read_legacy_owner_in(root)? {
        return Ok(owner == uid);
    }
    save_json_in(
        root,
        LEGACY_MIGRATION_OWNER_FILE,
        &LegacyAccountOwner { owner_uid: uid },
    )?;
    Ok(true)
}

/// Copy pre-namespace root stores into the first account that logs in.
/// Originals are intentionally retained untouched (private `0700` config dir)
/// and the ownership marker prevents another account from ever claiming them.
fn migrate_legacy_stores_in(root: &Path, uid: u64) {
    let has_legacy = LEGACY_STORE_FILES.iter().any(|name| {
        fs::symlink_metadata(data_path_in(root, name))
            .map(|metadata| metadata.file_type().is_file())
            .unwrap_or(false)
    });
    if !has_legacy {
        return;
    }
    match ensure_legacy_owner_in(root, uid) {
        Ok(true) => {}
        Ok(false) => return,
        Err(err) => {
            record_load_notice(
                "legacy account migration",
                format!(
                    "could not claim legacy stores ({err}); originals retained untouched and not loaded"
                ),
            );
            return;
        }
    }
    let account = account_root_in(root, uid);
    if let Err(err) = ensure_private_dir(&account) {
        record_load_notice(
            "legacy account migration",
            format!("could not prepare account directory ({err}); originals retained untouched"),
        );
        return;
    }
    for name in LEGACY_STORE_FILES {
        let source = data_path_in(root, name);
        let destination = data_path_in(&account, name);
        if !source.is_file() || destination.exists() {
            continue;
        }
        match read_limited(&source, MAX_STORE_BYTES) {
            Ok(bytes) => {
                if let Err(err) = atomic_write_private(&destination, &bytes) {
                    record_load_notice(
                        "legacy account migration",
                        format!("{name}: copy failed ({err}); original retained untouched"),
                    );
                }
            }
            Err(err) => record_load_notice(
                "legacy account migration",
                format!("{name}: skipped ({err}); original retained untouched"),
            ),
        }
    }
}

pub fn load_account_activity(uid: u64) -> AccountActivity {
    load_account_activity_in(&config_dir(), uid)
}

fn load_account_activity_in(root: &Path, uid: u64) -> AccountActivity {
    migrate_legacy_stores_in(root, uid);
    let account = account_root_in(root, uid);
    let _ = ensure_private_dir(&account);
    AccountActivity {
        history: load_history_in(&account),
        stats: load_stats_in(&account),
        recent_searches: load_recent_searches_in(&account),
        playback_positions: load_playback_positions_in(&account),
        bookmarks: load_bookmarks_in(&account),
    }
}

fn read_limited(path: &Path, max_bytes: usize) -> StoreResult<Vec<u8>> {
    let file = fs::File::open(path)?;
    let mut limited = file.take(max_bytes as u64 + 1);
    let mut bytes = Vec::with_capacity(max_bytes.min(64 * 1024));
    limited.read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(StoreError::Oversize {
            path: path.to_path_buf(),
            bytes: bytes.len(),
            max: max_bytes,
        });
    }
    Ok(bytes)
}

fn backup_invalid_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let backup = path.with_file_name(format!(
        "{}.corrupt",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("local-store")
    ));
    let _ = fs::remove_file(&backup);
    if fs::hard_link(path, &backup).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&backup, fs::Permissions::from_mode(0o600));
        }
        return true;
    }
    // Fallback for filesystems without hard links. Refuse to claim preservation if
    // the bounded copy cannot complete; an oversized backup must not be truncated.
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let Ok(input) = fs::File::open(path) else {
        return false;
    };
    let Ok(mut output) = options.open(&backup) else {
        return false;
    };
    let mut limited = input.take(MAX_STORE_BYTES as u64 + 1);
    let Ok(copied) = io::copy(&mut limited, &mut output) else {
        let _ = fs::remove_file(&backup);
        return false;
    };
    if copied > MAX_STORE_BYTES as u64 {
        let _ = fs::remove_file(&backup);
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&backup, fs::Permissions::from_mode(0o600));
    }
    true
}

fn parse_store<T>(path: &Path, bytes: &[u8]) -> StoreResult<(T, bool)>
where
    T: for<'de> Deserialize<'de>,
{
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    if let Some(schema_value) = value.get("schema") {
        let Some(schema) = schema_value.as_u64() else {
            return Err(StoreError::InvalidInput(format!(
                "{} has non-numeric schema",
                path.display()
            )));
        };
        if schema > u64::from(STORE_SCHEMA_VERSION) {
            return Err(StoreError::UnsupportedSchema {
                path: path.to_path_buf(),
                schema: schema as u32,
            });
        }
        let data = value.get("data").cloned().ok_or_else(|| {
            StoreError::InvalidInput(format!("{} schema envelope has no data", path.display()))
        })?;
        // Schema 0 is the migration representation of the original unversioned files.
        // Schema 1 is the current typed payload; both deserialize through the same shape.
        return serde_json::from_value(data)
            .map(|value| (value, schema == 0))
            .map_err(StoreError::from);
    }
    serde_json::from_value(value)
        .map(|value| (value, true))
        .map_err(StoreError::from)
}

fn load_json_report_in<T>(root: &Path, name: &str) -> LoadReport<T>
where
    T: for<'de> Deserialize<'de> + Default,
{
    let path = data_path_in(root, name);
    let bytes = match read_limited(&path, MAX_STORE_BYTES) {
        Ok(bytes) => bytes,
        Err(StoreError::Io(err)) if err.kind() == io::ErrorKind::NotFound => {
            return LoadReport {
                value: T::default(),
                status: LoadStatus::Missing,
            };
        }
        Err(err) => {
            let backup_ok = backup_invalid_file(&path);
            record_load_notice(
                name,
                if backup_ok {
                    format!(
                        "unreadable or over the safety limit ({err}); original preserved as .corrupt, journal restarted empty"
                    )
                } else {
                    format!(
                        "unreadable or over the safety limit ({err}); backup failed, journal restarted empty"
                    )
                },
            );
            return LoadReport {
                value: T::default(),
                status: LoadStatus::RecoveredInvalid,
            };
        }
    };
    match parse_store::<T>(&path, &bytes) {
        Ok((value, migrated)) => LoadReport {
            value,
            status: if migrated {
                LoadStatus::MigratedLegacy
            } else {
                LoadStatus::Loaded
            },
        },
        Err(StoreError::UnsupportedSchema { schema, .. }) => {
            let backup_ok = backup_invalid_file(&path);
            record_load_notice(
                name,
                if backup_ok {
                    format!(
                        "uses newer schema {schema}; original preserved untouched, journal restarted empty"
                    )
                } else {
                    format!(
                        "uses newer schema {schema}; backup failed but writes are refused, journal restarted empty"
                    )
                },
            );
            LoadReport {
                value: T::default(),
                status: LoadStatus::UnsupportedSchema,
            }
        }
        Err(err) => {
            let backup_ok = backup_invalid_file(&path);
            record_load_notice(
                name,
                if backup_ok {
                    format!(
                        "corrupt or truncated ({err}); original preserved as .corrupt, journal restarted empty"
                    )
                } else {
                    format!("corrupt or truncated ({err}); backup failed, journal restarted empty")
                },
            );
            LoadReport {
                value: T::default(),
                status: LoadStatus::RecoveredInvalid,
            }
        }
    }
}

fn newer_schema_error(path: &Path) -> Option<StoreError> {
    let bytes = match read_limited(path, MAX_STORE_BYTES) {
        Ok(bytes) => bytes,
        Err(StoreError::Io(err)) if err.kind() == io::ErrorKind::NotFound => return None,
        Err(err) => return Some(err),
    };
    // Invalid JSON is handled by the load/recovery path; valid envelopes with a
    // newer schema or an unreadable/oversized file must fail closed.
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return None;
    };
    let schema = value.get("schema")?.as_u64()?;
    (schema > u64::from(STORE_SCHEMA_VERSION)).then(|| StoreError::UnsupportedSchema {
        path: path.to_path_buf(),
        schema: schema as u32,
    })
}

fn atomic_write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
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

pub(crate) fn save_json_in<T: Serialize>(root: &Path, name: &str, value: &T) -> StoreResult<()> {
    ensure_private_dir(root)?;
    let path = data_path_in(root, name);
    if let Some(error) = newer_schema_error(&path) {
        return Err(error);
    }
    let envelope = StoreEnvelopeRef {
        schema: STORE_SCHEMA_VERSION,
        data: value,
    };
    let bytes = serde_json::to_vec_pretty(&envelope)?;
    if bytes.len() > MAX_STORE_BYTES {
        return Err(StoreError::Oversize {
            path,
            bytes: bytes.len(),
            max: MAX_STORE_BYTES,
        });
    }
    atomic_write_private(&path, &bytes)?;
    Ok(())
}

pub(crate) fn load_json_in<T>(root: &Path, name: &str) -> T
where
    T: for<'de> Deserialize<'de> + Default,
{
    let report = load_json_report_in(root, name);
    let _ = report.status;
    report.value
}

pub(crate) fn load_json<T>(name: &str) -> T
where
    T: for<'de> Deserialize<'de> + Default,
{
    load_json_in(&config_dir(), name)
}

pub(crate) fn save_json<T: Serialize>(name: &str, value: &T) -> StoreResult<()> {
    save_json_in(&config_dir(), name, value)
}

pub fn media_key(track: &Track) -> String {
    let kind = if track.remember_position
        || matches!(track.content_type.as_str(), "podcast" | "audiobook")
    {
        "longform"
    } else {
        "music"
    };
    format!("{kind}:{}", track.id)
}

fn sanitize_position(position: f64, duration_ms: u64) -> Option<f64> {
    if !position.is_finite() {
        return None;
    }
    let duration_limit = if duration_ms > 0 {
        duration_ms as f64 / 1000.0 + 2.0
    } else {
        MAX_POSITION_SECONDS
    };
    Some(position.clamp(0.0, duration_limit.min(MAX_POSITION_SECONDS)))
}

fn sanitize_history(entries: &mut Vec<HistoryEntry>) {
    let mut seen = HashSet::new();
    entries.retain_mut(|entry| {
        if entry.track.id.is_empty() {
            return false;
        }
        let Some(position) = sanitize_position(entry.position, entry.track.duration_ms) else {
            return false;
        };
        entry.position = position;
        seen.insert(media_key(&entry.track))
    });
    entries.truncate(HISTORY_LIMIT);
}

fn load_history_in(root: &Path) -> Vec<HistoryEntry> {
    let mut history: Vec<HistoryEntry> = load_json_in(root, "history.json");
    sanitize_history(&mut history);
    history
}

pub fn push_history_for_account(
    uid: u64,
    history: &mut Vec<HistoryEntry>,
    track: &Track,
    position: f64,
    completed: bool,
) -> StoreResult<()> {
    push_history_in(&account_root(uid), history, track, position, completed)
}

fn push_history_in(
    root: &Path,
    history: &mut Vec<HistoryEntry>,
    track: &Track,
    position: f64,
    completed: bool,
) -> StoreResult<()> {
    if track.id.is_empty() {
        return Ok(());
    }
    let Some(position) = sanitize_position(position, track.duration_ms) else {
        return Err(StoreError::InvalidInput(
            "history position must be finite".into(),
        ));
    };
    let key = media_key(track);
    history.retain(|entry| media_key(&entry.track) != key);
    history.insert(
        0,
        HistoryEntry {
            track: track.clone(),
            played_at: now_unix(),
            position,
            completed,
        },
    );
    sanitize_history(history);
    save_json_in(root, "history.json", history)
}

fn cap_u64_map(map: &mut HashMap<String, u64>, limit: usize) {
    if map.len() <= limit {
        return;
    }
    let mut entries: Vec<(String, u64)> = map.drain().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries.truncate(limit);
    map.extend(entries);
}

fn sanitize_stats(stats: &mut ListeningStats) {
    cap_u64_map(&mut stats.seconds_by_artist, STATS_MAP_LIMIT);
    cap_u64_map(&mut stats.seconds_by_day, STATS_DAY_LIMIT);
    cap_u64_map(&mut stats.seconds_by_track, STATS_MAP_LIMIT);
    cap_u64_map(&mut stats.plays_by_track, STATS_MAP_LIMIT);
}

fn load_stats_in(root: &Path) -> ListeningStats {
    let mut stats: ListeningStats = load_json_in(root, "stats.json");
    sanitize_stats(&mut stats);
    stats
}

fn save_stats_in(root: &Path, stats: &ListeningStats) -> StoreResult<()> {
    let mut stats = stats.clone();
    sanitize_stats(&mut stats);
    save_json_in(root, "stats.json", &stats)
}

pub fn save_stats_for_account(uid: u64, stats: &ListeningStats) -> StoreResult<()> {
    save_stats_in(&account_root(uid), stats)
}

fn normalized_search_key(query: &str) -> String {
    let normalized: String = query.nfkc().collect();
    normalized
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn bounded_search_display(query: &str) -> String {
    let normalized: String = query.nfkc().collect();
    let collapsed = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(MAX_SEARCH_CHARS).collect()
}

fn load_recent_searches_in(root: &Path) -> Vec<String> {
    let mut searches: Vec<String> = load_json_in(root, "recent-searches.json");
    let mut seen = HashSet::new();
    searches.retain_mut(|query| {
        let display = bounded_search_display(query);
        let keep = display.chars().count() >= 2 && seen.insert(normalized_search_key(&display));
        if keep {
            *query = display;
        }
        keep
    });
    searches.truncate(RECENT_SEARCH_LIMIT);
    searches
}

pub fn push_recent_search_for_account(
    uid: u64,
    searches: &mut Vec<String>,
    query: &str,
) -> StoreResult<()> {
    push_recent_search_in(&account_root(uid), searches, query)
}

fn push_recent_search_in(root: &Path, searches: &mut Vec<String>, query: &str) -> StoreResult<()> {
    let query = bounded_search_display(query);
    if query.chars().count() < 2 {
        return Ok(());
    }
    let key = normalized_search_key(&query);
    searches.retain(|item| normalized_search_key(item) != key);
    searches.insert(0, query);
    searches.truncate(RECENT_SEARCH_LIMIT);
    save_json_in(root, "recent-searches.json", searches)
}

#[derive(Clone, Debug, Default)]
pub struct ClearActivityReport {
    pub cleared: Vec<&'static str>,
    pub errors: Vec<(String, String)>,
}

impl ClearActivityReport {
    pub fn success(&self) -> bool {
        self.errors.is_empty()
    }
}

pub fn clear_activity_for_account(uid: u64) -> ClearActivityReport {
    clear_activity_in(&account_root(uid))
}

fn clear_activity_in(root: &Path) -> ClearActivityReport {
    let mut report = ClearActivityReport::default();
    for backup in [
        "history.json.corrupt",
        "stats.json.corrupt",
        "recent-searches.json.corrupt",
    ] {
        let _ = fs::remove_file(root.join(backup));
    }
    for (name, result) in [
        (
            "history.json",
            save_json_in(root, "history.json", &Vec::<HistoryEntry>::new()),
        ),
        (
            "stats.json",
            save_json_in(root, "stats.json", &ListeningStats::default()),
        ),
        (
            "recent-searches.json",
            save_json_in(root, "recent-searches.json", &Vec::<String>::new()),
        ),
    ] {
        match result {
            Ok(()) => report
                .cleared
                .push(name.strip_suffix(".json").unwrap_or(name)),
            Err(err) => report.errors.push((name.into(), err.to_string())),
        }
    }
    report
}

fn migrate_longform_key(key: &str) -> String {
    if key.starts_with("longform:") || key.starts_with("music:") {
        key.to_string()
    } else {
        format!("longform:{key}")
    }
}

fn cap_string_keyed_map<V>(map: &mut HashMap<String, V>, limit: usize) {
    if map.len() <= limit {
        return;
    }
    let mut entries: Vec<(String, V)> = map.drain().collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries.truncate(limit);
    map.extend(entries);
}

fn sanitize_positions(positions: &mut HashMap<String, f64>) {
    let migrated: HashMap<String, f64> = positions
        .drain()
        .filter(|(_, position)| position.is_finite())
        .map(|(key, position)| {
            (
                migrate_longform_key(&key),
                position.clamp(0.0, MAX_POSITION_SECONDS),
            )
        })
        .collect();
    positions.extend(migrated);
    cap_string_keyed_map(positions, POSITIONS_LIMIT);
}

fn load_playback_positions_in(root: &Path) -> HashMap<String, f64> {
    let mut positions: HashMap<String, f64> = load_json_in(root, "positions.json");
    sanitize_positions(&mut positions);
    positions
}

pub fn save_playback_positions_for_account(
    uid: u64,
    positions: &HashMap<String, f64>,
) -> StoreResult<()> {
    save_playback_positions_in(&account_root(uid), positions)
}

fn save_playback_positions_in(root: &Path, positions: &HashMap<String, f64>) -> StoreResult<()> {
    let mut positions = positions.clone();
    sanitize_positions(&mut positions);
    save_json_in(root, "positions.json", &positions)
}

fn sanitize_bookmarks(bookmarks: &mut HashMap<String, Vec<f64>>) {
    let migrated: HashMap<String, Vec<f64>> = bookmarks
        .drain()
        .map(|(key, mut entries)| {
            entries.retain(|position| position.is_finite() && *position >= 0.0);
            for position in &mut entries {
                *position = position.clamp(0.0, MAX_POSITION_SECONDS);
            }
            entries.sort_by(|a, b| a.total_cmp(b));
            entries.dedup_by(|a, b| (*a - *b).abs() < 0.001);
            entries.truncate(BOOKMARKS_PER_TRACK);
            (migrate_longform_key(&key), entries)
        })
        .filter(|(_, entries)| !entries.is_empty())
        .collect();
    bookmarks.extend(migrated);
    cap_string_keyed_map(bookmarks, BOOKMARK_TRACK_LIMIT);
}

fn load_bookmarks_in(root: &Path) -> HashMap<String, Vec<f64>> {
    let mut bookmarks: HashMap<String, Vec<f64>> = load_json_in(root, "bookmarks.json");
    sanitize_bookmarks(&mut bookmarks);
    bookmarks
}

pub fn save_bookmarks_for_account(
    uid: u64,
    bookmarks: &HashMap<String, Vec<f64>>,
) -> StoreResult<()> {
    save_bookmarks_in(&account_root(uid), bookmarks)
}

fn save_bookmarks_in(root: &Path, bookmarks: &HashMap<String, Vec<f64>>) -> StoreResult<()> {
    let mut bookmarks = bookmarks.clone();
    sanitize_bookmarks(&mut bookmarks);
    save_json_in(root, "bookmarks.json", &bookmarks)
}

static INSTANCE_LOCK: Mutex<Option<fs::File>> = Mutex::new(None);

/// Serialize app processes for one config directory. Atomic writes prevent
/// corruption, but only a process lock prevents lost updates between instances.
pub fn acquire_instance_lock() -> bool {
    let mut guard = INSTANCE_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    if guard.is_some() {
        return true;
    }
    let root = config_dir();
    if ensure_private_dir(&root).is_err() {
        return false;
    }
    let path = root.join(".instance.lock");
    let Ok(file) = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
    else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return false;
        }
    }
    *guard = Some(file);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "yandexfast-local-test-{}-{}-{}",
            name,
            std::process::id(),
            now_unix()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn unicode_case_and_normalization_variants_deduplicate() {
        let root = fixture_root("unicode");
        let mut searches = Vec::new();
        push_recent_search_in(&root, &mut searches, "КинО").unwrap();
        push_recent_search_in(&root, &mut searches, "кино").unwrap();
        push_recent_search_in(&root, &mut searches, "  кино   ").unwrap();
        assert_eq!(searches.len(), 1);
        assert_eq!(searches[0], "кино");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn loaded_recent_searches_are_normalized_and_bounded() {
        let root = fixture_root("search-load-bounds");
        let long = format!("  {}  ", "К".repeat(MAX_SEARCH_CHARS + 80));
        save_json_in(&root, "recent-searches.json", &vec![long]).unwrap();
        let loaded = load_recent_searches_in(&root);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].chars().count(), MAX_SEARCH_CHARS);
        assert!(!loaded[0].starts_with(' '));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn nonfinite_history_position_is_rejected() {
        let root = fixture_root("nonfinite");
        let track = Track {
            id: "fixture-long".into(),
            duration_ms: 60_000,
            remember_position: true,
            ..Default::default()
        };
        let mut history = Vec::new();
        let error = push_history_in(&root, &mut history, &track, f64::NAN, false)
            .expect_err("NaN position must be rejected");
        assert!(error.to_string().contains("finite"));
        assert!(history.is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn track_and_longform_fixture_ids_are_separate() {
        let music = Track {
            id: "same-id".into(),
            duration_ms: 60_000,
            ..Default::default()
        };
        let episode = Track {
            id: "same-id".into(),
            duration_ms: 3_600_000,
            remember_position: true,
            content_type: "podcast".into(),
            ..Default::default()
        };
        assert_eq!(media_key(&music), "music:same-id");
        assert_eq!(media_key(&episode), "longform:same-id");
        let root = fixture_root("media-keys");
        let mut history = Vec::new();
        push_history_in(&root, &mut history, &music, 5.0, false).unwrap();
        push_history_in(&root, &mut history, &episode, 20.0, false).unwrap();
        assert_eq!(history.len(), 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn legacy_unversioned_store_migrates_to_versioned_envelope() {
        let root = fixture_root("migration");
        fs::write(root.join("recent-searches.json"), "[\"Кино\"]").unwrap();
        let report = load_json_report_in::<Vec<String>>(&root, "recent-searches.json");
        assert_eq!(report.status, LoadStatus::MigratedLegacy);
        assert_eq!(report.value, vec!["Кино"]);
        save_json_in(&root, "recent-searches.json", &report.value).unwrap();
        let bytes = fs::read(root.join("recent-searches.json")).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["schema"], 1);
        assert_eq!(json["data"], serde_json::json!(["Кино"]));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn truncated_store_recovers_default_and_preserves_corrupt_copy() {
        let root = fixture_root("truncated");
        let path = root.join("recent-searches.json");
        fs::write(&path, b"[\"valid").unwrap();
        let report = load_json_report_in::<Vec<String>>(&root, "recent-searches.json");
        assert_eq!(report.status, LoadStatus::RecoveredInvalid);
        assert!(report.value.is_empty());
        let corrupt = root.join("recent-searches.json.corrupt");
        assert!(corrupt.is_file());
        assert_eq!(fs::read(&path).unwrap(), b"[\"valid");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&corrupt).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn corrupt_store_records_explicit_repair_notice() {
        let root = fixture_root("notice");
        fs::write(root.join("history.json"), b"[\"truncated").unwrap();
        let _ = take_load_notices();
        let report = load_json_report_in::<Vec<HistoryEntry>>(&root, "history.json");
        assert_eq!(report.status, LoadStatus::RecoveredInvalid);
        let notices = take_load_notices();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].contains("history.json"));
        assert!(notices[0].contains("corrupt"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn oversized_store_is_not_loaded_and_is_backed_up() {
        let root = fixture_root("oversize");
        let path = root.join("history.json");
        fs::write(&path, vec![b'x'; MAX_STORE_BYTES + 10]).unwrap();
        let report = load_json_report_in::<Vec<HistoryEntry>>(&root, "history.json");
        assert_eq!(report.status, LoadStatus::RecoveredInvalid);
        assert!(report.value.is_empty());
        assert!(root.join("history.json.corrupt").is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn uncommitted_crash_simulation_preserves_previous_file() {
        let root = fixture_root("crash");
        let path = root.join("recent-searches.json");
        save_json_in(&root, "recent-searches.json", &vec!["stable".to_string()]).unwrap();
        let before = fs::read(&path).unwrap();
        {
            let mut file = AtomicWriteFile::open(&path).unwrap();
            file.write_all(b"{\"partial").unwrap();
            file.flush().unwrap();
            // Dropping without commit simulates interruption before the atomic rename.
        }
        assert_eq!(fs::read(&path).unwrap(), before);
        let loaded: Vec<String> = load_json_in(&root, "recent-searches.json");
        assert_eq!(loaded, vec!["stable"]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn write_failure_preserves_existing_target() {
        let root = fixture_root("write-failure");
        let path = root.join("recent-searches.json");
        fs::create_dir(&path).unwrap();
        let result = save_json_in(&root, "recent-searches.json", &vec!["broken".to_string()]);
        assert!(result.is_err());
        assert!(
            path.is_dir(),
            "failed atomic replace must not remove the existing target"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn unwritable_location_reports_permission_error() {
        let result = save_json_in(
            Path::new("/proc/yandexfast-local-test"),
            "recent-searches.json",
            &vec!["broken".to_string()],
        );
        assert!(result.is_err());
    }

    #[test]
    fn parallel_atomic_writes_leave_valid_versioned_store() {
        let root = fixture_root("parallel");
        let path = root.join("recent-searches.json");
        let mut handles = Vec::new();
        for index in 0..8 {
            let root = root.clone();
            handles.push(std::thread::spawn(move || {
                let value = vec![format!("query-{index}")];
                save_json_in(&root, "recent-searches.json", &value)
            }));
        }
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert!(results.iter().all(|result| result.is_ok()));
        let bytes = fs::read(&path).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["schema"], 1);
        let data = json["data"].as_array().unwrap();
        assert_eq!(data.len(), 1);
        assert!(data[0].as_str().unwrap().starts_with("query-"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn clear_activity_reports_partial_failure_and_leaves_unrelated_stores() {
        let root = fixture_root("clear-partial");
        fs::create_dir(root.join("history.json")).unwrap();
        save_json_in(
            &root,
            "bookmarks.json",
            &HashMap::from([("longform:episode".to_string(), vec![42.0])]),
        )
        .unwrap();
        fs::write(root.join("settings.json"), b"settings-fixture").unwrap();
        fs::write(root.join("token"), b"token-fixture").unwrap();
        let report = clear_activity_in(&root);
        assert!(!report.success());
        assert_eq!(report.errors.len(), 1);
        assert!(report.cleared.contains(&"stats"));
        assert!(report.cleared.contains(&"recent-searches"));
        assert_eq!(
            fs::read(root.join("settings.json")).unwrap(),
            b"settings-fixture"
        );
        assert_eq!(fs::read(root.join("token")).unwrap(), b"token-fixture");
        assert!(root.join("bookmarks.json").is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn positions_and_bookmarks_are_bounded_and_migrate_to_longform_keys() {
        let root = fixture_root("positions");
        let mut positions = HashMap::new();
        positions.insert("episode".to_string(), f64::INFINITY);
        positions.insert("episode-2".to_string(), 42.0);
        save_playback_positions_in(&root, &positions).unwrap();
        let loaded = load_playback_positions_in(&root);
        assert_eq!(loaded.get("longform:episode-2"), Some(&42.0));
        assert!(!loaded.contains_key("longform:episode"));

        let mut bookmarks = HashMap::new();
        bookmarks.insert("episode".to_string(), vec![5.0, f64::NAN, 7.0, 7.0, -1.0]);
        save_bookmarks_in(&root, &bookmarks).unwrap();
        let loaded: HashMap<String, Vec<f64>> = load_json_in(&root, "bookmarks.json");
        let mut loaded = loaded;
        sanitize_bookmarks(&mut loaded);
        assert_eq!(loaded.get("longform:episode"), Some(&vec![5.0, 7.0]));
        let _ = fs::remove_dir_all(root);
    }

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

    #[test]
    fn newer_schema_oversized_store_is_never_overwritten() {
        let root = fixture_root("newer-oversize");
        let path = root.join("settings.json");
        let mut huge = "x".repeat(MAX_STORE_BYTES + 100);
        huge.push('"');
        fs::write(&path, format!("{{\"schema\":99,\"data\":\"{}\"}}", huge)).unwrap();
        let before = fs::read(&path).unwrap();
        let result = save_json_in(&root, "settings.json", &serde_json::json!({"ok": true}));
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn backup_failure_is_reported_truthfully() {
        let root = fixture_root("backup-failure");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("history.json"), b"[\"truncated").unwrap();
        fs::create_dir(root.join("history.json.corrupt")).unwrap();
        let _ = take_load_notices();
        let report = load_json_report_in::<Vec<HistoryEntry>>(&root, "history.json");
        assert_eq!(report.status, LoadStatus::RecoveredInvalid);
        let notices = take_load_notices();
        assert!(notices.iter().any(|n| n.contains("backup failed")));
        assert_eq!(
            fs::read(root.join("history.json")).unwrap(),
            b"[\"truncated"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn account_namespaces_isolate_all_activity_stores() {
        let root = fixture_root("account-isolation");
        let track = Track {
            id: "fixture-track".into(),
            title: "Synthetic".into(),
            duration_ms: 60_000,
            remember_position: true,
            content_type: "podcast".into(),
            ..Default::default()
        };
        let account_a = account_root_in(&root, 101);
        let mut history_a = Vec::new();
        push_history_in(&account_a, &mut history_a, &track, 12.0, false).unwrap();
        let mut stats_a = ListeningStats::default();
        stats_a.add_listen(&track, 12.0, false, false);
        save_stats_in(&account_a, &stats_a).unwrap();
        let mut searches_a = Vec::new();
        push_recent_search_in(&account_a, &mut searches_a, "synthetic query").unwrap();
        let mut positions_a = HashMap::new();
        positions_a.insert("longform:fixture-track".to_string(), 12.0);
        save_playback_positions_in(&account_a, &positions_a).unwrap();
        let mut bookmarks_a = HashMap::new();
        bookmarks_a.insert("longform:fixture-track".to_string(), vec![5.0]);
        save_bookmarks_in(&account_a, &bookmarks_a).unwrap();

        let activity_a = load_account_activity_in(&root, 101);
        assert_eq!(activity_a.history.len(), 1);
        let activity_b = load_account_activity_in(&root, 202);
        assert!(activity_b.history.is_empty());
        assert_eq!(activity_b.stats.total_seconds, 0);
        assert!(activity_b.recent_searches.is_empty());
        assert!(activity_b.playback_positions.is_empty());
        assert!(activity_b.bookmarks.is_empty());
        assert_eq!(load_account_activity_in(&root, 101).history.len(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn legacy_root_data_migrates_once_to_first_account_and_is_retained() {
        let root = fixture_root("legacy-account-migration");
        let track = Track {
            id: "legacy-track".into(),
            duration_ms: 60_000,
            remember_position: true,
            content_type: "podcast".into(),
            ..Default::default()
        };
        let mut legacy_history = Vec::new();
        push_history_in(&root, &mut legacy_history, &track, 15.0, false).unwrap();
        save_playback_positions_in(
            &root,
            &HashMap::from([("longform:legacy-track".to_string(), 15.0)]),
        )
        .unwrap();
        save_bookmarks_in(
            &root,
            &HashMap::from([("longform:legacy-track".to_string(), vec![7.0])]),
        )
        .unwrap();
        let legacy_before = fs::read(root.join("history.json")).unwrap();

        let activity_first = load_account_activity_in(&root, 303);
        assert_eq!(activity_first.history.len(), 1);
        assert_eq!(
            activity_first.playback_positions["longform:legacy-track"],
            15.0
        );
        assert_eq!(activity_first.bookmarks["longform:legacy-track"], vec![7.0]);
        assert!(root.join("history.json").is_file());
        assert_eq!(fs::read(root.join("history.json")).unwrap(), legacy_before);

        let activity_second = load_account_activity_in(&root, 404);
        assert!(activity_second.history.is_empty());
        assert!(activity_second.playback_positions.is_empty());
        assert!(activity_second.bookmarks.is_empty());

        // Existing namespaced data must never be overwritten by migration.
        let mut replacement = activity_first.history.clone();
        replacement.clear();
        save_json_in(&account_root_in(&root, 303), "history.json", &replacement).unwrap();
        let _ = load_account_activity_in(&root, 303);
        assert!(load_account_activity_in(&root, 303).history.is_empty());
        let _ = fs::remove_dir_all(root);
    }
}
