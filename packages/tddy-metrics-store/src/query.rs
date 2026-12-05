use crate::store::Aggregate;
use crate::store::Point;
use crate::store::SeriesKind;
use crate::store::SeriesQuery;
use crate::store::StoreError;
use crate::store::TimeRange;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime};

pub(crate) fn kind_name(kind: SeriesKind) -> &'static str {
    match kind {
        SeriesKind::Gauge => "gauge",
        SeriesKind::Counter => "counter",
    }
}

pub(crate) fn parse_kind(text: &str) -> SeriesKind {
    if text == "counter" {
        SeriesKind::Counter
    } else {
        SeriesKind::Gauge
    }
}

pub(crate) fn millis_since_epoch(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) fn system_time_from_millis(millis: i64) -> SystemTime {
    if millis >= 0 {
        SystemTime::UNIX_EPOCH + Duration::from_millis(millis as u64)
    } else {
        SystemTime::UNIX_EPOCH
    }
}

pub(crate) fn days_since_epoch(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| (duration.as_secs() / 86_400) as i64)
        .unwrap_or(0)
}

/// The UTC day of `at` as `YYYY-MM-DD` (Howard Hinnant's `civil_from_days`).
pub(crate) fn day_string(at: SystemTime) -> String {
    format_day(days_since_epoch(at))
}

fn format_day(days: i64) -> String {
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let adjusted_year = if month <= 2 { year - 1 } else { year };
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let year_of_era = adjusted_year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 } as i64;
    let day_of_year = (153 * month_prime + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Parse a `YYYY-MM-DD` day-file stem back to days since the epoch.
pub(crate) fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// Every UTC day the range touches, oldest first.
pub(crate) fn days_in_range(range: TimeRange) -> Vec<String> {
    let first = days_since_epoch(range.from);
    let last = days_since_epoch(range.to);
    (first..=last).map(format_day).collect()
}

pub(crate) fn open_day_connection(path: &Path) -> Result<rusqlite::Connection, StoreError> {
    let connection =
        rusqlite::Connection::open(path).map_err(|error| StoreError::Sqlite(error.to_string()))?;
    connection
        .execute_batch(
            "PRAGMA journal_mode=WAL; \
             PRAGMA synchronous=NORMAL; \
             CREATE TABLE IF NOT EXISTS series (\
                 id INTEGER PRIMARY KEY, name TEXT, labels TEXT, kind TEXT, unit TEXT, \
                 UNIQUE(name, labels)); \
             CREATE TABLE IF NOT EXISTS samples (\
                 series_id INTEGER, ts_ms INTEGER, value REAL); \
             CREATE INDEX IF NOT EXISTS samples_series_ts ON samples(series_id, ts_ms);",
        )
        .map_err(|error| StoreError::Sqlite(error.to_string()))?;
    Ok(connection)
}

pub(crate) fn aggregate_steps(raw: &[Point], query: &SeriesQuery, step: Duration) -> Vec<Point> {
    let step_ms = step.as_millis() as i64;
    if step_ms <= 0 {
        return raw.to_vec();
    }
    let from_ms = millis_since_epoch(query.range.from);
    let mut buckets: BTreeMap<i64, Vec<Point>> = BTreeMap::new();
    for point in raw {
        let bucket = (millis_since_epoch(point.at) - from_ms).div_euclid(step_ms);
        buckets.entry(bucket).or_default().push(*point);
    }
    let mut points = Vec::new();
    for (bucket, samples) in buckets {
        let at = system_time_from_millis(from_ms + bucket * step_ms);
        let value = match query.aggregate {
            Aggregate::Avg => {
                samples.iter().map(|point| point.value).sum::<f64>() / samples.len() as f64
            }
            Aggregate::Min => samples
                .iter()
                .map(|point| point.value)
                .fold(f64::INFINITY, f64::min),
            Aggregate::Max => samples
                .iter()
                .map(|point| point.value)
                .fold(f64::NEG_INFINITY, f64::max),
            Aggregate::Last => samples.last().map(|point| point.value).unwrap_or(0.0),
            Aggregate::Rate => {
                let (Some(first), Some(last)) = (samples.first(), samples.last()) else {
                    continue;
                };
                let elapsed = last
                    .at
                    .duration_since(first.at)
                    .map(|duration| duration.as_secs_f64())
                    .unwrap_or(0.0);
                if samples.len() < 2 || elapsed <= 0.0 {
                    continue;
                }
                (last.value - first.value) / elapsed
            }
        };
        points.push(Point { at, value });
    }
    points
}
