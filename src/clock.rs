//! Times as the app stores and shows them, over `kera_time`.
//!
//! An entry's times are stored as Go's `time.RFC3339Nano` in UTC wrote them, `2026-08-22T03:34:57.168873093Z`, since
//! the rows that the Go version wrote are still in the table and `ORDER BY created_at` compares the text.

use kera_time::{DateTime, Fraction};
pub use kera_time::{Instant, Zone};

/// Now, as it is stored.
pub fn now_stored() -> String {
    Instant::now().to_rfc3339(Fraction::Trimmed)
}

/// Reads a stored time: RFC 3339 with its offset, or `2006-01-02 15:04:05` as UTC, which the Go version read too.
pub fn parse(text: &str) -> Option<Instant> {
    Instant::parse_rfc3339(text).or_else(|_| DateTime::parse(text).and_then(|time| time.instant(Zone::UTC))).ok()
}

/// Reads `Asia/Seoul`, `Asia/Tokyo`, `UTC`, or an offset such as `+09:00` or `-05:30`.
///
/// `kera_time` has no zone database and refuses names, so the few that `TZ` is set to here, which have had no daylight
/// saving time since 1988, are read as their offsets.
pub fn zone(name: &str) -> Result<Zone, String> {
    let name = name.trim();
    let offset = match name {
        "Asia/Seoul" | "Asia/Tokyo" | "KST" | "JST" => "+09:00",
        "GMT" => "UTC",
        other => other,
    };
    Zone::parse(offset).map_err(|_| format!("TZ={} 는 읽을 수 없습니다. Asia/Seoul, UTC, 또는 +09:00 같은 오프셋을 쓰세요", name))
}

/// `2006-01-02 15:04` in `zone`, or in UTC for an instant that the zone would push past the year 9999.
pub fn minute_of(instant: &Instant, zone: Zone) -> String {
    let time = instant.date_time(zone).unwrap_or_else(|_| instant.utc());
    format!("{} {:02}:{:02}", time.date(), time.hour(), time.minute())
}

/// Whether `later` is more than a second after `earlier`.
pub fn is_well_after(later: &Instant, earlier: &Instant) -> bool {
    let seconds = later.unix_seconds().saturating_sub(earlier.unix_seconds());
    seconds > 1 || (seconds == 1 && later.subsec_nanos() > earlier.subsec_nanos())
}
