//! The from-time of the Candle Chart samples, its default and its parsing, kept apart from any window or terminal so
//! that tests can check them.

use std::time::{SystemTime, UNIX_EPOCH};

use dxfeed_graal::TimeFormat;

/// The date six months before today, as `yyyyMMdd` in the default time zone; empty if today cannot be formatted.
pub fn six_months_ago() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    TimeFormat::DEFAULT
        .format(now)
        .map(|today| six_months_before(&today))
        .unwrap_or_default()
}

/// The date six months before the date that `today` starts with (`yyyyMMdd`), as `yyyyMMdd`; the day is the last one
/// of the month if that month is shorter.
pub fn six_months_before(today: &str) -> String {
    let field = |range: std::ops::Range<usize>| today.get(range).and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    let (year, month, day) = (field(0..4), field(4..6), field(6..8));
    let (year, month) = if month > 6 {
        (year, month - 6)
    } else {
        (year - 1, month + 6)
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    format!("{year:04}{month:02}{:02}", day.min(days))
}

/// The from-time in `text`, in milliseconds since the Unix epoch; 0, from the beginning, if it is empty or does not
/// parse.
pub fn parse_from_time(text: &str) -> i64 {
    let text = text.trim();
    if text.is_empty() {
        return 0;
    }
    TimeFormat::DEFAULT.parse(text).unwrap_or(0)
}
