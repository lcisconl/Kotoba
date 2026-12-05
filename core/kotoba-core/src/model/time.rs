//! Timestamps on the wire.
//!
//! Inside the core every instant is an `i64` of Unix **milliseconds** (UTC). The server writes
//! ISO-8601 UTC strings with exactly three fractional digits (`2026-12-04T09:30:00.123Z`); the
//! core writes the same shape. These helpers convert both ways and back the serde adapters used
//! by the DTOs ([`ms`], [`ms_opt`]).

use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};

/// Formats Unix milliseconds as `YYYY-MM-DDTHH:MM:SS.fffZ`.
///
/// Values outside chrono's range (about ±262 000 years) are clamped to the Unix epoch instead of
/// panicking; such values never occur in practice.
pub fn format_iso_ms(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Parses an ISO-8601 / RFC 3339 timestamp into Unix milliseconds (sub-millisecond digits are
/// truncated). A timestamp without offset is taken as UTC, as the server does.
pub fn parse_iso_ms(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.timestamp_millis());
    }
    // No offset (or a space separator): assume UTC.
    const FORMATS: [&str; 2] = ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f"];
    FORMATS
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
        .map(|n| n.and_utc().timestamp_millis())
}

/// Current time as Unix milliseconds.
pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// serde adapter: required timestamp <-> `i64` milliseconds.
pub mod ms {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(ms: &i64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&super::format_iso_ms(*ms))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
        let s = String::deserialize(d)?;
        super::parse_iso_ms(&s).ok_or_else(|| D::Error::custom(format!("invalid timestamp: {s}")))
    }
}

/// serde adapter: nullable timestamp <-> `Option<i64>` milliseconds (`null` when `None`).
pub mod ms_opt {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(ms: &Option<i64>, s: S) -> Result<S::Ok, S::Error> {
        match ms {
            Some(ms) => s.serialize_str(&super::format_iso_ms(*ms)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
        match Option::<String>::deserialize(d)? {
            None => Ok(None),
            Some(s) => super::parse_iso_ms(&s)
                .map(Some)
                .ok_or_else(|| D::Error::custom(format!("invalid timestamp: {s}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_with_three_fraction_digits() {
        assert_eq!(format_iso_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(format_iso_ms(1_796_453_628_059), "2026-12-05T06:53:48.059Z");
    }

    #[test]
    fn parses_variants() {
        let want = 1_796_453_628_059;
        assert_eq!(parse_iso_ms("2026-12-05T06:53:48.059Z"), Some(want));
        assert_eq!(parse_iso_ms("2026-12-05T06:53:48.0599999Z"), Some(want));
        assert_eq!(parse_iso_ms("2026-12-05T15:53:48.059+09:00"), Some(want));
        assert_eq!(parse_iso_ms("2026-12-05T06:53:48.059"), Some(want));
        assert_eq!(parse_iso_ms("2026-12-05T06:53:48Z"), Some(want - 59));
        assert_eq!(parse_iso_ms("yesterday"), None);
    }

    #[test]
    fn round_trips() {
        for ms in [0, 1, 999, 1_796_453_628_059, 4_102_444_800_000] {
            assert_eq!(parse_iso_ms(&format_iso_ms(ms)), Some(ms));
        }
    }
}
