//! Разбор текстов песен (синхронизированный LRC и обычный текст) и форматирование ошибок для интерфейса.

use serde_json::Value;

#[derive(Clone, Debug)]
pub struct LyricWord {
    pub time: f64,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
    pub words: Vec<LyricWord>,
}

pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw;
        let mut stamps = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let stamp = &rest[1..end];
            let mut parts = stamp.split(':');
            if let (Some(min), Some(sec)) = (parts.next(), parts.next()) {
                if let (Ok(min), Ok(sec)) = (min.parse::<f64>(), sec.parse::<f64>()) {
                    stamps.push(min * 60.0 + sec);
                }
            }
            rest = &rest[end + 1..];
        }
        for time in stamps {
            lines.push(LyricLine {
                time,
                text: rest.trim().to_string(),
                words: Vec::new(),
            });
        }
    }
    lines.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    lines
}

/// Normalize a lyrics payload that may be plain text or an LRC document.
///
/// The upstream API normally honors `format=TEXT`, but some mirrors/downloads
/// return LRC timestamps regardless. Rendering those raw `[mm:ss.xx]` tags in
/// the track modal is a user-visible defect, so strip them conservatively.
pub fn normalize_plain_lyrics(text: &str) -> String {
    let looks_synced = text.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with('[')
            && trimmed.split_once(']').is_some_and(|(tag, _)| {
                tag.contains(':') && tag[1..].chars().next().is_some_and(|c| c.is_ascii_digit())
            })
    });
    if looks_synced {
        let parsed: Vec<String> = parse_lrc(text)
            .into_iter()
            .map(|line| line.text)
            .filter(|line| !line.trim().is_empty())
            .collect();
        if !parsed.is_empty() {
            return parsed.join("\n");
        }
    }
    text.lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with('[') {
                if let Some((tag, rest)) = trimmed.split_once(']') {
                    let is_time = tag[1..].split(':').next().is_some_and(|part| {
                        part.chars().all(|c| c.is_ascii_digit()) && !part.is_empty()
                    });
                    if tag.contains(':') && is_time {
                        return rest.trim_start().to_string();
                    }
                }
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn plain_lyric_lines(text: &str) -> Vec<LyricLine> {
    normalize_plain_lyrics(text)
        .lines()
        .enumerate()
        .map(|(index, line)| LyricLine {
            time: (index + 1) as f64 * 1_000_000.0,
            text: line.to_string(),
            words: Vec::new(),
        })
        .collect()
}

fn yaml_scalar(raw: &str) -> String {
    let value = raw.trim_start();
    if value.len() >= 2 && value.starts_with('\'') && value.ends_with('\'') {
        return value[1..value.len() - 1].replace("''", "'");
    }
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        if let Ok(decoded) = serde_json::from_str::<String>(value) {
            return decoded;
        }
    }
    value.trim_end().to_string()
}

fn yaml_u64(raw: &str) -> Option<f64> {
    raw.trim()
        .parse::<u64>()
        .ok()
        .map(|value| value as f64 / 1000.0)
}

/// Разбирает открытый Lyricsfile YAML от LRCLIB. Формат простой и стабильный:
/// строки верхнего уровня начинаются с `- text:`, а вложенные слова — с `  - text:`.
/// Нам нужны только текст и start_ms, поэтому не тянем полноценный YAML-парсер.
pub fn parse_lrclib_lyricsfile(text: &str) -> Vec<LyricLine> {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut in_lines = false;
    let mut in_words = false;
    for raw in text.lines() {
        if raw == "lines:" {
            in_lines = true;
            continue;
        }
        if !in_lines {
            continue;
        }
        if let Some(value) = raw.strip_prefix("- text:") {
            lines.push(LyricLine {
                time: 999_999.0,
                text: yaml_scalar(value),
                words: Vec::new(),
            });
            in_words = false;
            continue;
        }
        if raw == "  words:" {
            in_words = true;
            continue;
        }
        if let Some(value) = raw.strip_prefix("  - text:") {
            if let Some(line) = lines.last_mut() {
                line.words.push(LyricWord {
                    time: line.time,
                    text: yaml_scalar(value),
                });
            }
            continue;
        }
        if let Some(value) = raw.strip_prefix("    start_ms:") {
            if in_words {
                if let Some(word) = lines.last_mut().and_then(|line| line.words.last_mut()) {
                    if let Some(time) = yaml_u64(value) {
                        word.time = time;
                    }
                }
                continue;
            }
        }
        if let Some(value) = raw.strip_prefix("  start_ms:") {
            if let Some(line) = lines.last_mut() {
                if let Some(time) = yaml_u64(value) {
                    line.time = time;
                }
            }
            in_words = false;
        }
    }
    lines.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    lines
}

pub fn humanize_error(error: String) -> String {
    if let Some(start) = error.find("{\"") {
        if let Ok(json) = serde_json::from_str::<Value>(&error[start..]) {
            if let Some(err) = json.get("error") {
                let name = err
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("ошибка API");
                let message = err.get("message").and_then(|v| v.as_str()).unwrap_or("");
                return if message.is_empty() {
                    format!("Яндекс API: {}", name)
                } else {
                    format!("Яндекс API: {} — {}", name, message)
                };
            }
        }
    }
    let lower = error.to_lowercase();
    if lower.contains("401") || lower.contains("unauthorized") {
        return "Сессия недействительна или истекла. Войдите в аккаунт заново.".into();
    }
    if lower.contains("451") || lower.contains("unavailable for legal reasons") {
        return "Сервис недоступен в текущем регионе. Обход региональных ограничений не выполняется.".into();
    }
    if lower.contains("403") || lower.contains("forbidden") || lower.contains("no rights") {
        return "Яндекс API отклонил доступ к этому действию или контенту.".into();
    }
    if lower.contains("429")
        || lower.contains("too many requests")
        || lower.contains("concurrency limit")
    {
        return "Яндекс временно ограничил частоту запросов. Подождите минуту и повторите.".into();
    }
    if lower.contains("network request failed")
        || lower.contains("connection reset")
        || lower.contains("error sending request")
        || lower.contains("connection error")
        || lower.contains("timed out")
    {
        return "Временная ошибка сети при обращении к Яндексу. Повторите действие через несколько секунд.".into();
    }
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lrc_lines() {
        let lines = parse_lrc(
            "[00:11.10] first
[01:02.50] second
[00:20.00][00:21.00] repeated",
        );
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].time, 11.10);
        assert_eq!(lines[0].text, "first");
        assert_eq!(lines[1].time, 20.0);
        assert_eq!(lines[2].text, "repeated");
        assert_eq!(lines[3].time, 62.50);
    }

    #[test]
    fn humanizes_yandex_json_errors() {
        let raw =
            r#"HTTP 403: {"error":{"name":"Invalid Sign","message":"bad signature"}}"#.to_string();
        assert_eq!(
            humanize_error(raw),
            "Яндекс API: Invalid Sign — bad signature"
        );
    }

    #[test]
    fn humanizes_auth_region_and_rights_failures() {
        assert_eq!(
            humanize_error("HTTP 401: unauthorized".into()),
            "Сессия недействительна или истекла. Войдите в аккаунт заново."
        );
        assert_eq!(
            humanize_error("HTTP 403: no rights".into()),
            "Яндекс API отклонил доступ к этому действию или контенту."
        );
        assert_eq!(
            humanize_error("HTTP 451: unavailable for legal reasons".into()),
            "Сервис недоступен в текущем регионе. Обход региональных ограничений не выполняется."
        );
    }

    #[test]
    fn humanizes_rate_limits_without_technical_noise() {
        assert_eq!(
            humanize_error("Поиск: HTTP 429: concurrency limit exceeded".into()),
            "Яндекс временно ограничил частоту запросов. Подождите минуту и повторите."
        );
    }

    #[test]
    fn humanizes_network_failures_without_urls_or_signatures() {
        assert_eq!(
            humanize_error(
                "Поток: network request failed: error sending request for url (https://api.music.yandex.net/get-file-info?sign=secret): connection reset by peer".into()
            ),
            "Временная ошибка сети при обращении к Яндексу. Повторите действие через несколько секунд."
        );
    }

    #[test]
    fn plain_lyrics_never_count_as_synced() {
        let lines = plain_lyric_lines(
            "one
two",
        );
        assert!(lines[0].time >= 999_999.0);
        assert_eq!(lines[1].text, "two");
    }

    #[test]
    fn plain_lyrics_strips_lrc_timestamps_for_modal_and_unsynced_view() {
        let raw = "[00:00.00]alpha\n[00:02.50]beta\n[00:04.00][00:05.00]gamma\n";
        assert_eq!(normalize_plain_lyrics(raw), "alpha\nbeta\ngamma\ngamma");
        let lines = plain_lyric_lines(raw);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].text, "alpha");
        assert!(lines.iter().all(|line| !line.text.contains("[00:")));
        assert!(lines.iter().all(|line| line.time >= 999_999.0));
        assert_eq!(
            normalize_plain_lyrics("plain one\nplain two"),
            "plain one\nplain two"
        );
    }

    #[test]
    fn parses_lrclib_word_timing_yaml() {
        let lines = parse_lrclib_lyricsfile(
            "version: '1.0'
lines:
- text: Среди связок
  start_ms: 23060
  end_ms: 24284
  words:
  - text: 'Среди '
    start_ms: 23060
  - text: связок
    start_ms: 23881
",
        );
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].time, 23.06);
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[0].text, "Среди ");
        assert_eq!(lines[0].words[1].time, 23.881);
    }
}
