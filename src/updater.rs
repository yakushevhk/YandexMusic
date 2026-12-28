//! Автоматическая проверка и установка обновлений из GitHub Releases.

use anyhow::Result;
use self_update::backends::github;
use self_update::{ReleaseStatus, UpdateStrategy};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

const REPO_OWNER: &str = "yakushevhk";
const REPO_NAME: &str = "YandexMusic";
const CHECKSUM_ASSET: &str = "SHA256SUMS.txt";
const ENABLE_UPDATER_ENV: &str = "YANDEXFAST_ENABLE_UPDATER";
const CURRENT_VERSION_ENV: &str = "YANDEXFAST_UPDATE_CURRENT_VERSION";
#[cfg(not(target_os = "macos"))]
const INSTALL_PATH_ENV: &str = "YANDEXFAST_UPDATE_INSTALL_PATH";
const GITHUB_TOKEN_ENV: &str = "YANDEXFAST_GITHUB_TOKEN";
const MAX_DOWNLOAD_SIZE: u64 = 150 * 1024 * 1024;
const UPDATE_PUBLIC_KEY_HEX: Option<&str> = option_env!("YANDEXFAST_UPDATE_PUBLIC_KEY");

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateEvent {
    Disabled,
    UnsupportedPlatform,
    Checking,
    Downloading {
        percent: Option<u8>,
    },
    UpToDate {
        version: String,
    },
    Available {
        version: String,
        notes: Option<String>,
    },
    Installed {
        version: String,
        notes: Option<String>,
    },
    Error(String),
}

enum UpdateOutcome {
    UnsupportedPlatform,
    UpToDate {
        version: String,
    },
    Available {
        version: String,
        notes: Option<String>,
    },
    Installed {
        version: String,
        notes: Option<String>,
    },
}

pub fn spawn_update_check(install: bool) -> mpsc::Receiver<UpdateEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if !updates_enabled() {
            let _ = tx.send(UpdateEvent::Disabled);
            return;
        }
        let _ = tx.send(UpdateEvent::Checking);
        match perform_update(tx.clone(), install) {
            Ok(UpdateOutcome::UnsupportedPlatform) => {
                let _ = tx.send(UpdateEvent::UnsupportedPlatform);
            }
            Ok(UpdateOutcome::UpToDate { version }) => {
                let _ = tx.send(UpdateEvent::UpToDate { version });
            }
            Ok(UpdateOutcome::Available { version, notes }) => {
                let _ = tx.send(UpdateEvent::Available { version, notes });
            }
            Ok(UpdateOutcome::Installed { version, notes }) => {
                let _ = tx.send(UpdateEvent::Installed { version, notes });
            }
            Err(error) => {
                let _ = tx.send(UpdateEvent::Error(update_error_message(&error)));
            }
        }
    });
    rx
}

fn updates_enabled() -> bool {
    if let Ok(value) = std::env::var(ENABLE_UPDATER_ENV) {
        return value != "0";
    }
    !cfg!(debug_assertions)
}

fn current_version() -> String {
    std::env::var(CURRENT_VERSION_ENV)
        .ok()
        .map(|version| version.trim().trim_start_matches('v').to_string())
        .filter(|version| !version.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn release_target() -> Option<&'static str> {
    Some("linux-x86_64")
}

#[cfg(target_os = "macos")]
fn release_target() -> Option<&'static str> {
    Some("macos-universal")
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn release_target() -> Option<&'static str> {
    Some("windows-x86_64")
}

#[cfg(not(any(
    all(target_os = "linux", target_arch = "x86_64"),
    target_os = "macos",
    all(target_os = "windows", target_arch = "x86_64")
)))]
fn release_target() -> Option<&'static str> {
    None
}

fn update_error_message(error: &anyhow::Error) -> String {
    let raw = format!("{error:#}");
    let lower = raw.to_lowercase();
    if lower.contains("rate limited") || lower.contains("ratelimited") {
        return "GitHub временно ограничил проверку обновлений с этого IP. Попробуйте позже; для частых проверок можно задать YANDEXFAST_GITHUB_TOKEN.".into();
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return "GitHub не ответил вовремя. Проверьте сеть и повторите проверку обновления.".into();
    }
    if lower.contains("dns") || lower.contains("connect") || lower.contains("network") {
        return "Не удалось подключиться к GitHub Releases. Проверьте сеть, прокси или VPN.".into();
    }
    if lower.contains("signed update verification is not configured") {
        return "Подписанные обновления не настроены: установка отключена до сборки с публичным ключом YANDEXFAST_UPDATE_PUBLIC_KEY.".into();
    }
    if lower.contains("checksum") || lower.contains("sha256") {
        return "Контрольная сумма обновления не совпала. Установка отменена, файл не применён."
            .into();
    }
    if lower.contains("missing asset")
        || lower.contains("no asset")
        || lower.contains("asset not found")
    {
        return "В релизе нет сборки для этой платформы. Установка не начиналась.".into();
    }
    if lower.contains("permission denied")
        || lower.contains("read-only")
        || lower.contains("unwritable")
    {
        return "Нет прав на запись в путь установки. Обновление не установлено.".into();
    }
    format!("Не удалось установить обновление: {raw}")
}

fn parse_public_key_hex(raw: &str) -> Option<[u8; 32]> {
    let hex = raw.trim();
    if hex.len() != 64 {
        return None;
    }
    let mut key = [0_u8; 32];
    for (index, byte) in key.iter_mut().enumerate() {
        let start = index * 2;
        *byte = u8::from_str_radix(&hex[start..start + 2], 16).ok()?;
    }
    Some(key)
}

fn update_public_keys() -> Vec<self_update::VerifyingKey> {
    UPDATE_PUBLIC_KEY_HEX
        .and_then(parse_public_key_hex)
        .into_iter()
        .collect()
}

pub fn signed_install_configured() -> bool {
    UPDATE_PUBLIC_KEY_HEX
        .and_then(parse_public_key_hex)
        .is_some()
}

fn validate_install_signing_configuration(
    install: bool,
    configured_public_key_hex: Option<&str>,
) -> Result<()> {
    if !install {
        return Ok(());
    }
    if configured_public_key_hex
        .and_then(parse_public_key_hex)
        .is_none()
    {
        return Err(anyhow::anyhow!(
            "signed update verification is not configured: set YANDEXFAST_UPDATE_PUBLIC_KEY to a 64-character hex Ed25519 public key at build time"
        ));
    }
    Ok(())
}

fn perform_update(tx: mpsc::Sender<UpdateEvent>, install: bool) -> Result<UpdateOutcome> {
    let Some(target) = release_target() else {
        return Ok(UpdateOutcome::UnsupportedPlatform);
    };
    let version = current_version();
    validate_install_signing_configuration(install, UPDATE_PUBLIC_KEY_HEX)?;
    let update_keys = update_public_keys();
    let mut builder = github::Update::configure();
    builder
        .repo_owner(REPO_OWNER)
        .repo_name(REPO_NAME)
        .bin_name("yandexfast")
        .current_version(&version)
        .target(target)
        .unattended()
        .update_strategy(UpdateStrategy::Latest)
        .retries(2)
        .timeout(Duration::from_secs(300))
        .max_download_size(MAX_DOWNLOAD_SIZE)
        .checksum_from_asset(CHECKSUM_ASSET)
        .check_install_path_writable(true)
        .asset_matcher(move |assets| {
            // DMG предназначен только для ручной установки macOS. Автообновлению нужен
            // zip/tar-архив с предсказуемым путём к исполняемому файлу внутри.
            assets
                .iter()
                .find(|asset| {
                    asset.name().contains(target)
                        && (asset.name().ends_with(".zip") || asset.name().ends_with(".tar.gz"))
                })
                .cloned()
        });
    if !update_keys.is_empty() {
        builder.verifying_keys(update_keys);
    }
    if let Ok(token) = std::env::var(GITHUB_TOKEN_ENV) {
        let token = token.trim();
        if !token.is_empty() {
            builder.auth_token(token);
        }
    }

    let last_progress_key = Arc::new(AtomicU64::new(u64::MAX));
    let progress_key = Arc::clone(&last_progress_key);
    builder.progress_callback(move |downloaded, total| {
        let percent = total
            .filter(|total| *total > 0)
            .map(|total| ((downloaded.saturating_mul(100) / total).min(100)) as u8);
        let key = percent
            .map(u64::from)
            .unwrap_or(downloaded / (4 * 1024 * 1024));
        if progress_key.swap(key, Ordering::Relaxed) != key {
            let _ = tx.send(UpdateEvent::Downloading { percent });
        }
    });

    #[cfg(target_os = "macos")]
    configure_macos_update(&mut builder);

    #[cfg(not(target_os = "macos"))]
    if let Some(path) = install_path_override() {
        builder.bin_install_path(path);
    }

    let updater = builder.build()?;
    if !install {
        let releases = updater.get_newer_releases()?;
        return Ok(match releases.latest() {
            Some(release) => UpdateOutcome::Available {
                version: release.version().to_string(),
                notes: release.body().map(|body| body.chars().take(1600).collect()),
            },
            None => UpdateOutcome::UpToDate { version },
        });
    }
    match updater.update_extended()? {
        ReleaseStatus::UpToDate => Ok(UpdateOutcome::UpToDate { version }),
        ReleaseStatus::Updated(release) => Ok(UpdateOutcome::Installed {
            version: release.version().to_string(),
            notes: release.body().map(|body| body.chars().take(1600).collect()),
        }),
        _ => Err(anyhow::anyhow!("неизвестный статус обновления")),
    }
}

#[cfg(not(target_os = "macos"))]
fn install_path_override() -> Option<std::path::PathBuf> {
    std::env::var(INSTALL_PATH_ENV)
        .ok()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
        .map(std::path::PathBuf::from)
}

#[cfg(target_os = "macos")]
fn configure_macos_update(builder: &mut github::UpdateBuilder) {
    if mac_app_bundle().is_some() {
        builder.bundle_path_in_archive("YandexFast.app");
    } else {
        builder.bin_path_in_archive("YandexFast.app/Contents/MacOS/yandexfast");
    }
}

#[cfg(target_os = "macos")]
fn mac_app_bundle() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .map(std::path::Path::to_path_buf)
}

pub fn restart_updated_app() -> Result<()> {
    match self_update::restart::restart() {
        Ok(infallible) => match infallible {},
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_desktop_platforms_have_release_targets() {
        #[cfg(any(
            all(target_os = "linux", target_arch = "x86_64"),
            target_os = "macos",
            all(target_os = "windows", target_arch = "x86_64")
        ))]
        assert!(release_target().is_some());
    }

    #[test]
    fn public_key_hex_parser_requires_exact_32_byte_key() {
        let hex = "01".repeat(32);
        assert_eq!(parse_public_key_hex(&hex), Some([1_u8; 32]));
        assert_eq!(parse_public_key_hex(&"01".repeat(31)), None);
        assert_eq!(parse_public_key_hex(&"zz".repeat(32)), None);
    }

    #[test]
    fn explicit_updater_override_is_honored_in_release_mode_too() {
        std::env::set_var(ENABLE_UPDATER_ENV, "0");
        assert!(!updates_enabled());
        std::env::set_var(ENABLE_UPDATER_ENV, "1");
        assert!(updates_enabled());
        std::env::remove_var(ENABLE_UPDATER_ENV);
    }

    #[test]
    fn github_rate_limit_is_humanized() {
        let message = update_error_message(&anyhow::anyhow!("request was rate limited"));
        assert!(message.contains("временно ограничил"));
        assert!(!message.contains("rate limited"));
    }

    #[test]
    fn release_target_names_match_release_assets() {
        if let Some(target) = release_target() {
            assert!(matches!(
                target,
                "linux-x86_64" | "macos-universal" | "windows-x86_64"
            ));
        }
    }

    #[test]
    fn synthetic_update_failures_are_explicit_and_not_successes() {
        for (raw, expected) in [
            ("sha256 checksum mismatch", "Контрольная сумма"),
            ("missing asset for target", "нет сборки"),
            ("install path is unwritable", "Нет прав на запись"),
            ("operation timed out", "не ответил вовремя"),
        ] {
            let message = update_error_message(&anyhow::anyhow!(raw));
            assert!(message.contains(expected), "{raw}: {message}");
        }
    }

    #[test]
    fn signed_install_fails_closed_without_valid_public_key() {
        assert!(validate_install_signing_configuration(false, None).is_ok());
        assert!(validate_install_signing_configuration(true, None).is_err());
        assert!(validate_install_signing_configuration(true, Some("")).is_err());
        assert!(validate_install_signing_configuration(true, Some(&"01".repeat(31))).is_err());
        assert!(validate_install_signing_configuration(true, Some(&"zz".repeat(32))).is_err());
        let valid = "01".repeat(32);
        assert!(validate_install_signing_configuration(true, Some(&valid)).is_ok());
    }
}
