//! The day-file store.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How the store keeps its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreConfig {
    /// Day files whose day ended more than this many days before "now" are deleted.
    pub retention_days: u32,
}

/// Whether a series is a level (gauge) or a running total (counter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SeriesKind {
    Gauge,
    Counter,
}

/// One value of one series at one instant (the instant is given to [`MetricsStore::record`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub name: String,
    pub labels: BTreeMap<String, String>,
    pub kind: SeriesKind,
    /// `bytes`, `seconds`, `count`, … — free text, shown to readers.
    pub unit: String,
    pub value: f64,
}

/// A closed range of instants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub from: SystemTime,
    pub to: SystemTime,
}

/// A series recorded in some range, and when it was first and last sampled there.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesInfo {
    pub name: String,
    pub labels: BTreeMap<String, String>,
    pub kind: SeriesKind,
    pub unit: String,
    pub first: SystemTime,
    pub last: SystemTime,
}

/// How a stepped query folds the points of one step into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregate {
    Avg,
    Min,
    Max,
    Last,
    /// Per-second increase over the step. Counters only.
    Rate,
}

/// The points of one series over a range.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesQuery {
    pub name: String,
    /// Exactly these labels (a series whose labels differ is another series).
    pub labels: BTreeMap<String, String>,
    pub range: TimeRange,
    /// With a step, one aggregated point per step (at the step's start); without, every sample.
    pub step: Option<Duration>,
    pub aggregate: Aggregate,
    /// At most this many points are answered; past it the answer says it was truncated.
    pub max_points: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub at: SystemTime,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueryAnswer {
    pub points: Vec<Point>,
    pub truncated: bool,
}

#[derive(Debug)]
pub enum StoreError {
    Sqlite(String),
    Io(std::io::Error),
    /// `rate` asked of a series that is not a counter.
    NotACounter {
        name: String,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(e) => write!(f, "metrics store: {e}"),
            Self::Io(e) => write!(f, "metrics store: {e}"),
            Self::NotACounter { name } => {
                write!(f, "rate needs a counter series, and {name} is a gauge")
            }
        }
    }
}

impl std::error::Error for StoreError {}

/// The day files under one directory.
pub struct MetricsStore {
    fs: Arc<dyn tddy_fs::Fs>,
    dir: PathBuf,
    config: StoreConfig,
    writer: std::sync::Mutex<Option<(String, rusqlite::Connection)>>,
}

impl MetricsStore {
    /// Open the store in `dir` (created if missing), deleting day files past the retention as of
    /// `now`.
    pub fn open(
        fs: Arc<dyn tddy_fs::Fs>,
        dir: &Path,
        config: StoreConfig,
        now: SystemTime,
    ) -> Result<Self, StoreError> {
        fs.create_dir_all(dir).map_err(StoreError::Io)?;
        let store = Self {
            fs,
            dir: dir.to_path_buf(),
            config,
            writer: std::sync::Mutex::new(None),
        };
        store.purge_expired(now)?;
        Ok(store)
    }

    /// The directory holding the day files.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Record `samples` taken at `at`, into the file for `at`'s UTC day. Crossing into a new day
    /// opens that day's file and purges expired ones.
    pub fn record(&self, at: SystemTime, samples: &[Sample]) -> Result<(), StoreError> {
        if samples.is_empty() {
            return Ok(());
        }
        let day = day_string(at);
        let mut writer = self
            .writer
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let day_changed =
            writer.as_ref().map(|(open_day, _)| open_day.as_str()) != Some(day.as_str());
        if day_changed {
            let connection = open_day_connection(&self.dir.join(format!("{day}.sqlite")))?;
            *writer = Some((day, connection));
        }
        let (file_day, connection) = writer.as_mut().expect("writer just opened");
        let _ = file_day;
        let ts_ms = millis_since_epoch(at);
        let transaction = connection
            .transaction()
            .map_err(|error| StoreError::Sqlite(error.to_string()))?;
        for sample in samples {
            let labels_json = serde_json::to_string(&sample.labels)
                .map_err(|error| StoreError::Sqlite(error.to_string()))?;
            transaction
                .execute(
                    "INSERT INTO series (name, labels, kind, unit) VALUES (?1, ?2, ?3, ?4) \
                     ON CONFLICT(name, labels) DO NOTHING",
                    rusqlite::params![
                        sample.name,
                        labels_json,
                        kind_name(sample.kind),
                        sample.unit
                    ],
                )
                .map_err(|error| StoreError::Sqlite(error.to_string()))?;
            let series_id: i64 = transaction
                .query_row(
                    "SELECT id FROM series WHERE name = ?1 AND labels = ?2",
                    rusqlite::params![sample.name, labels_json],
                    |row| row.get(0),
                )
                .map_err(|error| StoreError::Sqlite(error.to_string()))?;
            transaction
                .execute(
                    "INSERT INTO samples (series_id, ts_ms, value) VALUES (?1, ?2, ?3)",
                    rusqlite::params![series_id, ts_ms, sample.value],
                )
                .map_err(|error| StoreError::Sqlite(error.to_string()))?;
        }
        transaction
            .commit()
            .map_err(|error| StoreError::Sqlite(error.to_string()))?;
        drop(writer);
        if day_changed {
            self.purge_expired(at)?;
        }
        Ok(())
    }

    /// Every series recorded in `range`.
    pub fn list_series(&self, range: TimeRange) -> Result<Vec<SeriesInfo>, StoreError> {
        let mut merged: BTreeMap<(String, String), SeriesInfo> = BTreeMap::new();
        for day in days_in_range(range) {
            let rows = self.with_day_connection(&day, |connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT s.name, s.labels, s.kind, s.unit, MIN(p.ts_ms), MAX(p.ts_ms) \
                         FROM series s JOIN samples p ON p.series_id = s.id \
                         WHERE p.ts_ms >= ?1 AND p.ts_ms <= ?2 \
                         GROUP BY s.id",
                    )
                    .map_err(|error| StoreError::Sqlite(error.to_string()))?;
                let rows = statement
                    .query_map(
                        rusqlite::params![
                            millis_since_epoch(range.from),
                            millis_since_epoch(range.to)
                        ],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, String>(3)?,
                                row.get::<_, i64>(4)?,
                                row.get::<_, i64>(5)?,
                            ))
                        },
                    )
                    .map_err(|error| StoreError::Sqlite(error.to_string()))?;
                let mut collected = Vec::new();
                for row in rows {
                    collected.push(row.map_err(|error| StoreError::Sqlite(error.to_string()))?);
                }
                Ok(collected)
            })?;
            let Some(rows) = rows else { continue };
            for (name, labels_json, kind, unit, first_ms, last_ms) in rows {
                let labels: BTreeMap<String, String> = serde_json::from_str(&labels_json)
                    .map_err(|error| StoreError::Sqlite(error.to_string()))?;
                let key = (name.clone(), labels_json);
                let first = system_time_from_millis(first_ms);
                let last = system_time_from_millis(last_ms);
                match merged.entry(key) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(SeriesInfo {
                            name,
                            labels,
                            kind: parse_kind(&kind),
                            unit,
                            first,
                            last,
                        });
                    }
                    std::collections::btree_map::Entry::Occupied(mut entry) => {
                        let info = entry.get_mut();
                        info.first = info.first.min(first);
                        info.last = info.last.max(last);
                    }
                }
            }
        }
        let mut series: Vec<SeriesInfo> = merged.into_values().collect();
        series.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.labels.cmp(&b.labels)));
        Ok(series)
    }

    /// The points of one series over its range, across day files, in time order.
    pub fn query(&self, query: &SeriesQuery) -> Result<QueryAnswer, StoreError> {
        let labels_json = serde_json::to_string(&query.labels)
            .map_err(|error| StoreError::Sqlite(error.to_string()))?;
        let mut raw: Vec<Point> = Vec::new();
        let mut series_kind: Option<SeriesKind> = None;
        for day in days_in_range(query.range) {
            let rows = self.with_day_connection(&day, |connection| {
                let found_kind: Option<String> = connection
                    .query_row(
                        "SELECT kind FROM series WHERE name = ?1 AND labels = ?2",
                        rusqlite::params![query.name, labels_json],
                        |row| row.get(0),
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(StoreError::Sqlite(other.to_string())),
                    })?;
                let mut points = Vec::new();
                if found_kind.is_some() {
                    let mut statement = connection
                        .prepare(
                            "SELECT p.ts_ms, p.value FROM samples p \
                             JOIN series s ON s.id = p.series_id \
                             WHERE s.name = ?1 AND s.labels = ?2 AND p.ts_ms >= ?3 AND p.ts_ms <= ?4 \
                             ORDER BY p.ts_ms",
                        )
                        .map_err(|error| StoreError::Sqlite(error.to_string()))?;
                    let rows = statement
                        .query_map(
                            rusqlite::params![
                                query.name,
                                labels_json,
                                millis_since_epoch(query.range.from),
                                millis_since_epoch(query.range.to)
                            ],
                            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, f64>(1)?)),
                        )
                        .map_err(|error| StoreError::Sqlite(error.to_string()))?;
                    for row in rows {
                        let (ts_ms, value) =
                            row.map_err(|error| StoreError::Sqlite(error.to_string()))?;
                        points.push(Point {
                            at: system_time_from_millis(ts_ms),
                            value,
                        });
                    }
                }
                Ok((found_kind, points))
            })?;
            let Some((found_kind, mut points)) = rows else {
                continue;
            };
            if let Some(kind) = found_kind {
                series_kind = Some(parse_kind(&kind));
            }
            raw.append(&mut points);
        }
        raw.sort_by_key(|point| point.at);
        if query.aggregate == Aggregate::Rate && series_kind == Some(SeriesKind::Gauge) {
            return Err(StoreError::NotACounter {
                name: query.name.clone(),
            });
        }
        let mut points = match query.step {
            None => raw,
            Some(step) => aggregate_steps(&raw, query, step),
        };
        let truncated = points.len() > query.max_points;
        points.truncate(query.max_points);
        Ok(QueryAnswer { points, truncated })
    }

    /// Delete the day files past the retention as of `now`; answers the files deleted.
    pub fn purge_expired(&self, now: SystemTime) -> Result<Vec<PathBuf>, StoreError> {
        let today = days_since_epoch(now);
        let oldest_kept = today - i64::from(self.config.retention_days.saturating_sub(1));
        let entries = match self.fs.read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(StoreError::Io(error)),
        };
        let mut deleted = Vec::new();
        for entry in entries {
            let Some(file_name) = entry.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Some(day_text) = file_name.strip_suffix(".sqlite") else {
                continue;
            };
            let Some(file_day) = parse_day(day_text) else {
                continue;
            };
            if file_day >= oldest_kept {
                continue;
            }
            self.fs.remove_file(&entry).map_err(StoreError::Io)?;
            for suffix in ["-wal", "-shm"] {
                let sibling = self.dir.join(format!("{file_name}{suffix}"));
                match self.fs.remove_file(&sibling) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(StoreError::Io(error)),
                }
            }
            deleted.push(entry);
        }
        deleted.sort();
        Ok(deleted)
    }

    /// Run `read` against `day`'s file: the writer connection when it holds that day, a
    /// read-only connection otherwise. Answers `None` when the day has no file.
    fn with_day_connection<T>(
        &self,
        day: &str,
        read: impl FnOnce(&rusqlite::Connection) -> Result<T, StoreError>,
    ) -> Result<Option<T>, StoreError> {
        {
            let writer = self
                .writer
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            if let Some((open_day, connection)) = writer.as_ref() {
                if open_day == day {
                    return read(connection).map(Some);
                }
            }
        }
        let path = self.dir.join(format!("{day}.sqlite"));
        if !self.fs.exists(&path) {
            return Ok(None);
        }
        let connection = rusqlite::Connection::open_with_flags(
            &path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|error| StoreError::Sqlite(error.to_string()))?;
        read(&connection).map(Some)
    }
}

fn kind_name(kind: SeriesKind) -> &'static str {
    match kind {
        SeriesKind::Gauge => "gauge",
        SeriesKind::Counter => "counter",
    }
}

fn parse_kind(text: &str) -> SeriesKind {
    if text == "counter" {
        SeriesKind::Counter
    } else {
        SeriesKind::Gauge
    }
}

fn millis_since_epoch(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn system_time_from_millis(millis: i64) -> SystemTime {
    if millis >= 0 {
        SystemTime::UNIX_EPOCH + Duration::from_millis(millis as u64)
    } else {
        SystemTime::UNIX_EPOCH
    }
}

fn days_since_epoch(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| (duration.as_secs() / 86_400) as i64)
        .unwrap_or(0)
}

/// The UTC day of `at` as `YYYY-MM-DD` (Howard Hinnant's `civil_from_days`).
fn day_string(at: SystemTime) -> String {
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
fn parse_day(text: &str) -> Option<i64> {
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
fn days_in_range(range: TimeRange) -> Vec<String> {
    let first = days_since_epoch(range.from);
    let last = days_since_epoch(range.to);
    (first..=last).map(format_day).collect()
}

fn open_day_connection(path: &Path) -> Result<rusqlite::Connection, StoreError> {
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

fn aggregate_steps(raw: &[Point], query: &SeriesQuery, step: Duration) -> Vec<Point> {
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
