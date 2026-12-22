//! Dates: parsing what `GIT_*_DATE` and `--date` carry, and rendering them the way git's date
//! formats do. Every time zone is a fixed `±hhmm` offset; the stub never consults the host's.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::fail::{Fail, R};

/// A moment and the offset it is written in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct When {
    pub unix: i64,
    /// `+hhmm` / `-hhmm`.
    pub tz: String,
}

impl When {
    pub fn now() -> When {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        When {
            unix,
            tz: "+0000".to_string(),
        }
    }

    fn offset_seconds(&self) -> i64 {
        let sign = if self.tz.starts_with('-') { -1 } else { 1 };
        let digits: i64 = self.tz[1..].parse().unwrap_or(0);
        sign * ((digits / 100) * 3600 + (digits % 100) * 60)
    }

    /// `1700000000 +0000`.
    pub fn raw(&self) -> String {
        format!("{} {}", self.unix, self.tz)
    }
}

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Broken-down local time of a [`When`].
struct Civil {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    weekday: usize,
}

fn civil(when: &When) -> Civil {
    let local = when.unix + when.offset_seconds();
    let days = local.div_euclid(86400);
    let secs = local.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    Civil {
        year,
        month,
        day,
        hour: secs / 3600,
        minute: secs % 3600 / 60,
        second: secs % 60,
        weekday: days.rem_euclid(7) as usize,
    }
}

/// A named git date format.
pub fn format(when: &When, name: &str) -> R<String> {
    let c = civil(when);
    let ymd = format!("{:04}-{:02}-{:02}", c.year, c.month, c.day);
    let hms = format!("{:02}:{:02}:{:02}", c.hour, c.minute, c.second);
    Ok(match name {
        "default" => format!(
            "{} {} {} {hms} {} {}",
            DAYS[c.weekday],
            MONTHS[c.month as usize - 1],
            c.day,
            c.year,
            when.tz
        ),
        "iso" | "iso8601" => format!("{ymd} {hms} {}", when.tz),
        "iso-strict" | "iso8601-strict" => {
            format!("{ymd}T{hms}{}:{}", &when.tz[..3], &when.tz[3..])
        }
        "short" => ymd,
        "unix" => when.unix.to_string(),
        "raw" => when.raw(),
        "rfc" | "rfc2822" => format!(
            "{}, {} {} {} {hms} {}",
            DAYS[c.weekday],
            c.day,
            MONTHS[c.month as usize - 1],
            c.year,
            when.tz
        ),
        other => {
            return Err(Fail::refuse(format!(
                "date format `{other}` is not in the contract"
            )))
        }
    })
}

/// What `GIT_AUTHOR_DATE`, `GIT_COMMITTER_DATE` and `--date` may hold: `<unix> <±hhmm>`, `@<unix>`,
/// a bare unix time, or ISO 8601.
pub fn parse(text: &str) -> Option<When> {
    let text = text.trim();
    let text = text.strip_prefix('@').unwrap_or(text);
    let mut words = text.split_whitespace();
    let first = words.next()?;
    if first.bytes().all(|b| b.is_ascii_digit()) && first.len() >= 9 {
        let tz = words.next().map(valid_tz).unwrap_or(Some("+0000"))?;
        if words.next().is_some() {
            return None;
        }
        return Some(When {
            unix: first.parse().ok()?,
            tz: tz.to_string(),
        });
    }
    parse_iso(text)
}

fn valid_tz(tz: &str) -> Option<&str> {
    let ok = tz.len() == 5
        && (tz.starts_with('+') || tz.starts_with('-'))
        && tz[1..].bytes().all(|b| b.is_ascii_digit());
    ok.then_some(tz)
}

fn parse_iso(text: &str) -> Option<When> {
    let (date, rest) = text.split_once(['T', ' '])?;
    let mut d = date.split('-');
    let (y, m, day): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    let rest = rest.trim();
    let (clock, tz_text) = match rest.find(['+', '-', 'Z']) {
        Some(i) => (&rest[..i], rest[i..].trim()),
        None => (rest, ""),
    };
    let mut t = clock.trim().split(':');
    let (h, mi, s): (i64, i64, i64) = (
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
        t.next().map(|s| s.parse().ok()).unwrap_or(Some(0))?,
    );
    let tz = match tz_text {
        "" | "Z" => "+0000".to_string(),
        other => {
            let digits: String = other[1..].chars().filter(|c| *c != ':').collect();
            valid_tz(&format!("{}{digits}", &other[..1]))?.to_string()
        }
    };
    let mut when = When { unix: 0, tz };
    let local = days_from_civil(y, m, day) * 86400 + h * 3600 + mi * 60 + s;
    when.unix = local - when.offset_seconds();
    Some(when)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(unix: i64) -> When {
        When {
            unix,
            tz: "+0000".into(),
        }
    }

    #[test]
    fn the_fixed_test_date_renders_like_gits_default_format() {
        // Given
        let when = at(1_700_000_000);
        // When
        let text = format(&when, "default").unwrap();
        // Then
        assert_eq!(text, "Tue Nov 14 22:13:20 2023 +0000");
    }

    #[test]
    fn iso_formats_carry_the_offset() {
        // Given
        let when = When {
            unix: 1_700_000_000,
            tz: "+0200".into(),
        };
        // When / Then
        assert_eq!(format(&when, "iso").unwrap(), "2023-11-15 00:13:20 +0200");
        assert_eq!(
            format(&when, "iso-strict").unwrap(),
            "2023-11-15T00:13:20+02:00"
        );
    }

    #[test]
    fn raw_and_iso_input_parse_to_the_same_moment() {
        // Given / When
        let raw = parse("1700000000 +0000").unwrap();
        let iso = parse("2023-11-14T22:13:20Z").unwrap();
        let spaced = parse("2023-11-14 22:13:20 +0000").unwrap();
        // Then
        assert_eq!(raw, iso);
        assert_eq!(raw, spaced);
    }

    #[test]
    fn nonsense_is_not_a_date() {
        // Given / When / Then
        assert_eq!(parse("yesterday"), None);
    }
}
