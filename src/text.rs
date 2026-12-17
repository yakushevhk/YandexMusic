//! Разбор текстов песен (синхронизированный LRC и обычный текст) и форматирование ошибок для интерфейса.

use serde_json::Value;

#[derive(Clone, Debug)]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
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

pub fn plain_lyric_lines(text: &str) -> Vec<LyricLine> {
    text.lines()
        .enumerate()
        .map(|(index, line)| LyricLine {
            time: (index + 1) as f64 * 1_000_000.0,
            text: line.to_string(),
        })
        .collect()
}

pub fn humanize_error(error: String) -> String {
    let lower = error.to_lowercase();
    if lower.contains("429")
        || lower.contains("too many requests")
        || lower.contains("concurrency limit")
    {
        return "Яндекс временно ограничил частоту запросов. Подождите минуту и повторите.".into();
    }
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
    fn humanizes_rate_limits_without_technical_noise() {
        assert_eq!(
            humanize_error("Поиск: HTTP 429: concurrency limit exceeded".into()),
            "Яндекс временно ограничил частоту запросов. Подождите минуту и повторите."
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
}
