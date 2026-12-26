//! The day-file store.

use crate::query::aggregate_steps;
use crate::query::day_string;
use crate::query::days_in_range;
use crate::query::days_since_epoch;
use crate::query::kind_name;
use crate::query::millis_since_epoch;
use crate::query::open_day_connection;
use crate::query::parse_day;
use crate::query::parse_kind;
use crate::query::system_time_from_millis;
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
    fs: Arc<dyn tddy_fs_contract::Fs>,
    dir: PathBuf,
    config: StoreConfig,
    writer: std::sync::Mutex<Option<(String, rusqlite::Connection)>>,
}

impl MetricsStore {
    /// Open the store in `dir` (created if missing), deleting day files past the retention as of
    /// `now`.
    pub fn open(
        fs: Arc<dyn tddy_fs_contract::Fs>,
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
