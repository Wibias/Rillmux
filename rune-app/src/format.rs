//! Port of `src/lib/browse/format.ts`.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

/// Milliseconds since the epoch for Helix's `2026-01-02T03:04:05Z`.
pub fn parse_utc(text: &str) -> Option<i64> {
    let (date, time) = text.trim().strip_suffix('Z')?.split_once('T')?;
    let mut date = date.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let time = time.split('.').next()?;
    let mut time = time.splitn(3, ':').map(|part| part.parse::<i64>().ok());
    let (hour, minute, second) = (time.next()??, time.next()??, time.next()??);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from civil (Howard Hinnant's algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((days * 86_400 + hour * 3600 + minute * 60 + second) * 1000)
}

pub fn viewers(count: u64) -> String {
    let value = count as f64;
    match count {
        1_000_000.. => format!("{:.1}M", value / 1_000_000.0),
        10_000.. => format!("{:.0}K", value / 1_000.0),
        1_000.. => format!("{:.1}K", value / 1_000.0),
        _ => count.to_string(),
    }
}

/// `1234567` as `1,234,567`.
pub fn thousands(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

pub fn uptime(started_at: &str, now: i64) -> String {
    let Some(started) = parse_utc(started_at).filter(|started| *started <= now) else {
        return "—".into();
    };
    let minutes = (now - started) / 60_000;
    let (days, hours, mins) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
    match (days, hours, mins) {
        (0, 0, m) => format!("{m}m"),
        (0, h, 0) => format!("{h}h"),
        (0, h, m) => format!("{h}h {m}m"),
        (d, 0, _) => format!("{d}d"),
        (d, h, _) => format!("{d}d {h}h"),
    }
}

/// Percent-encoded path segment or query value.
pub fn encode(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

pub fn channel_url(login: &str) -> String {
    format!("https://www.twitch.tv/{}", encode(login.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewer_counts_match_the_react_app() {
        assert_eq!(viewers(999), "999");
        assert_eq!(viewers(1_234), "1.2K");
        assert_eq!(viewers(12_345), "12K");
        assert_eq!(viewers(2_500_000), "2.5M");
    }

    #[test]
    fn long_numbers_are_grouped() {
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn parses_helix_timestamps() {
        assert_eq!(parse_utc("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_utc("2024-02-29T12:30:15Z"), Some(1_709_209_815_000));
        assert_eq!(parse_utc("nonsense"), None);
    }

    #[test]
    fn uptime_drops_empty_units() {
        let start = "2024-02-29T12:30:15Z";
        let at = |minutes: i64| uptime(start, 1_709_209_815_000 + minutes * 60_000);
        assert_eq!(at(0), "0m");
        assert_eq!(at(60), "1h");
        assert_eq!(at(95), "1h 35m");
        assert_eq!(at(1440), "1d");
        assert_eq!(at(1505), "1d 1h");
        assert_eq!(at(-1), "—");
    }
}
