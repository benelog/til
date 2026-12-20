//! Instants as text. Rattle's std has no calendar, so the few conversions that the app needs are here.
//!
//! An entry's times are stored as Go's `time.RFC3339Nano` in UTC wrote them, `2026-08-22T03:34:57.168873093Z`, since
//! the rows that the Go version wrote are still in the table and `ORDER BY created_at` compares the text.

use std::time::{SystemTime, UNIX_EPOCH};

/// A point in time: seconds since the Unix epoch, and the nanoseconds past that second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instant {
    pub seconds: i64,
    pub nanos: u32,
}

pub fn now() -> Instant {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(since) => Instant { seconds: i64::try_from(since.as_secs()).unwrap_or(i64::MAX), nanos: since.subsec_nanos() },
        Err(_) => Instant { seconds: 0, nanos: 0 },
    }
}

const SECONDS_A_DAY: i64 = 86_400;
/// 0000-01-01T00:00:00Z and the last second of 9999, between which the calendar below is exact and cannot overflow.
const FIRST_SECOND: i64 = -62_167_219_200;
const LAST_SECOND: i64 = 253_402_300_799;

/// The days from 1970-01-01 to a date of the proleptic Gregorian calendar (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date of a day counted from 1970-01-01, as (year, month, day).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

impl Instant {
    /// As Go's `time.RFC3339Nano` writes a UTC time: the fraction loses its trailing zeros, and goes if it is zero.
    pub fn to_rfc3339(&self) -> String {
        let seconds = self.seconds.clamp(FIRST_SECOND, LAST_SECOND);
        let (year, month, day) = civil_from_days(seconds.div_euclid(SECONDS_A_DAY));
        let second_of_day = seconds.rem_euclid(SECONDS_A_DAY);
        let mut text = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", year, month, day, second_of_day / 3600, second_of_day / 60 % 60, second_of_day % 60);
        let nanos = self.nanos.min(999_999_999);
        if nanos > 0 {
            let digits = format!("{:09}", nanos);
            text.push('.');
            text.push_str(digits.trim_end_matches('0'));
        }
        text.push('Z');
        text
    }

    /// Reads what `to_rfc3339` writes, any other RFC 3339 time with its offset, and `2006-01-02 15:04:05` as UTC.
    pub fn parse(text: &str) -> Option<Instant> {
        let bytes = text.as_bytes();
        let year = number(bytes, 0, 4)?;
        expect(bytes, 4, b'-')?;
        let month = number(bytes, 5, 2)?;
        expect(bytes, 7, b'-')?;
        let day = number(bytes, 8, 2)?;
        match bytes.get(10) {
            Some(b'T') | Some(b't') | Some(b' ') => {}
            _ => return None,
        }
        let hour = number(bytes, 11, 2)?;
        expect(bytes, 13, b':')?;
        let minute = number(bytes, 14, 2)?;
        expect(bytes, 16, b':')?;
        let second = number(bytes, 17, 2)?;
        if month < 1 || month > 12 || day < 1 || day > days_in_month(year, month) || hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        let mut at = 19;
        let mut nanos: u32 = 0;
        if bytes.get(at) == Some(&b'.') {
            at += 1;
            let mut digits = 0;
            while let Some(digit) = bytes.get(at).filter(|byte| byte.is_ascii_digit()) {
                if digits < 9 {
                    nanos = nanos * 10 + (digit - b'0') as u32;
                    digits += 1;
                }
                at += 1;
            }
            if digits == 0 {
                return None;
            }
            while digits < 9 {
                nanos *= 10;
                digits += 1;
            }
        }
        let offset = match bytes.get(at) {
            None => 0,
            Some(b'Z') | Some(b'z') if bytes.len() == at + 1 => 0,
            Some(sign) if (*sign == b'+' || *sign == b'-') && bytes.len() == at + 6 => {
                let hours = number(bytes, at + 1, 2)?;
                expect(bytes, at + 3, b':')?;
                let minutes = number(bytes, at + 4, 2)?;
                if hours > 23 || minutes > 59 {
                    return None;
                }
                let seconds = hours * 3600 + minutes * 60;
                if *sign == b'+' { seconds } else { -seconds }
            }
            _ => return None,
        };
        let seconds = days_from_civil(year, month, day) * SECONDS_A_DAY + hour * 3600 + minute * 60 + second - offset;
        Some(Instant { seconds, nanos })
    }

    /// Whether `self` is more than a second after `earlier`.
    pub fn is_well_after(&self, earlier: &Instant) -> bool {
        let seconds = self.seconds.saturating_sub(earlier.seconds);
        seconds > 1 || (seconds == 1 && self.nanos > earlier.nanos)
    }
}

/// `count` ASCII digits at `at`, as a number.
fn number(bytes: &[u8], at: usize, count: usize) -> Option<i64> {
    let digits = bytes.get(at..at.checked_add(count)?)?;
    let mut value: i64 = 0;
    for digit in digits {
        if !digit.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (digit - b'0') as i64;
    }
    Some(value)
}

fn expect(bytes: &[u8], at: usize, byte: u8) -> Option<()> {
    if bytes.get(at) == Some(&byte) { Some(()) } else { None }
}

/// The zone that times are shown in: a fixed offset from UTC.
///
/// There is no zone database here, so a zone is a name with no daylight saving time, or an offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone {
    offset_seconds: i64,
}

impl Zone {
    pub const UTC: Zone = Zone { offset_seconds: 0 };

    /// Reads `Asia/Seoul`, `Asia/Tokyo`, `UTC`, or an offset such as `+09:00` or `-05:30`.
    pub fn parse(name: &str) -> Result<Zone, String> {
        let name = name.trim();
        match name {
            "Asia/Seoul" | "Asia/Tokyo" | "KST" | "JST" => return Ok(Zone { offset_seconds: 9 * 3600 }),
            "UTC" | "Etc/UTC" | "GMT" | "Z" => return Ok(Zone::UTC),
            _ => {}
        }
        let bytes = name.as_bytes();
        let sign = match bytes.first() {
            Some(b'+') => 1,
            Some(b'-') => -1,
            _ => return Err(unknown_zone(name)),
        };
        let (hours, minutes) = match (number(bytes, 1, 2), bytes.get(3), number(bytes, 4, 2)) {
            (Some(hours), Some(b':'), Some(minutes)) if bytes.len() == 6 => (hours, minutes),
            _ => return Err(unknown_zone(name)),
        };
        if hours > 14 || minutes > 59 {
            return Err(unknown_zone(name));
        }
        Ok(Zone { offset_seconds: sign * (hours * 3600 + minutes * 60) })
    }

    /// `2006-01-02 15:04` in this zone.
    pub fn minute_of(&self, instant: &Instant) -> String {
        let seconds = instant.seconds.clamp(FIRST_SECOND, LAST_SECOND).saturating_add(self.offset_seconds).clamp(FIRST_SECOND, LAST_SECOND);
        let (year, month, day) = civil_from_days(seconds.div_euclid(SECONDS_A_DAY));
        let second_of_day = seconds.rem_euclid(SECONDS_A_DAY);
        format!("{:04}-{:02}-{:02} {:02}:{:02}", year, month, day, second_of_day / 3600, second_of_day / 60 % 60)
    }
}

fn unknown_zone(name: &str) -> String {
    format!("TZ={} 는 읽을 수 없습니다. Asia/Seoul, UTC, 또는 +09:00 같은 오프셋을 쓰세요", name)
}
