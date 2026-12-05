//! The user's day (IANA time zone via chrono-tz) and offline statistics.
//!
//! Daily new-card limits count from local midnight in the platform's zone, like the Expo client's
//! `startOfLocalDay()`; local stats bucket the device's review history by local date
//! (`localStats()` of app/stats.tsx).

use std::collections::HashMap;
use std::str::FromStr;

use chrono::{DateTime, Days, LocalResult, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;

use crate::error::CoreError;
use crate::model::{DailyStat, ReviewRating, Stats};

use super::types::{ReviewHistoryEntry, WordStatusCounts};

/// Largest stats range accepted (longer ranges are clamped).
pub const MAX_STATS_DAYS: u32 = 3660;

/// Parses an IANA zone name such as `Asia/Shanghai`.
pub fn parse_time_zone(name: &str) -> Result<Tz, CoreError> {
    Tz::from_str(name.trim())
        .map_err(|_| CoreError::InvalidInput { reason: format!("unknown time zone: {name}") })
}

fn utc(ms: i64) -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
}

/// The local calendar date of an instant.
pub fn local_date(at_ms: i64, tz: Tz) -> NaiveDate {
    utc(at_ms).with_timezone(&tz).date_naive()
}

/// Unix ms of the first instant of `date` in `tz`: local midnight, or when a DST change skips
/// midnight the first valid local time after it; when midnight repeats, the earlier one.
pub fn start_of_date(date: NaiveDate, tz: Tz) -> i64 {
    let midnight = date.and_hms_opt(0, 0, 0).unwrap_or_default();
    // DST gaps are at most a few hours; probe forward in 15-minute steps.
    for step in 0..=16 {
        let probe = midnight + chrono::Duration::minutes(15 * step);
        match tz.from_local_datetime(&probe) {
            LocalResult::Single(dt) => return dt.timestamp_millis(),
            LocalResult::Ambiguous(first, _) => return first.timestamp_millis(),
            LocalResult::None => continue,
        }
    }
    midnight.and_utc().timestamp_millis()
}

/// Local midnight (start of the user day) of the day containing `at_ms`.
pub fn start_of_local_day(at_ms: i64, tz: Tz) -> i64 {
    start_of_date(local_date(at_ms, tz), tz)
}

/// Next local midnight after the day containing `at_ms` (exclusive end of the user day).
pub fn end_of_local_day(at_ms: i64, tz: Tz) -> i64 {
    let date = local_date(at_ms, tz);
    match date.checked_add_days(Days::new(1)) {
        Some(next) => start_of_date(next, tz),
        None => i64::MAX,
    }
}

/// `YYYY-MM-DD` of an instant in `tz`.
pub fn local_date_key(at_ms: i64, tz: Tz) -> String {
    local_date(at_ms, tz).format("%Y-%m-%d").to_string()
}

/// The first local date of a stats range of `days` days ending today, and its start instant.
pub fn stats_range_start(days: u32, now_ms: i64, tz: Tz) -> (NaiveDate, i64) {
    let days = days.clamp(1, MAX_STATS_DAYS);
    let today = local_date(now_ms, tz);
    let first = today.checked_sub_days(Days::new(u64::from(days - 1))).unwrap_or(today);
    (first, start_of_date(first, tz))
}

/// Builds offline [`Stats`] from the history since [`stats_range_start`] (one entry per local
/// day, oldest first): reviews, again (rating 1) and new cards per day; retention = share of
/// reviews rated above Again; word totals from `counts`.
pub fn build_local_stats(
    history: &[ReviewHistoryEntry],
    counts: WordStatusCounts,
    days: u32,
    now_ms: i64,
    tz: Tz,
) -> Stats {
    let days = days.clamp(1, MAX_STATS_DAYS);
    let (first, _) = stats_range_start(days, now_ms, tz);
    let mut daily: Vec<DailyStat> = Vec::with_capacity(days as usize);
    let mut index: HashMap<NaiveDate, usize> = HashMap::with_capacity(days as usize);
    let mut date = first;
    for i in 0..days as usize {
        index.insert(date, i);
        daily.push(DailyStat {
            date: date.format("%Y-%m-%d").to_string(),
            reviews: 0,
            again: 0,
            new_cards: 0,
        });
        match date.succ_opt() {
            Some(next) => date = next,
            None => break,
        }
    }
    let mut remembered = 0usize;
    for h in history {
        if h.rating != ReviewRating::Again {
            remembered += 1;
        }
        let Some(&i) = index.get(&local_date(h.reviewed_at_ms, tz)) else { continue };
        let d = &mut daily[i];
        d.reviews += 1;
        if h.rating == ReviewRating::Again {
            d.again += 1;
        }
        if h.was_new {
            d.new_cards += 1;
        }
    }
    let total = history.len();
    Stats {
        daily,
        retention: if total == 0 { 0.0 } else { remembered as f64 / total as f64 },
        total_words: counts.total(),
        learning: counts.learning,
        known: counts.known,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::time::parse_iso_ms;

    fn ms(s: &str) -> i64 {
        parse_iso_ms(s).unwrap_or_default()
    }

    #[test]
    fn midnight_in_shanghai() {
        let tz = parse_time_zone("Asia/Shanghai").unwrap();
        // 2026-12-05 01:30 local = 2026-12-04T17:30Z.
        let at = ms("2026-12-04T17:30:00.000Z");
        assert_eq!(start_of_local_day(at, tz), ms("2026-12-04T16:00:00.000Z"));
        assert_eq!(end_of_local_day(at, tz), ms("2026-12-05T16:00:00.000Z"));
        assert_eq!(local_date_key(at, tz), "2026-12-05");
    }

    #[test]
    fn dst_gap_at_midnight() {
        // Santiago (Chile) springs forward at 00:00 -> 01:00 on 2026-09-06.
        let tz = parse_time_zone("America/Santiago").unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 9, 6).unwrap();
        let start = start_of_date(date, tz);
        assert_eq!(local_date(start, tz), date);
        assert_eq!(local_date(start - 1, tz), NaiveDate::from_ymd_opt(2026, 9, 5).unwrap());
    }

    #[test]
    fn day_lengths_follow_dst() {
        let tz = parse_time_zone("Europe/Berlin").unwrap();
        // 2026-03-29 has 23 hours in Berlin.
        let at = ms("2026-03-29T12:00:00.000Z");
        assert_eq!(end_of_local_day(at, tz) - start_of_local_day(at, tz), 23 * 3_600_000);
    }

    #[test]
    fn rejects_unknown_zone() {
        assert!(matches!(parse_time_zone("Mars/Olympus"), Err(CoreError::InvalidInput { .. })));
        assert!(parse_time_zone("UTC").is_ok());
    }
}
